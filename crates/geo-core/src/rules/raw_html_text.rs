use crate::parser::ParsedDocument;
use crate::rule::{Category, CheckOutcome, Rule, Severity};

/// Checks whether visible text exists directly in the raw HTML (without client-side JS execution).
///
/// Pages with server-rendered text inside `#root`/`#app` pass; empty CSR shells emit `WARN`
/// with observed evidence so non-editorial static shells do not cause false-positive build breaks.
pub struct RawHtmlTextRule;

impl Rule for RawHtmlTextRule {
    fn id(&self) -> &'static str {
        "raw-html-text"
    }

    fn name(&self) -> &'static str {
        "Raw HTML Visible Text (No CSR Shell)"
    }

    fn spec_ref(&self) -> &'static str {
        "AI Crawler Behavior (Non-JS Fetch)"
    }

    fn description(&self) -> &'static str {
        "Checks whether visible text is present in raw HTML; passes SSR content inside #root and warns with evidence on empty CSR shells."
    }

    fn category(&self) -> Category {
        Category::Crawlability
    }

    fn severity(&self) -> Severity {
        Severity::Warning
    }

    fn check(&self, doc: &ParsedDocument) -> CheckOutcome {
        let facts = vec![
            format!(
                "Visible chars (excluding script/style): {}",
                doc.visible_char_count
            ),
            format!("Script tags: {}", doc.script_count),
            format!(
                "SPA root container (#root/#app/#__next/#__nuxt): {}",
                doc.has_spa_root
            ),
        ];

        if doc.visible_char_count == 0 {
            return CheckOutcome::warn(
                "Raw HTML contains zero visible text characters (possible empty CSR shell or redirect page).",
                facts,
                vec![
                    "If this page should be indexed by non-JS crawlers, render primary text via SSR or SSG in the initial HTML response.".to_string(),
                ],
            );
        }

        if doc.visible_char_count < 80 && (doc.has_spa_root || doc.script_count > 0) {
            return CheckOutcome::warn(
                "Detected SPA container or scripts with very little static visible text (< 80 chars).",
                facts,
                vec![
                    "Verify that primary document text is pre-rendered inside the HTML rather than hydrated only on the client.".to_string(),
                ],
            );
        }

        if doc.visible_char_count < 80 {
            return CheckOutcome::warn(
                "Raw HTML contains minimal visible text (< 80 non-whitespace chars).",
                facts,
                vec![
                    "Confirm that the complete page content is present in the static HTML.".to_string(),
                ],
            );
        }

        CheckOutcome::pass(
            "Visible text is directly readable in the raw HTML without JavaScript execution.",
            facts,
        )
    }
}
