use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::GeoError;
use crate::parser::ParsedDocument;
use crate::rule::CheckStatus;
use crate::rules::{canonical_bot_name, evaluate_bot_access, normalize_robots_path};

/// Expected crawler access outcome declared by a project policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BotExpectation {
    Allow,
    Disallow,
}

/// A single path-scoped bot policy entry in `geo.config.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyRule {
    /// Exact pathname (e.g. `/docs/install/`) or trailing glob (`/**`, `/docs/**`).
    pub path: String,
    /// Map of crawler name -> expected access (`allow` or `disallow`).
    pub bots: BTreeMap<String, BotExpectation>,
}

/// Project-level crawl policy configuration evaluated by `geo-core`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PolicyConfig {
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub policies: Vec<PolicyRule>,
}

/// Source location inside `robots.txt` responsible for the actual decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PolicySource {
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub directive: String,
}

/// Policy entry reference inside the user's configuration file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PolicyOrigin {
    pub file: String,
    pub index: usize,
}

/// Result of comparing one effective `(path, bot)` policy expectation against `robots.txt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyCheckResult {
    pub rule_id: String,
    pub status: CheckStatus,
    pub url: String,
    pub path: String,
    pub bot: String,
    pub expected: BotExpectation,
    pub actual: BotExpectation,
    pub source: PolicySource,
    pub policy: PolicyOrigin,
}

