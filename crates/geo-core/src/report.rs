use serde::Serialize;

use crate::error::GeoError;
use crate::policy::PolicyCheckResult;
use crate::rule::{CheckResult, CheckStatus};

/// Simulated access decision for a specific AI crawler under RFC 9309 `robots.txt` rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AiBotStatus {
    pub bot: String,
    pub provider: String,
    pub purpose: String,
    pub allowed: bool,
    pub matched_group: String,
    pub matched_rule: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_directive: Option<String>,
}

/// Extracted factual summary of the audited document bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DocumentFacts {
    pub url: Option<String>,
    pub checked_path: String,
    pub title: Option<String>,
    pub lang: Option<String>,
    pub visible_char_count: usize,
    pub visible_word_count: usize,
    pub heading_count: usize,
    pub json_ld_types: Vec<String>,
    pub has_robots_txt: bool,
    pub has_llms_txt: bool,
}

/// Objective Pass/Warn/Fail/Skip counts (no arbitrary weights or letter grades).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChecklistSummary {
    pub passed: usize,
    pub warnings: usize,
    pub failed: usize,
    pub skipped: usize,
    /// Total checks that were evaluated (`passed + warnings + failed`).
    pub applicable: usize,
    /// Simple unweighted percentage of applicable checks that passed (`0..=100`).
    pub pass_rate_percent: u8,
}

/// Complete technical GEO audit report returned by [`crate::GeoAnalyzer::analyze`]
/// or [`crate::GeoAnalyzer::analyze_with_policy`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GeoReport {
    pub summary: ChecklistSummary,
    pub facts: DocumentFacts,
    /// Per-crawler RFC 9309 simulation results (populated when `robots.txt` is supplied).
    pub ai_bots: Vec<AiBotStatus>,
    /// Individual specification-based check results.
    pub checks: Vec<CheckResult>,
    /// Policy comparisons evaluated when a [`crate::PolicyConfig`] is supplied.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub policy_checks: Vec<PolicyCheckResult>,
}

impl GeoReport {
    /// Returns true if zero failures occurred across both specification checks and policy checks.
    pub fn has_no_failures(&self) -> bool {
        self.summary.failed == 0
            && !self
                .policy_checks
                .iter()
                .any(|p| p.status == CheckStatus::Fail)
    }

    /// Returns all failing or warning specification checks.
    pub fn actionable_checks(&self) -> Vec<&CheckResult> {
        self.checks
            .iter()
            .filter(|c| matches!(c.status, CheckStatus::Fail | CheckStatus::Warn))
            .collect()
    }

    /// Serializes the full report into pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String, GeoError> {
        Ok(serde_json::to_string_pretty(self)?)
    }
}
