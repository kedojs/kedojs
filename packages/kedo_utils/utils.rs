use rust_jsc::{
    JSContext, JSError, JSObject, JSResult, JSTypedArray, JSTypedArrayType,
    PrivateDataMut, PrivateDataRef, PrivateDataSetStatus, PrivateDataTakeResult,
    ProtectedObject,
};
use std::{error::Error, fmt};

#[macro_export]
macro_rules! js_error {
    ($ctx:expr, $msg:expr) => {{
        JSError::with_message($ctx, $msg)?
    }};
}

#[macro_export]
macro_rules! js_error_typ {
    ($ctx:expr, $msg:expr) => {{
        JSError::new_typ($ctx, $msg)?
    }};
}

#[macro_export]
macro_rules! js_undefined {
    ($ctx:expr) => {
        JSValue::undefined($ctx)
    };
}

#[macro_export]
macro_rules! js_null {
    ($ctx:expr) => {
        JSValue::null($ctx)
    };
}

/// Borrows typed private data from a JavaScript object.
///
/// The returned guard is tied to the current synchronous callback frame. Do not
/// store it or hold it across an await point.
pub fn downcast_ref<T: 'static>(this: &JSObject) -> Option<PrivateDataRef<'_, T>> {
    this.get_private_data::<T>()
}

/// Mutably borrows typed private data from a JavaScript object.
///
/// The returned guard is tied to the current synchronous callback frame. Async
/// work must use `InFlightPrivateData` or `OneShotPrivateData` instead of
/// holding this guard across an await point.
pub fn downcast_ref_mut<T: 'static>(this: &JSObject) -> Option<PrivateDataMut<'_, T>> {
    this.get_private_data_mut::<T>()
}

/// Wrapper for private data that is intentionally consumed exactly once.
///
/// Use this for resources where a successful operation permanently spends the
/// JS object, such as a one-shot response channel. A second use should return a
/// JavaScript resource error.
pub struct OneShotPrivateData<T: 'static> {
    data: T,
}

impl<T: 'static> OneShotPrivateData<T> {
    /// Takes ownership of typed private data from `object`.
    ///
    /// # Errors
    ///
    /// Returns `PrivateDataTakeError` when the object has no data, has data of
    /// a different type, or cannot be taken because it is borrowed.
    pub fn take(object: JSObject) -> Result<Self, PrivateDataTakeError> {
        take_private_data(&object).map(|data| Self { data })
    }

    /// Consumes the wrapper and returns the owned resource.
    pub fn into_inner(self) -> T {
        self.data
    }
}

/// Error returned when a private-data resource cannot be taken from a JS object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivateDataTakeError {
    /// The private-data slot is empty.
    Empty,
    /// The private-data slot holds a different Rust type and was left untouched.
    TypeMismatch,
    /// The private-data slot is currently borrowed and was left untouched.
    Borrowed,
}

impl PrivateDataTakeError {
    fn from_take_result<T>(result: PrivateDataTakeResult<T>) -> Result<T, Self> {
        match result {
            PrivateDataTakeResult::Taken(data) => Ok(data),
            PrivateDataTakeResult::Empty => Err(Self::Empty),
            PrivateDataTakeResult::TypeMismatch => Err(Self::TypeMismatch),
            PrivateDataTakeResult::Borrowed => Err(Self::Borrowed),
        }
    }
}

impl fmt::Display for PrivateDataTakeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self {
            Self::Empty => "private-data slot is empty",
            Self::TypeMismatch => "private-data slot holds a different Rust type",
            Self::Borrowed => "private-data slot is currently borrowed",
        };
        formatter.write_str(reason)
    }
}

impl Error for PrivateDataTakeError {}

/// Error returned when an in-flight private-data resource cannot be restored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrivateDataRestoreError {
    status: PrivateDataSetStatus,
}

