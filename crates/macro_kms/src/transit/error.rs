use thiserror::Error;

/// Whether a failed Transit call can succeed later.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransitFailureKind {
    Refused,
    Unavailable,
}

/// A failed OpenBao Transit HTTP call.
#[derive(Debug, Error)]
#[error("openbao transit call failed")]
pub struct TransitCallError {
    kind: TransitFailureKind,
}

impl TransitCallError {
    pub const fn kind(&self) -> TransitFailureKind {
        self.kind
    }

    pub const fn refused() -> Self {
        Self {
            kind: TransitFailureKind::Refused,
        }
    }

    pub const fn unavailable() -> Self {
        Self {
            kind: TransitFailureKind::Unavailable,
        }
    }

    pub fn is_retryable(&self) -> bool {
        self.kind == TransitFailureKind::Unavailable
    }

    pub fn from_http_status(status: reqwest::StatusCode) -> Self {
        if status == reqwest::StatusCode::BAD_REQUEST {
            Self::refused()
        } else if status.is_server_error()
            || status == reqwest::StatusCode::SERVICE_UNAVAILABLE
            || status == reqwest::StatusCode::TOO_MANY_REQUESTS
        {
            Self::unavailable()
        } else {
            Self::refused()
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn too_many_requests_is_retryable() {
        let error = TransitCallError::from_http_status(reqwest::StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(error.kind(), TransitFailureKind::Unavailable);
        assert!(error.is_retryable());
    }
}