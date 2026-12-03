use serde::Serialize;

use crate::parser::ParsedDocument;

/// Technical category of a specification-based GEO check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// Raw HTML availability and crawler access directives (RFC 9309, meta robots).
    Crawlability,
    /// Machine-readable structured data (JSON-LD 1.1 / Schema.org).
    StructuredData,
    /// AI discovery manifests (`llmstxt.org`).
    AiDiscovery,
    /// Standard HTML metadata and canonical links (RFC 6596).
    Metadata,
    /// Semantic DOM landmarks and W3C heading outlines (HTML Living Standard, WCAG).
    DomStructure,
}

/// Severity when a technical check fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

/// Objective Pass / Warn / Fail / Skip outcome (no arbitrary numeric scores).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    /// Meets the technical specification or requirement.
    Pass,
    /// No hard spec violation, but missing a recommended technical signal.
    Warn,
    /// Explicit technical blocker or specification violation detected.
    Fail,
    /// Optional input (such as `robots.txt` or `llms.txt`) was not supplied.
    Skip,
}

/// Output returned by an individual [`Rule::check`] implementation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckOutcome {
    pub status: CheckStatus,
    pub summary: String,
    pub facts: Vec<String>,
    pub fixes: Vec<String>,
}

impl CheckOutcome {
    pub fn pass(summary: impl Into<String>, facts: Vec<String>) -> Self {
        Self {
            status: CheckStatus::Pass,
            summary: summary.into(),
            facts,
            fixes: Vec::new(),
        }
    }

    pub fn warn(summary: impl Into<String>, facts: Vec<String>, fixes: Vec<String>) -> Self {
        Self {
            status: CheckStatus::Warn,
            summary: summary.into(),
            facts,
            fixes,
        }
    }

    pub fn fail(summary: impl Into<String>, facts: Vec<String>, fixes: Vec<String>) -> Self {
        Self {
            status: CheckStatus::Fail,
            summary: summary.into(),
            facts,
            fixes,
        }
    }

    pub fn skip(summary: impl Into<String>) -> Self {
        Self {
            status: CheckStatus::Skip,
            summary: summary.into(),
            facts: Vec::new(),
            fixes: Vec::new(),
        }
    }
}

/// Full serialized entry for a single technical check inside [`crate::GeoReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckResult {
    pub rule_id: String,
    pub name: String,
    pub spec_ref: String,
    pub description: String,
    pub category: Category,
    pub severity: Severity,
    pub status: CheckStatus,
    pub summary: String,
    pub facts: Vec<String>,
    pub fixes: Vec<String>,
}

/// Extensible specification-based rule interface for technical GEO linting.
pub trait Rule: Send + Sync {
    /// Unique stable identifier (kebab-case, e.g. `"json-ld-spec"`).
    fn id(&self) -> &'static str;

    /// Human-readable check name.
    fn name(&self) -> &'static str;

    /// Objective standard or specification this rule checks against (e.g. `"RFC 9309"`).
    fn spec_ref(&self) -> &'static str;

    /// Concise description of the technical check.
    fn description(&self) -> &'static str;

    /// Technical category this rule belongs to.
    fn category(&self) -> Category;

    /// Severity of failures for this rule.
    fn severity(&self) -> Severity;

    /// Evaluates the parsed document bundle and returns an objective [`CheckOutcome`].
    fn check(&self, doc: &ParsedDocument) -> CheckOutcome;
}
