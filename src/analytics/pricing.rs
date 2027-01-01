//! Built-in reference API pricing table (USD per 1M tokens) with >200K
//! long-context tier support and Cache Savings calculation.

use super::proto::normalize_model_alias;

pub const LONG_CONTEXT_THRESHOLD: u64 = 200_000;
const ONE_MILLION: f64 = 1_000_000.0;

/// Per-1M-token USD pricing for standard (<=200K) and long-context (>200K) tiers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelPricing {
    pub input_per_m: f64,
    pub output_per_m: f64,
    pub cache_read_per_m: f64,
    pub cache_write_per_m: f64,
    pub long_context_threshold: u64,
    pub long_input_per_m: f64,
    pub long_output_per_m: f64,
    pub long_cache_read_per_m: f64,
    pub long_cache_write_per_m: f64,
}

impl ModelPricing {
    const fn flat(input: f64, output: f64, cache_read: f64, cache_write: f64) -> Self {
        Self {
            input_per_m: input,
            output_per_m: output,
            cache_read_per_m: cache_read,
            cache_write_per_m: cache_write,
            long_context_threshold: LONG_CONTEXT_THRESHOLD,
            long_input_per_m: input,
            long_output_per_m: output,
            long_cache_read_per_m: cache_read,
            long_cache_write_per_m: cache_write,
        }
    }

    #[allow(clippy::too_many_arguments)]
    const fn tiered(
        input: f64,
        output: f64,
        cache_read: f64,
        cache_write: f64,
        long_input: f64,
        long_output: f64,
        long_cache_read: f64,
        long_cache_write: f64,
    ) -> Self {
        Self {
            input_per_m: input,
            output_per_m: output,
            cache_read_per_m: cache_read,
            cache_write_per_m: cache_write,
            long_context_threshold: LONG_CONTEXT_THRESHOLD,
            long_input_per_m: long_input,
            long_output_per_m: long_output,
            long_cache_read_per_m: long_cache_read,
            long_cache_write_per_m: long_cache_write,
        }
    }
}

/// Gemini Pro / Neon / Carbon / Orchestrator reference rates (Gemini 2.5 Pro baseline).
const GEMINI_PRO_PRICING: ModelPricing =
    ModelPricing::tiered(1.25, 10.00, 0.125, 1.25, 2.50, 15.00, 0.25, 2.50);

/// Gemini Flash / Hydrogen / Helium reference rates (Gemini 2.5 Flash baseline).
const GEMINI_FLASH_PRICING: ModelPricing =
    ModelPricing::tiered(0.30, 2.50, 0.03, 0.30, 0.60, 3.75, 0.06, 0.60);

/// Gemini Flash-Lite reference rates.
const GEMINI_FLASH_LITE_PRICING: ModelPricing = ModelPricing::flat(0.10, 0.40, 0.01, 0.10);

/// Claude Opus 4 reference rates.
const CLAUDE_OPUS_PRICING: ModelPricing = ModelPricing::flat(15.00, 75.00, 1.50, 18.75);

/// Claude Sonnet 4 / 3.7 / 3.5 reference rates (with >200K long-context tier).
const CLAUDE_SONNET_PRICING: ModelPricing =
    ModelPricing::tiered(3.00, 15.00, 0.30, 3.75, 6.00, 22.50, 0.60, 7.50);

/// Claude Haiku 4 / 3.5 reference rates.
const CLAUDE_HAIKU_PRICING: ModelPricing = ModelPricing::flat(0.80, 4.00, 0.08, 1.00);

/// OpenAI GPT-4o / GPT-5 reference rates.
const OPENAI_FLAGSHIP_PRICING: ModelPricing = ModelPricing::flat(2.50, 10.00, 1.25, 2.50);

/// OpenAI GPT-4o-mini / GPT-5-mini reference rates.
const OPENAI_MINI_PRICING: ModelPricing = ModelPricing::flat(0.15, 0.60, 0.075, 0.15);

/// Cost calculation result for a single LLM request or aggregated bucket.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CostBreakdown {
    pub estimated_cost_usd: f64,
    pub uncached_equivalent_usd: f64,
    pub cache_savings_usd: f64,
    pub is_long_context: bool,
}

/// Look up built-in reference pricing for a model identifier or alias.
pub fn pricing_for_model(model: &str) -> ModelPricing {
    let norm = normalize_model_alias(model);

    if norm.contains("flash-lite") || norm.contains("flash_lite") {
        return GEMINI_FLASH_LITE_PRICING;
    }
    if norm.contains("helium") || norm.contains("hydrogen") || norm.contains("flash") {
        return GEMINI_FLASH_PRICING;
    }
    if norm.contains("neon")
        || norm.contains("carbon")
        || norm.contains("orchestrator")
        || norm.contains("gemini")
    {
        return GEMINI_PRO_PRICING;
    }
    if norm.contains("opus") {
        return CLAUDE_OPUS_PRICING;
    }
    if norm.contains("sonnet") {
        return CLAUDE_SONNET_PRICING;
    }
    if norm.contains("haiku") {
        return CLAUDE_HAIKU_PRICING;
    }
    if norm.contains("mini") || norm.contains("nano") {
        return OPENAI_MINI_PRICING;
    }
    if norm.starts_with("gpt-") || norm.starts_with("o1") || norm.starts_with("o3") {
        return OPENAI_FLAGSHIP_PRICING;
    }

    GEMINI_PRO_PRICING
}

