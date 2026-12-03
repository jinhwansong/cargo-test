use crate::parser::ParsedDocument;
use crate::rule::{Category, CheckOutcome, Rule, Severity};

/// Validates an `llms.txt` file against the `llmstxt.org` Markdown specification.
///
/// Per the proposal (`llmstxt.org`):
/// - Absence of `llms.txt` is `SKIP` (optional file).
/// - The only strictly required element is an H1 title (`# Title`) on the first non-empty line.
/// - Relative and absolute Markdown links are both valid.
pub struct LlmsTxtSpecRule;

impl Rule for LlmsTxtSpecRule {
    fn id(&self) -> &'static str {
        "llms-txt-spec"
    }

    fn name(&self) -> &'static str {
        "llms.txt Format Specification"
    }

    fn spec_ref(&self) -> &'static str {
        "llmstxt.org Specification"
    }

    fn description(&self) -> &'static str {
        "Validates optional llms.txt files against llmstxt.org: requires an H1 title and accepts minimal H1-only files as well as relative Markdown links."
    }

    fn category(&self) -> Category {
        Category::AiDiscovery
    }

    fn severity(&self) -> Severity {
        Severity::Info
    }

    fn check(&self, doc: &ParsedDocument) -> CheckOutcome {
        let Some(content) = doc.llms_txt.as_deref() else {
            return CheckOutcome::skip(
                "No llms.txt provided; optional file check skipped.",
            );
        };

        let non_empty_lines: Vec<&str> = content
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();

        let starts_with_h1 = non_empty_lines
            .first()
            .map(|line| line.starts_with("# ") && line.len() > 2)
            .unwrap_or(false);

        let has_summary_quote = non_empty_lines
            .iter()
            .any(|line| line.starts_with("> ") && line.len() > 2);

        let h2_count = non_empty_lines
            .iter()
            .filter(|line| line.starts_with("## ") && line.len() > 3)
            .count();

        let markdown_link_count = non_empty_lines
            .iter()
            .filter(|line| is_markdown_list_link(line))
            .count();

        let facts = vec![
            format!("Starts with `# Title` (H1): {starts_with_h1}"),
            format!("Summary blockquote (`> ...`): {has_summary_quote}"),
            format!("H2 sections (`## ...`): {h2_count}"),
            format!("Markdown list links (relative or absolute): {markdown_link_count}"),
        ];

        if !starts_with_h1 {
            return CheckOutcome::fail(
                "llms.txt must start with an H1 title (`# Site Name`) on its first non-empty line.",
                facts,
                vec![
                    "Add an H1 heading (`# Project Name`) as the first non-empty line of llms.txt.".to_string(),
                ],
            );
        }

        CheckOutcome::pass(
            "llms.txt satisfies the llmstxt.org required H1 structure.",
            facts,
        )
    }
}

fn is_markdown_list_link(line: &str) -> bool {
    let rest = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .unwrap_or("");
    if !rest.starts_with('[') {
        return false;
    }
    let Some(close_bracket) = rest.find("](") else {
        return false;
    };
    let after_open_paren = &rest[close_bracket + 2..];
    let Some(close_paren) = after_open_paren.find(')') else {
        return false;
    };
    let target = after_open_paren[..close_paren].trim();
    !target.is_empty()
}
