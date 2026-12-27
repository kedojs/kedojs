use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
};

use tokio::time::{sleep_until, Duration, Instant, Sleep};

/// Identifier returned by `TimerQueue::add_timer`.
///
/// Timer identifiers are scoped to a single queue instance and are not stable
/// across queue lifetimes.
pub type TimerId = usize;

/// Timer recurrence mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerType {
    /// Fire once and remove the callback from the queue.
    Timeout,
    /// Fire repeatedly until the timer is cleared.
    Interval,
}

// TODO - !("Add CompoundedTimerKey struct to execute tasks in order")
// #[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
// struct CompoundedTimerKey(Instant, TimerId);

#[derive(Clone)]
struct TimerData {
    id: TimerId,
    duration: Duration,
    timer_type: TimerType,
    non_blocking: bool,
}

// Create a mutable sleep struct.
struct SleepWrapper {
    sleep: RefCell<Option<Pin<Box<Sleep>>>>,
}

/// JavaScript-thread timer queue used by KedoJS timer ops.
///
/// The queue stores callbacks in `RefCell`/`Cell` state and is intentionally
/// thread-local; it must not be moved to Tokio worker threads. Blocking timers
/// increment the internal ref count and keep the runtime alive. Non-blocking
/// timers remain scheduled but do not prevent runtime exit.
///
/// The queue returns callbacks to the caller instead of executing them, so the
/// owning runtime can invoke JavaScript on the correct thread and at the right
/// event-loop checkpoint.
pub struct TimerQueue<T>
where
    T: Clone,
{
    timers: RefCell<BTreeMap<Instant, Vec<TimerData>>>,
    callback_map: RefCell<HashMap<TimerId, T>>,
    next_timer_id: Cell<TimerId>,
    ref_count: Cell<usize>,
    sleep: Box<SleepWrapper>,
    waker: RefCell<Option<Waker>>,
}

