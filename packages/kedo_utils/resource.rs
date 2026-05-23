use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InFlightResourceError {
    InFlight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OneShotResourceError {
    Taken,
}

impl fmt::Display for InFlightResourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InFlight => formatter.write_str("resource operation already in flight"),
        }
    }
}

impl std::error::Error for InFlightResourceError {}

impl fmt::Display for OneShotResourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Taken => formatter.write_str("resource already consumed"),
        }
    }
}

impl std::error::Error for OneShotResourceError {}

pub enum InFlightResource<T> {
    Ready(T),
    InFlight,
}

pub enum OneShotResource<T> {
    Available(T),
    Taken,
}

impl<T> InFlightResource<T> {
    pub fn ready(value: T) -> Self {
        Self::Ready(value)
    }

    pub fn take_ready(&mut self) -> Result<T, InFlightResourceError> {
        match std::mem::replace(self, Self::InFlight) {
            Self::Ready(value) => Ok(value),
            Self::InFlight => Err(InFlightResourceError::InFlight),
        }
    }

    pub fn restore_ready(&mut self, value: T) {
        *self = Self::Ready(value);
    }

    pub fn ready_mut(&mut self) -> Result<&mut T, InFlightResourceError> {
        match self {
            Self::Ready(value) => Ok(value),
            Self::InFlight => Err(InFlightResourceError::InFlight),
        }
    }

    pub fn is_in_flight(&self) -> bool {
        matches!(self, Self::InFlight)
    }
}

impl<T> OneShotResource<T> {
    pub fn available(value: T) -> Self {
        Self::Available(value)
    }

    pub fn take(&mut self) -> Result<T, OneShotResourceError> {
        match std::mem::replace(self, Self::Taken) {
            Self::Available(value) => Ok(value),
            Self::Taken => Err(OneShotResourceError::Taken),
        }
    }

    pub fn is_taken(&self) -> bool {
        matches!(self, Self::Taken)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        InFlightResource, InFlightResourceError, OneShotResource, OneShotResourceError,
    };

    #[test]
    fn take_ready_marks_resource_in_flight_until_restored() {
        let mut resource = InFlightResource::ready(7);

        assert_eq!(resource.take_ready().unwrap(), 7);
        assert!(resource.is_in_flight());
        assert!(matches!(
            resource.take_ready(),
            Err(InFlightResourceError::InFlight)
        ));

        resource.restore_ready(11);
        assert_eq!(*resource.ready_mut().unwrap(), 11);
    }

    #[test]
    fn one_shot_resource_can_be_consumed_once() {
        let mut resource = OneShotResource::available(7);

        assert_eq!(resource.take().unwrap(), 7);
        assert!(resource.is_taken());
        assert!(matches!(resource.take(), Err(OneShotResourceError::Taken)));
    }
}
