use crate::error::GeoError;
use crate::input::DocumentInput;
use crate::parser::ParsedDocument;
use crate::policy::{evaluate_document_policies, PolicyCheckResult, PolicyConfig};
use crate::report::{ChecklistSummary, DocumentFacts, GeoReport};
use crate::rule::{CheckResult, CheckStatus, Rule};
use crate::rules;

/// Specification-based technical GEO linter engine.
///
/// Parses the input bundle once and evaluates each registered [`Rule`] objectively
/// (`Pass`, `Warn`, `Fail`, or `Skip`) without subjective weighted scoring.
pub struct GeoAnalyzer {
    rules: Vec<Box<dyn Rule>>,
}

impl Default for GeoAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl GeoAnalyzer {
    /// Creates an analyzer preloaded with all built-in specification-based GEO rules.
    pub fn new() -> Self {
        Self {
            rules: rules::default_rules(),
        }
    }

    /// Creates an empty analyzer with no rules registered.
    pub fn empty() -> Self {
        Self { rules: Vec::new() }
    }

    /// Registers an additional [`Rule`] (replacing any existing rule with the same `id`).
    pub fn with_rule(mut self, rule: impl Rule + 'static) -> Self {
        let id = rule.id();
        self.rules.retain(|existing| existing.id() != id);
        self.rules.push(Box::new(rule));
        self
    }

    /// Removes a rule by its [`Rule::id`].
    pub fn without_rule(mut self, rule_id: &str) -> Self {
        self.rules.retain(|existing| existing.id() != rule_id);
        self
    }

    /// Returns the currently registered rules.
    pub fn rules(&self) -> &[Box<dyn Rule>] {
        &self.rules
    }

    /// Runs all registered technical checks without project-level crawl policies.
    pub fn analyze(&self, input: &DocumentInput) -> Result<GeoReport, GeoError> {
        self.analyze_internal(input, None, "")
    }

    /// Runs all registered technical checks **and** evaluates project crawl policies in Rust.
    pub fn analyze_with_policy(
        &self,
        input: &DocumentInput,
        policy: &PolicyConfig,
        policy_file: &str,
    ) -> Result<GeoReport, GeoError> {
        self.analyze_internal(input, Some(policy), policy_file)
    }

    fn analyze_internal(
        &self,
        input: &DocumentInput,
        policy: Option<&PolicyConfig>,
        policy_file: &str,
    ) -> Result<GeoReport, GeoError> {
        let doc = ParsedDocument::parse(input)?;

        let policy_checks: Vec<PolicyCheckResult> = match policy {
            Some(cfg) => evaluate_document_policies(&doc, cfg, policy_file)?,
            None => Vec::new(),
        };

        let mut checks = Vec::with_capacity(self.rules.len());
        let mut passed = 0usize;
        let mut warnings = 0usize;
        let mut failed = 0usize;
        let mut skipped = 0usize;

        for rule in &self.rules {
            let outcome = rule.check(&doc);
            match outcome.status {
                CheckStatus::Pass => passed += 1,
                CheckStatus::Warn => warnings += 1,
                CheckStatus::Fail => failed += 1,
                CheckStatus::Skip => skipped += 1,
            }

            checks.push(CheckResult {
                rule_id: rule.id().to_string(),
                name: rule.name().to_string(),
                spec_ref: rule.spec_ref().to_string(),
                description: rule.description().to_string(),
                category: rule.category(),
                severity: rule.severity(),
                status: outcome.status,
                summary: outcome.summary,
                facts: outcome.facts,
                fixes: outcome.fixes,
            });
        }

        let applicable = passed + warnings + failed;
        let pass_rate_percent = (passed * 100 + applicable / 2)
            .checked_div(applicable)
            .unwrap_or(0)
            .min(100) as u8;

        let ai_bots = doc
            .robots_txt
            .as_deref()
            .map(|txt| rules::simulate_ai_bots(txt, &doc.path))
            .unwrap_or_default();

        let json_ld_types = rules::extract_json_ld_types(&doc.json_ld_blocks);

        let facts = DocumentFacts {
            url: doc.url.clone(),
            checked_path: doc.path.clone(),
            title: doc.title.clone(),
            lang: doc.lang.clone(),
            visible_char_count: doc.visible_char_count,
            visible_word_count: doc.visible_word_count,
            heading_count: doc.headings.len(),
            json_ld_types,
            has_robots_txt: doc.robots_txt.is_some(),
            has_llms_txt: doc.llms_txt.is_some(),
        };

        Ok(GeoReport {
            summary: ChecklistSummary {
                passed,
                warnings,
                failed,
                skipped,
                applicable,
                pass_rate_percent,
            },
            facts,
            ai_bots,
            checks,
            policy_checks,
        })
    }
}
