//! Small readers for values in the services' JSON replies.

use serde_json::Value;

/// A percentage, clamped to 0–100; `None` when missing or not a finite number.
pub(crate) fn pct(v: &Value) -> Option<f64> {
    v.as_f64().filter(|p| p.is_finite()).map(|p| p.clamp(0.0, 100.0))
}