impl PrivateDataRestoreError {
    /// Returns the underlying rust-jsc private-data status.
    pub fn status(&self) -> PrivateDataSetStatus {
        self.status
    }
}

impl fmt::Display for PrivateDataRestoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "private data restore failed with status {:?}",
            self.status
        )
    }
}

impl Error for PrivateDataRestoreError {}

/// Guard for a private-data resource that is temporarily moved out of a JS object.
///
/// The guard protects the owning JS object while async work holds the resource.
/// Call `restore` after successful completion. If the future is cancelled, the
/// guard attempts to restore the data in `Drop`.
pub struct InFlightPrivateData<T: 'static> {
    object: ProtectedObject,
    data: Option<T>,
}

impl<T: 'static> InFlightPrivateData<T> {
    /// Takes typed private data from `object` and protects the object.
    ///
    /// # Errors
    ///
    /// Returns `PrivateDataTakeError` when the resource cannot be taken. Callers
    /// should convert that into a JavaScript resource error.
    pub fn take(object: JSObject) -> Result<Self, PrivateDataTakeError> {
        let object = ProtectedObject::new(object);
        let data = take_private_data(&object)?;
        Ok(Self {
            object,
            data: Some(data),
        })
    }

    /// Restores the resource to the protected object.
    ///
    /// # Errors
    ///
    /// Returns `PrivateDataRestoreError` when JavaScriptCore rejects the
    /// restore or the private-data slot is no longer in the expected state.
    /// Treat this as a terminal resource error for the JavaScript operation.
    pub fn restore(mut self) -> Result<(), PrivateDataRestoreError> {
        self.restore_inner()
    }

    /// Returns a mutable reference to the in-flight Rust resource.
    pub fn data_mut(&mut self) -> Option<&mut T> {
        self.data.as_mut()
    }

    fn restore_inner(&mut self) -> Result<(), PrivateDataRestoreError> {
        match self.data.take() {
            Some(data) => {
                let status = restore_private_data(&self.object, data);
                if status.is_success() {
                    Ok(())
                } else {
                    Err(PrivateDataRestoreError { status })
                }
            }
            None => Ok(()),
        }
    }
}

impl<T: 'static> Drop for InFlightPrivateData<T> {
    fn drop(&mut self) {
        if self.data.is_some() {
            let _ = self.restore_inner();
        }
    }
}

fn take_private_data<T: 'static>(object: &JSObject) -> Result<T, PrivateDataTakeError> {
    PrivateDataTakeError::from_take_result(object.take_private_data::<T>())
}

/// Restores typed private data to a JavaScript object after an async handoff.
///
/// This helper owns the KedoJS unsafe boundary for private-data restoration.
/// Callers must check the returned status before continuing.
fn restore_private_data<T: 'static>(this: &JSObject, data: T) -> PrivateDataSetStatus {
    // SAFETY: KedoJS uses this only after `take_private_data::<T>` removed the
    // same typed resource from the same protected JS object for async work.
    // `set_private_data` reports unsupported, borrowed, and replacement states;
    // callers must check the returned status before continuing.
    unsafe { this.set_private_data(data) }
}

/// Creates a `Uint8Array` whose backing store is owned by JavaScriptCore.
///
/// # Errors
///
/// Returns a JavaScriptCore error if the typed-array allocation or backing-store
/// transfer fails.
pub fn uint8_array_from_bytes(ctx: &JSContext, bytes: Vec<u8>) -> JSResult<JSTypedArray> {
    JSTypedArray::with_owned_bytes(ctx, bytes, JSTypedArrayType::Uint8Array)
}

/// Converts an optional value into a JavaScript argument error.
///
/// # Errors
///
/// Returns a JavaScript `TypeError` when `value` is `None`.
pub fn map_err_from_option<T>(ctx: &JSContext, value: Option<T>) -> Result<T, JSError> {
    match value {
        Some(value) => Ok(value),
        None => Err(JSError::new_typ(ctx, "Expected 1 argument")?),
    }
}
