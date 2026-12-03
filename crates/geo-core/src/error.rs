use thiserror::Error;

/// Errors produced by the GEO analysis and policy validation pipeline.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum GeoError {
    /// The supplied HTML document is empty or contains only whitespace.
    #[error("input HTML document is empty")]
    EmptyInput,

    /// Policy configuration references an unknown crawler name.
    #[error("unknown bot name in policy: `{0}`")]
    UnknownBot(String),

    /// Policy path pattern is not valid for v0.1 (must start with `/` and use at most trailing `/**`).
    #[error("invalid policy path pattern `{0}`: must start with `/` and only trailing `/**` wildcards are supported")]
    InvalidPolicyPath(String),

    /// Policy configuration JSON could not be parsed or has invalid fields.
    #[error("invalid policy configuration: {0}")]
    InvalidPolicyConfig(String),

    /// Explicit crawl policies were configured, but no `robots.txt` file was supplied.
    #[error("explicit crawl policies require a robots.txt input to evaluate against")]
    MissingRobotsTxtForPolicy,

    /// Failed to serialize a report to JSON.
    #[error("failed to serialize GEO report: {0}")]
    Serialization(#[from] serde_json::Error),
}
