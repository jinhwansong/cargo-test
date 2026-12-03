use crate::parser::ParsedDocument;
use crate::rule::{Category, CheckOutcome, Rule, Severity};

/// Audits the document heading outline (`<h1>`–`<h6>`) against WAI heading guidelines.
///
/// Multiple `<h1>` elements, skipped heading levels, or missing headings emit `WARN` rather than
/// `FAIL` so valid HTML documents do not break CI builds on editorial conventions alone.
pub struct HeadingOutlineRule;

impl Rule for HeadingOutlineRule {
    fn id(&self) -> &'static str {
        "heading-outline"
    }

    fn name(&self) -> &'static str {
        "Heading Outline Hierarchy"
    }

    fn spec_ref(&self) -> &'static str {
        "WAI Page Structure / Headings"
    }

    fn description(&self) -> &'static str {
        "Reports heading hierarchy issues (missing/multiple <h1>, skipped levels, empty headings) as warnings."
    }

    fn category(&self) -> Category {
        Category::DomStructure
    }

    fn severity(&self) -> Severity {
        Severity::Warning
    }

    fn check(&self, doc: &ParsedDocument) -> CheckOutcome {
        if doc.headings.is_empty() {
            return CheckOutcome::warn(
                "No heading elements (<h1>-<h6>) found in the document.",
                vec!["Total headings: 0".to_string()],
                vec![
                    "Add a descriptive <h1> title and organize sections with sequential <h2>/<h3> headings.".to_string(),
                ],
            );
        }

        let h1_count = doc.headings.iter().filter(|h| h.level == 1).count();
        let empty_count = doc.headings.iter().filter(|h| h.text.is_empty()).count();
        let mut skipped = Vec::new();
        for pair in doc.headings.windows(2) {
            if pair[1].level > pair[0].level + 1 {
                skipped.push(format!("h{} -> h{}", pair[0].level, pair[1].level));
            }
        }

        let facts = vec![
            format!("Total headings: {} (h1: {})", doc.headings.len(), h1_count),
            format!(
                "Skipped level jumps: {}",
                if skipped.is_empty() {
                    "none".to_string()
                } else {
                    skipped.join(", ")
                }
            ),
            format!("Empty heading tags: {empty_count}"),
        ];

        let mut warnings = Vec::new();
        if h1_count == 0 {
            warnings.push("Add a top-level <h1> heading describing the document topic.".to_string());
        } else if h1_count > 1 {
            warnings.push(format!(
                "Found {h1_count} <h1> elements; prefer a single primary <h1> and use <h2> for secondary sections."
            ));
        }
        if !skipped.is_empty() {
            warnings.push(format!(
                "Avoid skipping heading levels ({}) so document outlines stay sequential.",
                skipped.join(", ")
            ));
        }
        if empty_count > 0 {
            warnings.push(format!("Remove or fill {empty_count} empty heading element(s)."));
        }

        if !warnings.is_empty() {
            return CheckOutcome::warn(
                "Heading outline has structural/editorial recommendations.",
                facts,
                warnings,
            );
        }

        CheckOutcome::pass(
            "Heading outline has a single <h1> and clean sequential levels.",
            facts,
        )
    }
}
