use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use kedo_std::{TimerQueue, TimerType};
use std::task::{Context, RawWaker, RawWakerVTable, Waker};
use tokio::runtime::Runtime;
use tokio::time::Duration;

/// Create a no-op waker for polling benchmarks.
fn noop_waker() -> Waker {
    fn noop(_: *const ()) {}
    fn clone(p: *const ()) -> RawWaker {
        RawWaker::new(p, &VTABLE)
    }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) }
}

/// Benchmark: TimerQueue::add_timer insertion.
///
/// WHY: Every setTimeout/setInterval call goes through add_timer.
/// This measures: BTreeMap insertion + HashMap insertion + optional
/// sleep timer update. With many active timers, BTreeMap insertion
/// degrades from O(log n) with poor cache locality.
///
/// NOTE: Requires Tokio runtime because add_timer calls sleep_until internally.
fn bench_timer_add(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let mut group = c.benchmark_group("timer_add");

    for count in [10, 100, 1000] {
        group.bench_with_input(
            BenchmarkId::new("add_timeout", count),
            &count,
            |b, &count| {
                b.iter(|| {
                    let _guard = rt.enter();
                    let queue = TimerQueue::<u64>::new();
                    for i in 0..count {
                        queue.add_timer(
                            Duration::from_millis(black_box(i as u64 * 10 + 100)),
                            TimerType::Timeout,
                            black_box(i as u64),
                            None,
                        );
                    }
                });
            },
        );
    }

    group.finish();
}

/// Benchmark: TimerQueue::clear_timer removal.
///
/// WHY: clearTimeout/clearInterval calls clear_timer. This removes
/// the callback from the HashMap but does NOT remove from BTreeMap
/// (checked lazily during poll). Measures HashMap removal cost.
fn bench_timer_clear(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    c.bench_function("timer_clear_100", |b| {
        b.iter_batched(
            || {
                let _guard = rt.enter();
                let queue = TimerQueue::<u64>::new();
                let ids: Vec<_> = (0..100)
                    .map(|i| {
                        queue.add_timer(
                            Duration::from_millis(i * 10 + 1000),
                            TimerType::Timeout,
                            i as u64,
                            None,
                        )
                    })
                    .collect();
                (queue, ids)
            },
            |(queue, ids)| {
                for id in &ids {
                    queue.clear_timer(black_box(id));
                }
            },
            criterion::BatchSize::SmallInput,
        );
    });
}

/// Benchmark: TimerQueue::poll_timers with no expired timers.
///
/// WHY: poll_timers runs on every event loop tick. When no timers
/// are expired, it should be O(1) — just check the sleep future.
/// If this is slow, it means unnecessary work per tick.
fn bench_timer_poll_no_expired(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let mut group = c.benchmark_group("timer_poll");

    group.bench_function("no_expired_empty", |b| {
        let _guard = rt.enter();
        let queue = TimerQueue::<u64>::new();
        let waker = noop_waker();
        let mut cx = Context::from_waker(&waker);
        b.iter(|| {
            let _ = black_box(queue.poll_timers(&mut cx));
        });
    });

    group.bench_function("no_expired_100_pending", |b| {
        let _guard = rt.enter();
        let queue = TimerQueue::<u64>::new();
        for i in 0..100 {
            queue.add_timer(
                Duration::from_secs(3600 + i), // Far in the future
                TimerType::Timeout,
                i as u64,
                None,
            );
        }
        let waker = noop_waker();
        let mut cx = Context::from_waker(&waker);
        b.iter(|| {
            let _ = black_box(queue.poll_timers(&mut cx));
        });
    });

    group.finish();
}

/// Benchmark: TimerQueue::add_timer for interval timers.
///
/// WHY: Interval timers are re-inserted on every fire. This
/// measures whether interval re-insertion has different cost
/// than one-shot timeout insertion.
fn bench_timer_add_interval(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    c.bench_function("add_interval_100", |b| {
        b.iter(|| {
            let _guard = rt.enter();
            let queue = TimerQueue::<u64>::new();
            for i in 0..100 {
                queue.add_timer(
                    Duration::from_millis(black_box(i as u64 * 10 + 100)),
                    TimerType::Interval,
                    black_box(i as u64),
                    None,
                );
            }
        });
    });
}

/// Benchmark: TimerQueue is_empty check.
///
/// WHY: Called every event loop tick to decide whether to continue.
/// Must be O(1) — checks ref_count or BTreeMap emptiness.
fn bench_timer_is_empty(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();

    c.bench_function("is_empty_empty", |b| {
        let _guard = rt.enter();
        let queue = TimerQueue::<u64>::new();
        b.iter(|| {
            black_box(queue.is_empty());
        });
    });

    c.bench_function("is_empty_100", |b| {
        let _guard = rt.enter();
        let queue = TimerQueue::<u64>::new();
        for i in 0..100 {
            queue.add_timer(
                Duration::from_secs(3600 + i),
                TimerType::Timeout,
                i as u64,
                None,
            );
        }
        b.iter(|| {
            black_box(queue.is_empty());
        });
    });
}

criterion_group!(
    benches,
    bench_timer_add,
    bench_timer_clear,
    bench_timer_poll_no_expired,
    bench_timer_add_interval,
    bench_timer_is_empty,
);
criterion_main!(benches);
