//! Measured generation statistics.
//!
//! A rate is present only when both the output token count and a positive
//! generation duration were reported by the local model service.

use serde::{Deserialize, Serialize};

/// Statistics for one completed diagnostic action.
///
/// `first_text_ms` is measured from the start of the original action, including
/// failed attempts. A successful result always has a non-empty text frame, so
/// the value is a real measurement rather than a sentinel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationMetrics {
    /// `eval_count` from the terminal Ollama frame, when present.
    pub output_tokens: Option<u64>,
    /// `eval_duration` in nanoseconds, when present.
    pub generation_duration_ns: Option<u64>,
    /// `eval_count * 1_000_000_000 / eval_duration`, when computable.
    pub tokens_per_second: Option<f64>,
    /// Milliseconds from action start to the first non-empty content frame.
    pub first_text_ms: u64,
    /// Milliseconds for the whole action, including retries.
    pub total_ms: u64,
    /// Number of upstream attempts, including a retry.
    pub attempts: u8,
}

/// Computes generation throughput without inventing a value.
///
/// Missing counters, a zero duration and non-finite results all produce `None`.
pub fn tokens_per_second(
    output_tokens: Option<u64>,
    generation_duration_ns: Option<u64>,
) -> Option<f64> {
    let count = output_tokens?;
    let duration = generation_duration_ns?;
    if duration == 0 {
        return None;
    }
    let rate = count as f64 * 1_000_000_000.0 / duration as f64;
    rate.is_finite().then_some(rate)
}

#[cfg(test)]
mod tests {
    use super::{GenerationMetrics, tokens_per_second};

    #[test]
    fn rate_uses_eval_count_over_eval_duration() {
        assert_eq!(
            tokens_per_second(Some(100), Some(2_000_000_000)),
            Some(50.0)
        );
        assert_eq!(tokens_per_second(Some(3), Some(2_000_000_000)), Some(1.5));
    }

    #[test]
    fn missing_or_zero_counters_produce_no_rate() {
        assert_eq!(tokens_per_second(None, Some(2_000_000_000)), None);
        assert_eq!(tokens_per_second(Some(10), None), None);
        assert_eq!(tokens_per_second(None, None), None);
        assert_eq!(tokens_per_second(Some(10), Some(0)), None);
    }

    #[test]
    fn metrics_serialize_with_camel_case_fields() {
        let metrics = GenerationMetrics {
            output_tokens: Some(10),
            generation_duration_ns: Some(1_000_000_000),
            tokens_per_second: Some(10.0),
            first_text_ms: 12,
            total_ms: 34,
            attempts: 1,
        };
        let value = serde_json::to_value(metrics).expect("serialize metrics");
        assert_eq!(value["outputTokens"], 10);
        assert_eq!(value["generationDurationNs"], 1_000_000_000_u64);
        assert_eq!(value["tokensPerSecond"], 10.0);
        assert_eq!(value["firstTextMs"], 12);
        assert_eq!(value["totalMs"], 34);
        assert_eq!(value["attempts"], 1);
    }
}