/// Compute Estimated API Value and Cache Savings for a single LLM step.
///
/// Total prompt context is `input_tokens + cache_read_tokens + cache_write_tokens`.
/// When that exceeds `long_context_threshold` (200K), the long-context tier rates apply.
pub fn calculate_step_cost(
    model: &str,
    input_tokens: u64,
    output_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
) -> CostBreakdown {
    let p = pricing_for_model(model);
    let total_prompt = input_tokens
        .saturating_add(cache_read_tokens)
        .saturating_add(cache_write_tokens);
    let is_long = total_prompt > p.long_context_threshold;

    let (in_rate, out_rate, cr_rate, cw_rate) = if is_long {
        (
            p.long_input_per_m,
            p.long_output_per_m,
            p.long_cache_read_per_m,
            p.long_cache_write_per_m,
        )
    } else {
        (
            p.input_per_m,
            p.output_per_m,
            p.cache_read_per_m,
            p.cache_write_per_m,
        )
    };

    let input_cost = (input_tokens as f64 / ONE_MILLION) * in_rate;
    let output_cost = (output_tokens as f64 / ONE_MILLION) * out_rate;
    let cache_read_cost = (cache_read_tokens as f64 / ONE_MILLION) * cr_rate;
    let cache_write_cost = (cache_write_tokens as f64 / ONE_MILLION) * cw_rate;

    let estimated_cost_usd = input_cost + output_cost + cache_read_cost + cache_write_cost;
    let cache_as_uncached = (cache_read_tokens as f64 / ONE_MILLION) * in_rate;
    let uncached_equivalent_usd = input_cost + output_cost + cache_as_uncached + cache_write_cost;
    let cache_savings_usd = (uncached_equivalent_usd - estimated_cost_usd).max(0.0);

    CostBreakdown {
        estimated_cost_usd,
        uncached_equivalent_usd,
        cache_savings_usd,
        is_long_context: is_long,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f64, b: f64) {
        assert!(
            (a - b).abs() < 1e-9,
            "expected {a} to approximately equal {b}"
        );
    }

    #[test]
    fn computes_standard_context_cost_and_cache_savings() {
        // Gemini Pro tier: $1.25/M in, $10.00/M out, $0.125/M cache read
        let cost = calculate_step_cost("gemini-4-neon-medium", 100_000, 10_000, 80_000, 0);
        assert!(!cost.is_long_context);
        // input: 0.125, output: 0.100, cache_read: 0.010 => 0.235
        approx_eq(cost.estimated_cost_usd, 0.235);
        // cache savings: 80k * (1.25 - 0.125) / 1M = 0.090
        approx_eq(cost.cache_savings_usd, 0.090);
        approx_eq(cost.uncached_equivalent_usd, 0.325);
    }

    #[test]
    fn switches_to_long_context_tier_above_200k_prompt_tokens() {
        // 50K uncached + 160K cached = 210K > 200K => triggers long-context rates
        // Gemini Pro >200K: $2.50/M in, $15.00/M out, $0.25/M cache read
        let cost = calculate_step_cost("gemini-4-neon-high", 50_000, 10_000, 160_000, 0);
        assert!(cost.is_long_context);
        // input: 0.125, output: 0.150, cache_read: 0.040 => 0.315
        approx_eq(cost.estimated_cost_usd, 0.315);
        // savings: 160k * (2.50 - 0.25) / 1M = 0.360
        approx_eq(cost.cache_savings_usd, 0.360);
    }

    #[test]
    fn supports_flash_and_claude_models_with_cache_write() {
        let flash = calculate_step_cost("gemini-helium-medium", 1_000_000, 0, 0, 0);
        // 1M > 200K => long-context Flash ($0.60/M)
        assert!(flash.is_long_context);
        approx_eq(flash.estimated_cost_usd, 0.60);

        // Claude Sonnet standard: $3 in, $15 out, $0.30 cache_read, $3.75 cache_write
        let sonnet = calculate_step_cost("claude-sonnet-4-20250514", 10_000, 5_000, 100_000, 20_000);
        assert!(!sonnet.is_long_context);
        // in: 0.03, out: 0.075, cr: 0.03, cw: 0.075 => 0.210
        approx_eq(sonnet.estimated_cost_usd, 0.210);
        // savings: 100k * (3.00 - 0.30) / 1M = 0.270
        approx_eq(sonnet.cache_savings_usd, 0.270);
    }
}
