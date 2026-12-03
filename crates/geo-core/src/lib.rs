//! # `geo-core`
//!
//! A Sans-I/O, **specification-based Technical GEO (Generative Engine Optimization) Linter** in Rust.
//!
//! `geo-core` owns all HTML parsing, RFC 9309 `robots.txt` evaluation, and project policy comparison
//! without performing any filesystem or network I/O.

pub mod analyzer;
pub mod error;
pub mod input;
pub mod parser;
pub mod policy;
pub mod report;
pub mod rule;
pub mod rules;

pub use analyzer::GeoAnalyzer;
pub use error::GeoError;
pub use input::DocumentInput;
pub use parser::{Heading, MetaDirective, ParsedDocument};
pub use policy::{
    policy_path_matches, validate_policy_path, BotExpectation, PolicyCheckResult, PolicyConfig,
    PolicyOrigin, PolicyRule, PolicySource,
};
pub use report::{AiBotStatus, ChecklistSummary, DocumentFacts, GeoReport};
pub use rule::{Category, CheckOutcome, CheckResult, CheckStatus, Rule, Severity};