impl<T> TimerQueue<T>
where
    T: Clone,
{
    /// Create an empty JS-thread-local timer queue.
    pub fn new() -> Self {
        Self {
            timers: RefCell::new(BTreeMap::new()),
            callback_map: RefCell::new(HashMap::new()),
            next_timer_id: Cell::new(0),
            ref_count: Cell::new(0),
            sleep: Box::new(SleepWrapper {
                sleep: RefCell::new(None),
            }),
            waker: RefCell::new(None),
        }
    }

    pub fn add_timer(
        &self,
        duration: Duration,
        timer_type: TimerType,
        callback: T,
        non_blocking: Option<bool>,
    ) -> TimerId {
        let expiration = Instant::now() + duration;
        let id = self.next_timer_id.get() + 1;
        self.next_timer_id.set(id);

        let non_blocking_flag = non_blocking.unwrap_or(false);
        if !non_blocking_flag {
            // ref_count is used to keep the TimerQueue alive
            self.ref_count.set(self.ref_count.get() + 1);
        }

        let mut timers = self.timers.borrow_mut();
        timers.entry(expiration).or_default().push(TimerData {
            id,
            timer_type,
            duration,
            non_blocking: non_blocking_flag,
        });
        // not sure why rust extends the lifetime of the timers borrow
        drop(timers);
        self.callback_map.borrow_mut().insert(id, callback);
        self.update_sleep_timer(expiration);
        id
    }

    fn wake(&self) {
        if let Some(waker) = self.waker.borrow().as_ref() {
            waker.wake_by_ref();
        }
    }

    fn update_sleep_timer(&self, new_expiration: Instant) {
        let mut sleep = self.sleep.sleep.borrow_mut();
        let should_update = match &*sleep {
            Some(existing_sleep) => new_expiration < existing_sleep.deadline(),
            None => true,
        };

        if should_update {
            *sleep = Some(Box::pin(sleep_until(new_expiration)));
            self.wake();
        } else {
            // wake if sleep deadline is already expired
            if let Some(sleep) = &*sleep {
                if sleep.deadline() <= Instant::now() {
                    self.wake();
                }
            }
        }
    }

    /// Remove a timer and return its callback if the timer was still active.
    ///
    /// Clearing a blocking timer decrements the runtime-liveness ref count.
    pub fn clear_timer(&self, id: &TimerId) -> Option<T> {
        let callable = self.callback_map.borrow_mut().remove(id)?;
        let mut removed_blocks_exit = false;
        let mut empty_keys = Vec::new();

        let mut timers = self.timers.borrow_mut();
        for (expiration, timer_data) in timers.iter_mut() {
            timer_data.retain(|timer| {
                if timer.id == *id {
                    removed_blocks_exit = !timer.non_blocking;
                    false
                } else {
                    true
                }
            });

            if timer_data.is_empty() {
                empty_keys.push(*expiration);
            }
        }

        for key in empty_keys {
            timers.remove(&key);
        }

        if removed_blocks_exit {
            self.ref_count.set(self.ref_count.get().saturating_sub(1));
        }

        Some(callable)
    }

    /// Return whether any scheduled timer keeps the runtime alive.
    pub fn has_blocking_timers(&self) -> bool {
        self.ref_count.get() > 0
    }

    /// Return whether any timer deadline remains scheduled.
    ///
    /// Non-blocking timers are included here even though they do not keep the
    /// runtime alive.
    pub fn has_scheduled_timers(&self) -> bool {
        !self.timers.borrow().is_empty()
    }

    /// Return whether this queue has no blocking timers keeping the runtime alive.
    ///
    /// This is a runtime-liveness predicate, not a scheduled-timer predicate. A
    /// queue with only non-blocking timers is considered empty for runtime-exit
    /// purposes even though `has_scheduled_timers()` may still be true.
    pub fn is_empty(&self) -> bool {
        !self.has_blocking_timers()
    }

    /// Return the number of deadline buckets currently scheduled.
    ///
    /// This is not the total number of timers when multiple timers share the
    /// same expiration instant.
    pub fn len(&self) -> usize {
        self.timers.borrow().len()
    }

    /// Poll for due timers and return callbacks ready for JS-thread execution.
    ///
    /// The method stores the latest task waker for future wakeups. It never
    /// executes callbacks itself. One-shot callbacks are removed before being
    /// returned; interval callbacks are cloned and requeued.
    pub fn poll_timers(&self, cx: &mut Context<'_>) -> Poll<Vec<T>> {
        // early return if there are no timers
        if self.timers.borrow().is_empty() {
            return Poll::Ready(Vec::new());
        }

        let now = Instant::now();
        // 1. check for ready timers and remove them after calling their callbacks
        // 2. poll the sleep future to determine when the next timer will expire
        // 3. if all timers are expired, return Poll::Ready(()), otherwise return Poll::Pending
        let mut timers = self.timers.borrow_mut();
        let keys: Vec<_> = timers.keys().cloned().take_while(|&k| k <= now).collect();

        // hold tasks for deferred execution
        let mut tasks = Vec::new();

        for key in keys {
            // 1. remove timer and callbacks from the map if timer type is Timeout
            // check if the timer type is Timeout before removing it dont call the remove method
            // get the timer data from the timers map
            let Some(data) = timers.remove(&key) else {
                continue;
            };
            let mut ref_counter = self.ref_count.get();

            for timer in data {
                // remove the callback from the callback map if the timer type is Timeout
                if timer.timer_type == TimerType::Timeout {
                    if let Some(callback) =
                        self.callback_map.borrow_mut().remove(&timer.id)
                    {
                        tasks.push(callback);
                        // if timer is not non-blocking, decrement the ref_counter
                        if !timer.non_blocking {
                            ref_counter = ref_counter.saturating_sub(1);
                        }
                    }
                } else {
                    // if the timer type is Interval, add the timer back to the timers map
                    // with a new expiration time
                    let expiration = Instant::now() + timer.duration;
                    let timer_id = timer.id;
                    if let Some(callback) = self.callback_map.borrow_mut().get(&timer_id)
                    {
                        timers.entry(expiration).or_default().push(timer);
                        tasks.push(callback.clone());
                    } else if !timer.non_blocking {
                        ref_counter = ref_counter.saturating_sub(1);
                    }
                };
            }
            // update ref_count
            self.ref_count.set(ref_counter);
        }

        if !timers.is_empty() {
            *self.waker.borrow_mut() = Some(cx.waker().clone());

            let next_expiration = match timers.keys().next().copied() {
                Some(expiration) => expiration,
                None => {
                    *self.sleep.sleep.borrow_mut() = None;
                    return Poll::Ready(tasks);
                }
            };
            drop(timers);

            // new sleep from the next expiration
            let ready = {
                let mut sleep = self.sleep.sleep.borrow_mut();
                *sleep = Some(Box::pin(sleep_until(next_expiration)));
                match sleep.as_mut() {
                    Some(sleep) => sleep.as_mut().poll(cx).is_ready(),
                    None => false,
                }
            };

            if ready {
                self.wake();
            }

            if tasks.is_empty() {
                return Poll::Pending;
            }

            return Poll::Ready(tasks);
        }

        *self.sleep.sleep.borrow_mut() = None;
        Poll::Ready(tasks)
    }
}

