use std::fmt;

/// A committed input could not be read or validated.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct InputError {
    pub file: String,
    pub key: String,
    pub detail: String,
}

impl InputError {
    pub fn new(file: impl Into<String>, key: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            key: key.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.key.is_empty() {
            write!(f, "{}: {}", self.file, self.detail)
        } else {
            write!(f, "{} at {}: {}", self.file, self.key, self.detail)
        }
    }
}

impl std::error::Error for InputError {}
