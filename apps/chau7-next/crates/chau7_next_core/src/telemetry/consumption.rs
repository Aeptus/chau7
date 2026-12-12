//! Per-tab and per-provider usage totals for telemetry and analytics.

/// AI token usage aggregated per tab from the telemetry database.
#[derive(Debug, Clone, PartialEq)]
pub struct TabTokenConsumption {
    pub tab_id: String,
    pub run_count: i64,
    pub priced_run_count: i64,
    pub missing_cost_run_count: i64,
    pub total_input_tokens: i64,
    pub total_cached_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_reasoning_output_tokens: i64,
    pub total_cost_usd: f64,
    /// Most recent provider for this tab (e.g. "claude").
    pub last_provider: Option<String>,
    /// Most recent repo path, falling back to the last working directory.
    pub last_location_path: Option<String>,
}

impl TabTokenConsumption {
    /// Optional counters default to 0 and optional strings to `None`.
    pub fn new(
        tab_id: &str,
        run_count: i64,
        total_input_tokens: i64,
        total_output_tokens: i64,
        total_cost_usd: f64,
    ) -> Self {
        Self {
            tab_id: tab_id.to_string(),
            run_count,
            priced_run_count: 0,
            missing_cost_run_count: 0,
            total_input_tokens,
            total_cached_input_tokens: 0,
            total_output_tokens,
            total_reasoning_output_tokens: 0,
            total_cost_usd,
            last_provider: None,
            last_location_path: None,
        }
    }

    pub fn id(&self) -> &str {
        &self.tab_id
    }

    pub fn total_billable_tokens(&self) -> i64 {
        self.total_input_tokens
            + self.total_cached_input_tokens
            + self.total_output_tokens
            + self.total_reasoning_output_tokens
    }
}

/// AI token usage aggregated per provider from the telemetry database.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProviderConsumptionStats {
    pub provider: String,
    pub run_count: i64,
    pub priced_run_count: i64,
    pub missing_cost_run_count: i64,
    /// None is legacy/unknown; Some(0) means the queried runs had no token counters.
    #[serde(default)]
    pub token_observed_run_count: Option<i64>,
    pub total_input_tokens: i64,
    pub total_cached_input_tokens: i64,
    #[serde(default)]
    pub total_cache_creation_input_tokens: i64,
    #[serde(default)]
    pub total_cache_read_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_reasoning_output_tokens: i64,
    pub total_cost_usd: f64,
}

impl ProviderConsumptionStats {
    /// Optional counters default to 0.
    pub fn new(
        provider: &str,
        run_count: i64,
        total_input_tokens: i64,
        total_output_tokens: i64,
        total_cost_usd: f64,
    ) -> Self {
        Self {
            provider: provider.to_string(),
            run_count,
            priced_run_count: 0,
            missing_cost_run_count: 0,
            token_observed_run_count: None,
            total_input_tokens,
            total_cached_input_tokens: 0,
            total_cache_creation_input_tokens: 0,
            total_cache_read_input_tokens: 0,
            total_output_tokens,
            total_reasoning_output_tokens: 0,
            total_cost_usd,
        }
    }

    pub fn uncategorized_cached_input_tokens(&self) -> i64 {
        self.total_cached_input_tokens
            .saturating_sub(self.total_cache_creation_input_tokens)
            .saturating_sub(self.total_cache_read_input_tokens)
            .max(0)
    }

    pub fn id(&self) -> &str {
        &self.provider
    }

    pub fn total_billable_tokens(&self) -> i64 {
        self.total_input_tokens
            + self.total_cached_input_tokens
            + self.total_output_tokens
            + self.total_reasoning_output_tokens
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_cache_categories_preserve_legacy_defaults_and_billable_total() {
        let mut stats = ProviderConsumptionStats::new("claude", 1, 100, 10, 0.1);
        stats.total_cached_input_tokens = 75;
        stats.total_cache_creation_input_tokens = 20;
        stats.total_cache_read_input_tokens = 30;
        stats.total_reasoning_output_tokens = 2;
        assert_eq!(stats.uncategorized_cached_input_tokens(), 25);
        assert_eq!(stats.total_billable_tokens(), 187);
        let mut old = serde_json::to_value(&stats).unwrap();
        old.as_object_mut()
            .unwrap()
            .remove("total_cache_creation_input_tokens");
        old.as_object_mut()
            .unwrap()
            .remove("total_cache_read_input_tokens");
        old.as_object_mut()
            .unwrap()
            .remove("token_observed_run_count");
        let restored: ProviderConsumptionStats = serde_json::from_value(old).unwrap();
        assert_eq!(restored.token_observed_run_count, None);
        assert_eq!(restored.total_cache_creation_input_tokens, 0);
        assert_eq!(restored.total_cache_read_input_tokens, 0);
        assert_eq!(restored.uncategorized_cached_input_tokens(), 75);
        assert_eq!(restored.total_billable_tokens(), 187);
        stats.total_cache_read_input_tokens = 100;
        assert_eq!(stats.uncategorized_cached_input_tokens(), 0);
    }

    #[test]
    fn test_consumption_totals() {
        let mut t = TabTokenConsumption::new("tab", 3, 100, 50, 1.5);
        t.total_cached_input_tokens = 10;
        t.total_reasoning_output_tokens = 5;
        assert_eq!(t.total_billable_tokens(), 165);
        assert_eq!(t.id(), "tab");
        let mut p = ProviderConsumptionStats::new("claude", 3, 100, 50, 1.5);
        p.total_cached_input_tokens = 1;
        assert_eq!(p.total_billable_tokens(), 151);
        assert_eq!(p.id(), "claude");
    }
}
