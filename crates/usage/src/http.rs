//! The one JSON request every service is read with: same timeout, same error mapping.

use std::time::Duration;

use serde_json::Value;

use crate::model::UsageError;

const TIMEOUT: Duration = Duration::from_secs(8);
/// Wait after HTTP 429 when the service does not say how long.
const DEFAULT_RETRY_SECS: u64 = 300;

/// Sends `req` and reads its JSON reply. `what` names the reply in a format error. A refused
/// sign-in stays `Http(401 | 403)`; see [`signed_out`].
pub(crate) async fn json(req: reqwest::RequestBuilder, what: &str) -> Result<Value, UsageError> {
    let res = req
        .header("accept", "application/json")
        .timeout(TIMEOUT)
        .send()
        .await
        // Without the address: it may name the account.
        .map_err(|e| UsageError::Network(e.without_url().to_string()))?;
    match res.status().as_u16() {
        429 => {
            let wait = res.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse().ok());
            Err(UsageError::RateLimited(wait.unwrap_or(DEFAULT_RETRY_SECS)))
        }
        200..=299 => res.json::<Value>().await.map_err(|_| UsageError::Format(what.into())),
        status => Err(UsageError::Http(status)),
    }
}

/// For services with a single session: a refused token means it is over.
pub(crate) fn signed_out(e: UsageError) -> UsageError {
    match e {
        UsageError::Http(401 | 403) => UsageError::SessionExpired,
        e => e,
    }
}
