use crate::parser::ParsedDocument;
use crate::report::AiBotStatus;
use crate::rule::{Category, CheckOutcome, Rule, Severity};

#[derive(Debug, Clone, Copy)]
pub struct KnownAiBot {
    pub name: &'static str,
    pub provider: &'static str,
    pub role: &'static str,
}

/// Official vendor-documented AI crawlers and robots.txt control tokens.
///
/// - OpenAI: `OAI-SearchBot` (search indexing), `GPTBot` (training)
/// - Anthropic: `Claude-SearchBot` (search), `ClaudeBot` (training)
/// - Perplexity: `PerplexityBot` (search)
/// - Google: `Google-Extended` (robots.txt AI control token)
/// - Common Crawl: `CCBot` (open web corpus)
pub const KNOWN_AI_BOTS: &[KnownAiBot] = &[
    KnownAiBot {
        name: "OAI-SearchBot",
        provider: "OpenAI",
        role: "Search",
    },
    KnownAiBot {
        name: "GPTBot",
        provider: "OpenAI",
        role: "Training",
    },
    KnownAiBot {
        name: "Claude-SearchBot",
        provider: "Anthropic",
        role: "Search",
    },
    KnownAiBot {
        name: "ClaudeBot",
        provider: "Anthropic",
        role: "Training",
    },
    KnownAiBot {
        name: "PerplexityBot",
        provider: "Perplexity",
        role: "Search",
    },
    KnownAiBot {
        name: "Google-Extended",
        provider: "Google",
        role: "robots.txt AI Control Token",
    },
    KnownAiBot {
        name: "CCBot",
        provider: "Common Crawl",
        role: "Web Corpus",
    },
];

/// Resolves a case-insensitive bot name to its canonical vendor spelling, if known.
pub fn canonical_bot_name(name: &str) -> Option<&'static str> {
    let trimmed = name.trim();
    KNOWN_AI_BOTS
        .iter()
        .find(|b| b.name.eq_ignore_ascii_case(trimmed))
        .map(|b| b.name)
}

/// Simulates RFC 9309 `robots.txt` access decisions for tracked AI crawlers.
///
/// Without an explicit project policy, blocking a crawler is an **observation**, never a `FAIL`.
pub struct RobotsTxtAiBotsRule;

impl Rule for RobotsTxtAiBotsRule {
    fn id(&self) -> &'static str {
        "robots-txt-ai-bots"
    }

    fn name(&self) -> &'static str {
        "robots.txt AI Crawler Access (RFC 9309)"
    }

    fn spec_ref(&self) -> &'static str {
        "RFC 9309 (Robots Exclusion Protocol)"
    }

    fn description(&self) -> &'static str {
        "Observes RFC 9309 Allow/Disallow matching for vendor-documented AI crawlers on the target path. Policy enforcement is handled separately."
    }

    fn category(&self) -> Category {
        Category::Crawlability
    }

    fn severity(&self) -> Severity {
        Severity::Info
    }

    fn check(&self, doc: &ParsedDocument) -> CheckOutcome {
        let Some(robots_txt) = doc.robots_txt.as_deref() else {
            return CheckOutcome::skip(
                "No robots.txt provided; supply robots.txt to evaluate RFC 9309 crawler access.",
            );
        };

        let statuses = simulate_ai_bots(robots_txt, &doc.path);
        let allowed_count = statuses.iter().filter(|s| s.allowed).count();
        let blocked_count = statuses.len() - allowed_count;

        let facts: Vec<String> = statuses
            .iter()
            .map(|s| {
                let verdict = if s.allowed { "allow" } else { "disallow" };
                match s.matched_line {
                    Some(line) => format!(
                        "{} ({}): {} via group `{}` at robots.txt:{} (`{}`)",
                        s.bot, s.purpose, verdict, s.matched_group, line, s.matched_rule
                    ),
                    None => format!(
                        "{} ({}): {} via group `{}` ({})",
                        s.bot, s.purpose, verdict, s.matched_group, s.matched_rule
                    ),
                }
            })
            .collect();

        // Observing a disallow without an explicit user policy must never produce FAIL.
        CheckOutcome::pass(
            format!(
                "Observed RFC 9309 access for `{}`: {allowed_count} allowed, {blocked_count} disallowed (configure a policy to enforce expectations).",
                doc.path
            ),
            facts,
        )
    }
}

#[derive(Debug)]
struct RobotsGroup {
    user_agents: Vec<String>,
    rules: Vec<PathRule>,
}

#[derive(Debug)]
struct PathRule {
    allow: bool,
    normalized_pattern: String,
    line: usize,
    raw_directive: String,
}

