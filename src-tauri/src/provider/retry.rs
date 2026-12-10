// MeshyForge — retry classification and backoff (TDD §12.2, ADR-0026)
//
// The one place that decides what a provider failure means for a caller that
// is allowed to try again. Pure: no clock, no I/O, no sleeping. The task
// tracker turns the answer into a `next_attempt_at` on its ledger row.
//
// Provider-agnostic on purpose: it reads `ProviderError`, never a Meshy type.

use super::ProviderError;
use std::time::Duration;

/// What kind of failure this was, in terms of what to do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryClass {
    /// HTTP 429. Back off exponentially.
    RateLimited,
    /// HTTP 5xx. The provider is unwell; wait a fixed time.
    ServerError,
    /// The request got no response in time.
    Timeout,
    /// DNS failure, refused connection, dropped connection.
    Network,
    /// The account cannot be used right now: missing or rejected key (401,
    /// 403) or no credits (402). Retrying soon cannot help; retrying much
    /// later can, once the user has fixed it.
    Blocked,
    /// HTTP 404. The provider does not have this resource.
    NotFound,
    /// Anything else. The same request will fail the same way.
    Permanent,
}

impl RetryClass {
    /// True when the failure says nothing about the task itself, so it must
    /// never count toward abandoning the task.
    pub fn is_transient(self) -> bool {
        matches!(
            self,
            Self::RateLimited | Self::ServerError | Self::Timeout | Self::Network | Self::Blocked
        )
    }
}

fn classify_status(status: reqwest::StatusCode) -> RetryClass {
    match status.as_u16() {
        429 => RetryClass::RateLimited,
        401..=403 => RetryClass::Blocked,
        404 => RetryClass::NotFound,
        500..=599 => RetryClass::ServerError,
        _ => RetryClass::Permanent,
    }
}

pub fn classify(error: &ProviderError) -> RetryClass {
    match error {
        ProviderError::ApiError { status, .. } => classify_status(*status),
        ProviderError::DownloadFailed(status) => classify_status(*status),
        ProviderError::Network(error) if error.is_timeout() => RetryClass::Timeout,
        ProviderError::Network(_) => RetryClass::Network,
        ProviderError::MissingApiKey | ProviderError::InvalidApiKey => RetryClass::Blocked,
        ProviderError::DownloadTooLarge { .. }
        | ProviderError::Filesystem(_)
        | ProviderError::Json(_) => RetryClass::Permanent,
    }
}

/// How long to wait before the next attempt. `attempt` is the number of
/// consecutive failures so far, counting this one (so the first failure is 1).
///
/// The transient rows are TDD §12.2. `Blocked`, `NotFound` and `Permanent`
/// have no row there because the document does not retry them; a caller that
/// re-checks them anyway (the tracker does, a bounded number of times) uses
/// these spacings.
pub fn backoff_delay(class: RetryClass, attempt: u32) -> Duration {
    let seconds = match class {
        // 5s → 10s → 20s → 40s, then stays at 40s.
        RetryClass::RateLimited => 5u64 << attempt.saturating_sub(1).min(3),
        RetryClass::ServerError => 10,
        RetryClass::Timeout => 15,
        RetryClass::Network => 5,
        RetryClass::Blocked => 60,
        RetryClass::NotFound => 10,
        RetryClass::Permanent => 60,
    };
    Duration::from_secs(seconds)
}

/// A stable, log-safe code for a failure: never a provider message or a URL.
pub fn error_code(error: &ProviderError) -> String {
    match error {
        ProviderError::ApiError { status, .. } => format!("API_ERROR_{}", status.as_u16()),
        ProviderError::DownloadFailed(status) => format!("DOWNLOAD_ERROR_{}", status.as_u16()),
        ProviderError::DownloadTooLarge { .. } => "DOWNLOAD_TOO_LARGE".to_string(),
        ProviderError::Network(error) if error.is_timeout() => "TIMEOUT".to_string(),
        ProviderError::Network(_) => "NETWORK_ERROR".to_string(),
        ProviderError::Filesystem(_) => "FILESYSTEM_ERROR".to_string(),
        ProviderError::Json(_) => "INVALID_RESPONSE".to_string(),
        ProviderError::MissingApiKey | ProviderError::InvalidApiKey => {
            "MISSING_API_KEY".to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api_error(status: u16) -> ProviderError {
        ProviderError::ApiError {
            status: reqwest::StatusCode::from_u16(status).unwrap(),
            body: String::new(),
        }
    }

    #[test]
    fn classifies_http_statuses_by_what_to_do_next() {
        assert_eq!(classify(&api_error(429)), RetryClass::RateLimited);
        for status in [500, 502, 503] {
            assert_eq!(classify(&api_error(status)), RetryClass::ServerError);
        }
        for status in [401, 402, 403] {
            assert_eq!(classify(&api_error(status)), RetryClass::Blocked);
        }
        assert_eq!(classify(&api_error(404)), RetryClass::NotFound);
        assert_eq!(classify(&api_error(400)), RetryClass::Permanent);
        assert_eq!(classify(&ProviderError::MissingApiKey), RetryClass::Blocked);
    }

    #[tokio::test]
    async fn classifies_a_refused_connection_as_a_network_failure() {
        // Port 1 on loopback is not listening, so the connection is refused
        // without any real network access.
        let error = reqwest::Client::new()
            .get("http://127.0.0.1:1/")
            .send()
            .await
            .expect_err("nothing listens on port 1");
        let error = ProviderError::Network(error);

        assert_eq!(classify(&error), RetryClass::Network);
        assert_eq!(error_code(&error), "NETWORK_ERROR");
    }

    #[test]
    fn rate_limit_backoff_follows_the_documented_schedule_and_is_capped() {
        let seconds: Vec<u64> = (1..=6)
            .map(|attempt| backoff_delay(RetryClass::RateLimited, attempt).as_secs())
            .collect();
        assert_eq!(seconds, vec![5, 10, 20, 40, 40, 40]);
        // Attempt 0 is not a real input; it must not underflow or panic.
        assert_eq!(backoff_delay(RetryClass::RateLimited, 0).as_secs(), 5);
        assert_eq!(
            backoff_delay(RetryClass::RateLimited, u32::MAX).as_secs(),
            40
        );
    }

    #[test]
    fn fixed_delays_match_the_documented_table() {
        assert_eq!(backoff_delay(RetryClass::ServerError, 1).as_secs(), 10);
        assert_eq!(backoff_delay(RetryClass::ServerError, 2).as_secs(), 10);
        assert_eq!(backoff_delay(RetryClass::Timeout, 1).as_secs(), 15);
        assert_eq!(backoff_delay(RetryClass::Network, 1).as_secs(), 5);
    }

    #[test]
    fn only_failures_unrelated_to_the_task_are_transient() {
        for class in [
            RetryClass::RateLimited,
            RetryClass::ServerError,
            RetryClass::Timeout,
            RetryClass::Network,
            RetryClass::Blocked,
        ] {
            assert!(class.is_transient(), "{class:?}");
        }
        assert!(!RetryClass::NotFound.is_transient());
        assert!(!RetryClass::Permanent.is_transient());
    }

    #[test]
    fn error_codes_never_carry_the_provider_body() {
        let error = ProviderError::ApiError {
            status: reqwest::StatusCode::TOO_MANY_REQUESTS,
            body: "https://assets.meshy.ai/secret?Signature=abc".to_string(),
        };
        assert_eq!(error_code(&error), "API_ERROR_429");
    }
}