impl PolicyConfig {
    /// Parses a JSON policy configuration string and validates all paths and bot names.
    pub fn from_json_str(raw: &str) -> Result<Self, GeoError> {
        let cfg: Self = serde_json::from_str(raw)
            .map_err(|err| GeoError::InvalidPolicyConfig(err.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Validates `baseUrl`, path pattern syntax, and known crawler names.
    pub fn validate(&self) -> Result<(), GeoError> {
        if let Some(base) = self.base_url.as_deref() {
            let trimmed = base.trim();
            if !trimmed.is_empty() && !is_valid_http_base_url(trimmed) {
                return Err(GeoError::InvalidPolicyConfig(format!(
                    "baseUrl `{trimmed}` must be a valid http:// or https:// URL with a non-empty host"
                )));
            }
        }

        for rule in &self.policies {
            validate_policy_path(&rule.path)?;
            for bot in rule.bots.keys() {
                if canonical_bot_name(bot).is_none() {
                    return Err(GeoError::UnknownBot(bot.clone()));
                }
            }
        }

        Ok(())
    }

    /// Returns whether at least one explicit bot expectation exists across all policy entries.
    pub fn has_bot_expectations(&self) -> bool {
        self.policies.iter().any(|r| !r.bots.is_empty())
    }
}

/// Validates v0.1 policy path syntax: starts with `/` and allows at most a single trailing `/**`.
pub fn validate_policy_path(pattern: &str) -> Result<(), GeoError> {
    if !pattern.starts_with('/') {
        return Err(GeoError::InvalidPolicyPath(pattern.to_string()));
    }
    if let Some(prefix) = pattern.strip_suffix("/**") {
        if prefix.contains('*') {
            return Err(GeoError::InvalidPolicyPath(pattern.to_string()));
        }
        return Ok(());
    }
    if pattern.contains('*') {
        return Err(GeoError::InvalidPolicyPath(pattern.to_string()));
    }
    Ok(())
}

/// Matches a v0.1 policy pattern (exact pathname or trailing `/**`) against a URL pathname.
///
/// Both `pattern` and `path_with_query` undergo percent-encoding normalization so raw UTF-8
/// patterns (e.g. `/문서/**`) match percent-encoded public URLs (`/%EB%AC%B8%EC%84%9C/`).
/// `/docs/**` matches `/docs`, `/docs/`, and `/docs/install/`, but NOT `/docs-old/`.
pub fn policy_path_matches(pattern: &str, path_with_query: &str) -> bool {
    let raw_pathname = path_with_query.split('?').next().unwrap_or(path_with_query);
    let pathname = normalize_robots_path(raw_pathname);

    if let Some(prefix) = pattern.strip_suffix("/**") {
        if prefix.is_empty() {
            return pathname.starts_with('/');
        }
        let clean_prefix = normalize_robots_path(prefix.trim_end_matches('/'));
        if pathname == clean_prefix {
            return true;
        }
        return pathname
            .strip_prefix(&clean_prefix)
            .map(|rest| rest.starts_with('/'))
            .unwrap_or(false);
    }

    pathname == normalize_robots_path(pattern)
}

/// Evaluates all applicable `(path, bot)` expectations from `policy` against `doc`.
///
/// Precedence: when multiple policy entries match `doc.path`, the **last** entry declaring a
/// specific bot wins for that bot, while other bots inherit earlier matching entries.
pub fn evaluate_document_policies(
    doc: &ParsedDocument,
    policy: &PolicyConfig,
    policy_file: &str,
) -> Result<Vec<PolicyCheckResult>, GeoError> {
    policy.validate()?;

    if !policy.has_bot_expectations() {
        return Ok(Vec::new());
    }

    // Compute effective expectation per bot for this document's path.
    let mut effective: BTreeMap<&'static str, (BotExpectation, usize)> = BTreeMap::new();
    for (idx, rule) in policy.policies.iter().enumerate() {
        if policy_path_matches(&rule.path, &doc.path) {
            for (raw_bot, expected) in &rule.bots {
                let canonical = canonical_bot_name(raw_bot)
                    .ok_or_else(|| GeoError::UnknownBot(raw_bot.clone()))?;
                effective.insert(canonical, (*expected, idx));
            }
        }
    }

    if effective.is_empty() {
        return Ok(Vec::new());
    }

    let Some(robots_txt) = doc.robots_txt.as_deref() else {
        return Err(GeoError::MissingRobotsTxtForPolicy);
    };

    let resolved_url = doc
        .url
        .clone()
        .unwrap_or_else(|| join_base_url(policy.base_url.as_deref(), &doc.path));

    let mut results = Vec::with_capacity(effective.len());
    for (bot, (expected, policy_index)) in effective {
        let observed = evaluate_bot_access(robots_txt, bot, &doc.path)
            .ok_or_else(|| GeoError::UnknownBot(bot.to_string()))?;

        let actual = if observed.allowed {
            BotExpectation::Allow
        } else {
            BotExpectation::Disallow
        };

        let status = if actual == expected {
            CheckStatus::Pass
        } else {
            CheckStatus::Fail
        };

        results.push(PolicyCheckResult {
            rule_id: "robots.policy-mismatch".to_string(),
            status,
            url: resolved_url.clone(),
            path: doc.path.clone(),
            bot: bot.to_string(),
            expected,
            actual,
            source: PolicySource {
                file: "robots.txt".to_string(),
                line: observed.matched_line,
                directive: observed
                    .matched_directive
                    .unwrap_or(observed.matched_rule),
            },
            policy: PolicyOrigin {
                file: policy_file.to_string(),
                index: policy_index,
            },
        });
    }

    Ok(results)
}

fn is_valid_http_base_url(raw: &str) -> bool {
    if raw.chars().any(char::is_whitespace) {
        return false;
    }
    let Some(after_scheme) = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))
    else {
        return false;
    };
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return false;
    }

    // Handle bracketed IPv6 host `[::1]:8080` or regular hostname/IPv4 `example.test:8080`
    let (host, port_opt) = if let Some(rest) = authority.strip_prefix('[') {
        let Some((ipv6, after_bracket)) = rest.split_once(']') else {
            return false;
        };
        if ipv6.is_empty() {
            return false;
        }
        let port = match after_bracket {
            "" => None,
            s if s.starts_with(':') => Some(&s[1..]),
            _ => return false,
        };
        (ipv6, port)
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        (h, Some(p))
    } else {
        (authority, None)
    };

    if host.is_empty()
        || host.starts_with('.')
        || host.ends_with('.')
        || host.contains("..")
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
    {
        return false;
    }

    if let Some(port) = port_opt {
        if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        if port.parse::<u16>().is_err() {
            return false;
        }
    }

    true
}

fn join_base_url(base_url: Option<&str>, path: &str) -> String {
    match base_url {
        Some(base) if !base.trim().is_empty() => {
            let trimmed_base = base.trim().trim_end_matches('/');
            let clean_path = if path.starts_with('/') {
                path.to_string()
            } else {
                format!("/{path}")
            };
            format!("{trimmed_base}{clean_path}")
        }
        _ => path.to_string(),
    }
}