/// Evaluates all tracked AI crawlers against a `robots.txt` file for the specified `path`.
pub fn simulate_ai_bots(robots_txt: &str, path: &str) -> Vec<AiBotStatus> {
    let groups = parse_robots_txt(robots_txt);
    let normalized_path = normalize_robots_path(path);

    KNOWN_AI_BOTS
        .iter()
        .map(|bot| evaluate_bot_from_groups(&groups, bot, &normalized_path))
        .collect()
}

/// Evaluates a single known bot against `robots.txt` for `path`.
pub fn evaluate_bot_access(robots_txt: &str, bot_name: &str, path: &str) -> Option<AiBotStatus> {
    let bot = KNOWN_AI_BOTS
        .iter()
        .find(|b| b.name.eq_ignore_ascii_case(bot_name.trim()))?;
    let groups = parse_robots_txt(robots_txt);
    let normalized_path = normalize_robots_path(path);
    Some(evaluate_bot_from_groups(&groups, bot, &normalized_path))
}

/// Splits `robots.txt` into lines honoring all RFC 9309 §2.2 EOL forms: CRLF (`\r\n`), LF (`\n`), and CR (`\r`).
fn split_rfc9309_lines(content: &str) -> Vec<&str> {
    let bytes = content.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        match bytes[i] {
            b'\r' => {
                lines.push(&content[start..i]);
                if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    i += 2;
                } else {
                    i += 1;
                }
                start = i;
            }
            b'\n' => {
                lines.push(&content[start..i]);
                i += 1;
                start = i;
            }
            _ => {
                i += 1;
            }
        }
    }

    if start < bytes.len() {
        lines.push(&content[start..]);
    }

    lines
}

fn parse_robots_txt(content: &str) -> Vec<RobotsGroup> {
    let mut groups: Vec<RobotsGroup> = Vec::new();
    let mut current_agents: Vec<String> = Vec::new();
    let mut current_rules: Vec<PathRule> = Vec::new();
    let mut seen_rule_in_group = false;

    for (zero_idx, raw_line) in split_rfc9309_lines(content).into_iter().enumerate() {
        let line_no = zero_idx + 1;
        // Strip optional UTF-8 BOM on line 1
        let without_bom = if zero_idx == 0 {
            raw_line.strip_prefix('\u{feff}').unwrap_or(raw_line)
        } else {
            raw_line
        };
        let line = without_bom.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some((field, value)) = line.split_once(':') else {
            continue;
        };
        let field_lower = field.trim().to_ascii_lowercase();
        let val = value.trim();

        match field_lower.as_str() {
            "user-agent" => {
                if seen_rule_in_group {
                    groups.push(RobotsGroup {
                        user_agents: std::mem::take(&mut current_agents),
                        rules: std::mem::take(&mut current_rules),
                    });
                    seen_rule_in_group = false;
                }
                if !val.is_empty() {
                    current_agents.push(val.to_ascii_lowercase());
                }
            }
            "allow" if !current_agents.is_empty() => {
                seen_rule_in_group = true;
                if !val.is_empty() {
                    current_rules.push(PathRule {
                        allow: true,
                        normalized_pattern: normalize_robots_pattern(val),
                        line: line_no,
                        raw_directive: format!("Allow: {val}"),
                    });
                }
            }
            "disallow" if !current_agents.is_empty() => {
                seen_rule_in_group = true;
                // RFC 9309 §2.2.2: Empty `Disallow:` means allow all (no disallow rule added).
                if !val.is_empty() {
                    current_rules.push(PathRule {
                        allow: false,
                        normalized_pattern: normalize_robots_pattern(val),
                        line: line_no,
                        raw_directive: format!("Disallow: {val}"),
                    });
                }
            }
            _ => {}
        }
    }

    if !current_agents.is_empty() {
        groups.push(RobotsGroup {
            user_agents: current_agents,
            rules: current_rules,
        });
    }

    groups
}

