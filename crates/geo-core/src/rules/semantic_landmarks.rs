use crate::parser::ParsedDocument;
use crate::rule::{Category, CheckOutcome, Rule, Severity};

/// Checks semantic content landmarks according to the HTML Living Standard.
///
/// Only duplicate non-`hidden` `<main>` elements violate the HTML specification (`FAIL`).
/// Missing `<article>` or `<main>` is reported as `WARN` and does not break builds.
pub struct SemanticLandmarksRule;

impl Rule for SemanticLandmarksRule {
    fn id(&self) -> &'static str {
        "semantic-landmarks"
    }

    fn name(&self) -> &'static str {
        "Semantic HTML Landmarks"
    }

    fn spec_ref(&self) -> &'static str {
        "HTML Living Standard §4.4.14"
    }

    fn description(&self) -> &'static str {
        "Checks for duplicate non-hidden <main> elements per HTML spec; missing <article> does not fail."
    }

    fn category(&self) -> Category {
        Category::DomStructure
    }

    fn severity(&self) -> Severity {
        Severity::Info
    }

    fn check(&self, doc: &ParsedDocument) -> CheckOutcome {
        let facts = vec![
            format!(
                "Visible <main> (without hidden): {} (total <main>: {})",
                doc.visible_main_count, doc.main_count
            ),
            format!("<article>: {}", doc.article_count),
            format!(
                "<header>: {}, <nav>: {}, <footer>: {}, <section>: {}",
                doc.header_count, doc.nav_count, doc.footer_count, doc.section_count
            ),
        ];

        if doc.visible_main_count > 1 {
            return CheckOutcome::fail(
                format!(
                    "Found {} visible <main> elements without `hidden`; HTML spec allows at most one visible <main>.",
                    doc.visible_main_count
                ),
                facts,
                vec![
                    "Keep a single visible <main> landmark (or add the `hidden` attribute to inactive <main> views).".to_string(),
                ],
            );
        }

        if doc.visible_main_count == 0 && doc.article_count == 0 {
            return CheckOutcome::warn(
                "No visible <main> or <article> landmark found.",
                facts,
                vec![
                    "Consider wrapping primary content in a single <main> landmark so HTML extractors isolate core prose cleanly.".to_string(),
                ],
            );
        }

        if doc.visible_main_count == 0 {
            return CheckOutcome::warn(
                "<article> found, but top-level visible <main> landmark is missing.",
                facts,
                vec!["Wrap the primary document region in a single <main> element.".to_string()],
            );
        }

        CheckOutcome::pass(
            "Single visible <main> landmark cleanly identifies the primary content region.",
            facts,
        )
    }
}
