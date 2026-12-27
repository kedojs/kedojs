/// Fallible clone contract for values that may contain one-shot resources.
///
/// KedoJS uses this for HTTP bodies and requests: byte-backed values can be
/// replayed, while stream-backed values return `None` so redirect/retry code can
/// reject non-replayable requests instead of silently duplicating a consumed
/// stream.
pub trait TryClone: Sized {
    /// Attempt to clone this value.
    fn try_clone(&self) -> Option<Self>;
}
