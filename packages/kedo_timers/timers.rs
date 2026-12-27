use kedo_core::{try_state, JsProctectedCallable};
use kedo_utils::define_globals;
use rust_jsc::{callback, CallbackContext, JSFunction, JSResult, JSValue, Rest};
use tokio::time::Duration;

pub struct Timer {}

impl Timer {
    fn timeout_ms(delay: Option<f64>) -> u64 {
        let Some(delay) = delay else {
            return 0;
        };
        if !delay.is_finite() || delay <= 0.0 {
            return 0;
        }

        delay.min(i32::MAX as f64) as u64
    }

    fn add_timer(
        ctx: &CallbackContext,
        function: JSFunction,
        delay: Option<f64>,
        args: Rest<JSValue>,
        timer_type: kedo_std::TimerType,
    ) -> JSResult<usize> {
        let state = try_state(ctx)?;
        let timeout = Self::timeout_ms(delay);
        let id = state.timers().add_timer(
            Duration::from_millis(timeout),
            timer_type,
            JsProctectedCallable::new(function, args.into_vec()),
            None,
        );
        Ok(id)
    }

    #[callback]
    fn set_timeout(
        ctx: CallbackContext,
        function: JSFunction,
        delay: Option<f64>,
        args: Rest<JSValue>,
    ) -> JSResult<usize> {
        Timer::add_timer(&ctx, function, delay, args, kedo_std::TimerType::Timeout)
    }

    #[callback]
    fn set_interval(
        ctx: CallbackContext,
        function: JSFunction,
        delay: Option<f64>,
        args: Rest<JSValue>,
    ) -> JSResult<usize> {
        Timer::add_timer(&ctx, function, delay, args, kedo_std::TimerType::Interval)
    }

    #[callback]
    fn clear_timer(ctx: CallbackContext, timer_id: Option<f64>) -> JSResult<()> {
        let state = try_state(&ctx)?;
        if let Some(timer_id) =
            timer_id.filter(|timer_id| timer_id.is_finite() && *timer_id >= 0.0)
        {
            let _ = state.timers().clear_timer(&(timer_id as usize));
        }
        Ok(())
    }
}

define_globals!(
    Timer,
    setTimeout => Timer::set_timeout,
    setInterval => Timer::set_interval,
    clearTimeout => Timer::clear_timer,
    clearInterval => Timer::clear_timer
);