impl<T> Default for TimerQueue<T>
where
    T: Clone,
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{TimerQueue, TimerType};
    use futures::task::noop_waker_ref;
    use std::task::{Context, Poll};
    use tokio::time::{advance, Duration};

    #[tokio::test(start_paused = true)]
    async fn clear_timer_removes_blocking_timer() {
        let queue = TimerQueue::new();
        let id =
            queue.add_timer(Duration::from_secs(60), TimerType::Timeout, 7_u32, None);

        assert!(queue.has_blocking_timers());
        assert!(queue.has_scheduled_timers());
        assert!(!queue.is_empty());
        assert_eq!(queue.clear_timer(&id), Some(7));
        assert!(!queue.has_blocking_timers());
        assert!(!queue.has_scheduled_timers());
        assert!(queue.is_empty());
        assert_eq!(queue.clear_timer(&id), None);
    }

    #[tokio::test(start_paused = true)]
    async fn nonblocking_timer_does_not_keep_queue_alive() {
        let queue = TimerQueue::new();
        let id = queue.add_timer(
            Duration::from_secs(60),
            TimerType::Timeout,
            11_u32,
            Some(true),
        );

        assert!(!queue.has_blocking_timers());
        assert!(queue.has_scheduled_timers());
        assert!(queue.is_empty());
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.clear_timer(&id), Some(11));
        assert!(!queue.has_scheduled_timers());
        assert!(queue.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn poll_timers_returns_due_timeout() {
        let queue = TimerQueue::new();
        queue.add_timer(Duration::from_millis(10), TimerType::Timeout, 13_u32, None);
        advance(Duration::from_millis(10)).await;

        let mut cx = Context::from_waker(noop_waker_ref());
        let result = queue.poll_timers(&mut cx);

        assert_eq!(result, Poll::Ready(vec![13]));
        assert!(!queue.has_blocking_timers());
        assert!(!queue.has_scheduled_timers());
        assert!(queue.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn interval_timer_requeues_after_firing() {
        let queue = TimerQueue::new();
        queue.add_timer(Duration::from_millis(10), TimerType::Interval, 17_u32, None);
        advance(Duration::from_millis(10)).await;

        let mut cx = Context::from_waker(noop_waker_ref());
        let result = queue.poll_timers(&mut cx);

        assert_eq!(result, Poll::Ready(vec![17]));
        assert!(queue.has_blocking_timers());
        assert!(queue.has_scheduled_timers());
        assert!(!queue.is_empty());
        assert_eq!(queue.len(), 1);
    }
}