fn evaluate_bot_from_groups(
    groups: &[RobotsGroup],
    bot: &KnownAiBot,
    normalized_path: &str,
) -> AiBotStatus {
    let bot_lower = bot.name.to_ascii_lowercase();

    // RFC 9309 §2.2.1: Combine all groups matching the specific product token;
    // do NOT merge with `*`. Fall back to `*` only if no specific group matches.
    let specific_groups: Vec<&RobotsGroup> = groups
        .iter()
        .filter(|g| g.user_agents.iter().any(|ua| ua == &bot_lower))
        .collect();

    let (active_groups, group_label) = if !specific_groups.is_empty() {
        (specific_groups, bot.name.to_string())
    } else {
        let wildcard_groups: Vec<&RobotsGroup> = groups
            .iter()
            .filter(|g| g.user_agents.iter().any(|ua| ua == "*"))
            .collect();
        if wildcard_groups.is_empty() {
            return AiBotStatus {
                bot: bot.name.to_string(),
                provider: bot.provider.to_string(),
                purpose: bot.role.to_string(),
                allowed: true,
                matched_group: "(none)".to_string(),
                matched_rule: "default allow".to_string(),
                matched_line: None,
                matched_directive: None,
            };
        }
        (wildcard_groups, "*".to_string())
    };

    // RFC 9309 §2.2.2: Longest matching path wins.
    // RFC 9309 recommends (SHOULD) Allow on equivalent rules; as an explicit implementation
    // tie-breaker, Allow also wins when two distinct matching patterns share the same normalized length.
    let mut best: Option<(usize, &PathRule)> = None;
    for group in active_groups {
        for rule in &group.rules {
            if matches_robots_pattern(&rule.normalized_pattern, normalized_path) {
                let match_len = rule.normalized_pattern.len();
                let replace = match best {
                    None => true,
                    Some((best_len, best_rule)) => {
                        match_len > best_len
                            || (match_len == best_len && rule.allow && !best_rule.allow)
                    }
                };
                if replace {
                    best = Some((match_len, rule));
                }
            }
        }
    }

    match best {
        Some((_, rule)) => AiBotStatus {
            bot: bot.name.to_string(),
            provider: bot.provider.to_string(),
            purpose: bot.role.to_string(),
            allowed: rule.allow,
            matched_group: group_label,
            matched_rule: rule.raw_directive.clone(),
            matched_line: Some(rule.line),
            matched_directive: Some(rule.raw_directive.clone()),
        },
        None => AiBotStatus {
            bot: bot.name.to_string(),
            provider: bot.provider.to_string(),
            purpose: bot.role.to_string(),
            allowed: true,
            matched_group: group_label,
            matched_rule: "no matching disallow (allowed)".to_string(),
            matched_line: None,
            matched_directive: None,
        },
    }
}

/// Exposes RFC 9309 percent-encoding normalization for shared use across `robots.txt` and policies.
pub(crate) fn normalize_robots_path(path: &str) -> String {
    let with_slash = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    normalize_percent_encoding(&with_slash)
}

fn normalize_robots_pattern(pattern: &str) -> String {
    normalize_percent_encoding(pattern)
}

/// RFC 9309 §2.2.2 percent-encoding normalization:
/// - Percent-encoded unreserved ASCII bytes (`A-Z`, `a-z`, `0-9`, `-`, `.`, `_`, `~`) are decoded.
/// - Other percent-encoded octets (such as `%2f` or UTF-8 bytes) keep `%XX` with uppercase hex.
/// - Raw non-ASCII UTF-8 bytes are percent-encoded with uppercase hex so patterns and URLs align.
fn normalize_percent_encoding(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                let decoded = (hi << 4) | lo;
                if is_unreserved_ascii(decoded) {
                    out.push(decoded as char);
                } else {
                    out.push('%');
                    out.push(hex_upper(hi));
                    out.push(hex_upper(lo));
                }
                i += 3;
                continue;
            }
        }

        if b.is_ascii() {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_upper(b >> 4));
            out.push(hex_upper(b & 0x0F));
        }
        i += 1;
    }

    out
}

fn is_unreserved_ascii(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn hex_upper(nibble: u8) -> char {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    DIGITS[(nibble & 0x0F) as usize] as char
}

/// Wildcard (`*`) and end-anchor (`$`) matcher per RFC 9309 §2.2.2.
fn matches_robots_pattern(pattern: &str, path: &str) -> bool {
    let (core_pattern, anchor_end) = match pattern.strip_suffix('$') {
        Some(stripped) => (stripped, true),
        None => (pattern, false),
    };

    let p = core_pattern.as_bytes();
    let s = path.as_bytes();

    // DP / two-pointer wildcard matcher anchored at start of `path`,
    // and anchored at end of `path` only when `anchor_end` is true.
    let (mut pi, mut si) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_si: usize = 0;

    while si < s.len() {
        if pi < p.len() && p[pi] == b'*' {
            star_pi = Some(pi);
            pi += 1;
            star_si = si;
        } else if pi < p.len() && p[pi] == s[si] {
            pi += 1;
            si += 1;
        } else if !anchor_end && pi == p.len() {
            return true;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_si += 1;
            si = star_si;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }

    pi == p.len()
}
