use crate::parser::ParsedDocument;
use crate::rule::{Category, CheckOutcome, Rule, Severity};

/// Meta tag names with established vendor documentation for HTML `<meta>` indexing control.
///
/// Note: `Google-Extended`, `OAI-SearchBot`, `GPTBot`, `ClaudeBot`, `Claude-SearchBot`, and
/// `PerplexityBot` are controlled via `robots.txt` (RFC 9309) rather than custom `<meta>` names;
/// standard `<meta name="robots" content="noindex">` controls page indexing.
const VERIFIED_META_NAMES: &[&str] = &["robots", "googlebot", "googlebot-news", "bingbot"];

const INDEXING_BLOCK_TOKENS: &[&str] = &["noindex", "none"];
const ADVISORY_AI_TOKENS: &[&str] = &["noai", "noimageai"];

/// Inspects HTML `<meta>` indexing directives without triggering false-positive `FAIL`s
/// when no explicit policy contradicts them.
pub struct MetaRobotsAiRule;

impl Rule for MetaRobotsAiRule {
    fn id(&self) -> &'static str {
        "meta-robots-ai"
    }

    fn name(&self) -> &'static str {
        "HTML Meta Robots Directives"
    }

    fn spec_ref(&self) -> &'static str {
        "HTML Meta Robots (Vendor-Verified Scope)"
    }

    fn description(&self) -> &'static str {
        "Observes vendor-documented <meta name=\"robots\"> indexing directives (noindex, none) and records advisory/unverified tokens separately."
    }

    fn category(&self) -> Category {
        Category::Crawlability
    }

    fn severity(&self) -> Severity {
        Severity::Warning
    }

    fn check(&self, doc: &ParsedDocument) -> CheckOutcome {
        let mut indexing_blocks = Vec::new();
        let mut advisory_notes = Vec::new();
        let mut observed_tags = Vec::new();

        for directive in &doc.meta_directives {
            let tokens: Vec<String> = directive
                .content
                .split(',')
                .map(|t| t.trim().to_ascii_lowercase())
                .filter(|t| !t.is_empty())
                .collect();

            if VERIFIED_META_NAMES.contains(&directive.name.as_str()) {
                observed_tags.push(format!(
                    r#"<meta name="{}" content="{}">"#,
                    directive.name, directive.content
                ));

                let matched_block: Vec<&str> = tokens
                    .iter()
                    .map(String::as_str)
                    .filter(|t| INDEXING_BLOCK_TOKENS.contains(t))
                    .collect();
                if !matched_block.is_empty() {
                    indexing_blocks.push(format!(
                        r#"<meta name="{}" content="{}"> sets indexing directive [{}]"#,
                        directive.name,
                        directive.content,
                        matched_block.join(", ")
                    ));
                }

                let matched_advisory: Vec<&str> = tokens
                    .iter()
                    .map(String::as_str)
                    .filter(|t| ADVISORY_AI_TOKENS.contains(t))
                    .collect();
                if !matched_advisory.is_empty() {
                    advisory_notes.push(format!(
                        r#"Advisory token [{}] in <meta name="{}"> is not a standardized cross-vendor directive"#,
                        matched_advisory.join(", "),
                        directive.name
                    ));
                }
            } else if matches!(
                directive.name.as_str(),
                "google-extended"
                    | "gptbot"
                    | "oai-searchbot"
                    | "claudebot"
                    | "claude-searchbot"
                    | "perplexitybot"
                    | "ccbot"
            ) {
                advisory_notes.push(format!(
                    r#"<meta name="{}"> is unverified as an HTML meta directive; configure `{}` in robots.txt instead"#,
                    directive.name, directive.name
                ));
            }
        }

        if !indexing_blocks.is_empty() {
            let mut facts = indexing_blocks;
            facts.extend(advisory_notes);
            // Without an explicit policy, observing `noindex` is a WARN, never an unprompted FAIL.
            return CheckOutcome::warn(
                "Page contains an HTML <meta> indexing exclusion directive (`noindex`/`none`).",
                facts,
                vec![
                    "Verify that `noindex`/`none` is intentional for this page; remove it if the page should be indexed.".to_string(),
                ],
            );
        }

        if !advisory_notes.is_empty() {
            let mut facts = observed_tags;
            facts.extend(advisory_notes);
            return CheckOutcome::warn(
                "Observed non-standard or robots.txt-only AI tokens in HTML <meta> tags.",
                facts,
                vec![
                    "Use robots.txt (RFC 9309) for vendor crawler tokens such as OAI-SearchBot, GPTBot, Claude-SearchBot, and Google-Extended.".to_string(),
                ],
            );
        }

        let facts = if observed_tags.is_empty() {
            vec!["No restrictive <meta name=\"robots\"> indexing directives found.".to_string()]
        } else {
            observed_tags
        };

        CheckOutcome::pass(
            "No blocking HTML <meta name=\"robots\"> indexing directives detected.",
            facts,
        )
    }
}
