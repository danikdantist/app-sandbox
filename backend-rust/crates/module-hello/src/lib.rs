//! Pure domain module that builds the greeting returned by the `Hello` service.

use std::sync::Arc;

use chrono::{DateTime, FixedOffset, Local};

/// Clock function returning the current timestamp with its local or fixed offset.
pub type ClockFn = Arc<dyn Fn() -> DateTime<FixedOffset> + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum HelloError {
    #[error("hello: backend name is required")]
    EmptyBackend,
}

/// Builds greetings with the backend name and current wall clock time.
pub struct HelloModule {
    backend: String,
    now: ClockFn,
}

impl HelloModule {
    pub fn new(backend: impl Into<String>, now: Option<ClockFn>) -> Result<Self, HelloError> {
        let backend = backend.into();
        if backend.trim().is_empty() {
            return Err(HelloError::EmptyBackend);
        }
        let now = now.unwrap_or_else(|| Arc::new(|| Local::now().fixed_offset()));
        Ok(Self { backend, now })
    }

    /// Returns the full greeting string for the current moment.
    pub fn greet(&self) -> String {
        let time = (self.now)().format("%H:%M:%S");
        format!("Привет, я {}, сейчас {time}", self.backend)
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    #[test]
    fn formats_greeting_with_clock() {
        let fixed: ClockFn = Arc::new(|| {
            FixedOffset::east_opt(0)
                .unwrap()
                .with_ymd_and_hms(2026, 11, 26, 10, 0, 7)
                .unwrap()
        });
        let module = HelloModule::new("Rust", Some(fixed)).unwrap();
        assert_eq!(module.greet(), "Привет, я Rust, сейчас 10:00:07");
    }

    #[test]
    fn rejects_empty_backend() {
        assert!(HelloModule::new("  ", None).is_err());
    }
}
