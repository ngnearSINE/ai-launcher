//! Small readers for values in the services' JSON replies.

use chrono::{DateTime, Utc};
use serde_json::Value;

/// A percentage, clamped to 0–100; `None` when missing or not a finite number.
pub(crate) fn pct(v: &Value) -> Option<f64> {
    v.as_f64().filter(|p| p.is_finite()).map(|p| p.clamp(0.0, 100.0))
}

/// An RFC 3339 time (`2026-11-12T03:00:00Z`).
pub(crate) fn time(v: &Value) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(v.as_str()?).ok().map(|t| t.with_timezone(&Utc))
}
