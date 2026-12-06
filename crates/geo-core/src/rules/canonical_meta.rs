use std::collections::BTreeSet;

use url::Url;

use crate::parser::ParsedDocument;
use crate::rule::{Category, CheckOutcome, Rule, Severity};

/// Verifies HTML metadata (`<title>`, `<html lang>`, `<meta name="description">`) and RFC 6596 canonical links.
///
/// - Uses standard WHATWG URL parsing & resolution (`url::Url`), preserving empty path segments
///   (`/a//b` != `/a/b`), normalizing default ports (`:443` for `https`, `:80` for `http`) and host case,
///   and preserving filenames on query-only references (`?lang=ko`).
/// - Duplicate canonical links resolving to the **same** normalized URL emit `WARN` (RFC 6596 §3).
/// - Duplicate canonical links resolving to **different** normalized URLs emit `FAIL`.
/// - Relative canonical URLs without a document URL or absolute `<base href>` emit `SKIP`
///   without falsely asserting a conflict.
pub struct CanonicalAndMetaRule;

impl Rule for CanonicalAndMetaRule {
    fn id(&self) -> &'static str {
        "canonical-and-meta"
    }

    fn name(&self) -> &'static str {
        "HTML Metadata & Canonical URL"
    }

    fn spec_ref(&self) -> &'static str {
        "HTML Living Standard / RFC 6596 §3"
    }

    fn description(&self) -> &'static str {
        "Checks <title>, <html lang>, <meta description>, and resolves canonical links via WHATWG URL / RFC 6596."
    }

    fn category(&self) -> Category {
        Category::Metadata
    }

    fn severity(&self) -> Severity {
        Severity::Warning
    }

    fn check(&self, doc: &ParsedDocument) -> CheckOutcome {
        let has_title = doc.title.is_some();
        let has_lang = doc.lang.is_some();
        let has_desc = doc.meta_description.is_some();
        let canonical_count = doc.canonical_urls.len();

        let mut facts = vec![
            format!("<title>: {}", doc.title.as_deref().unwrap_or("(missing)")),
            format!(
                "<html lang>: {}",
                doc.lang.as_deref().unwrap_or("(missing)")
            ),
            format!("<meta name=\"description\"> present: {has_desc}"),
            format!(
                "<link rel=\"canonical\"> ({canonical_count}): {}",
                if doc.canonical_urls.is_empty() {
                    "(missing)".to_string()
                } else {
                    doc.canonical_urls.join(", ")
                }
            ),
        ];

        if let Some(base) = doc.base_href.as_deref() {
            facts.push(format!("<base href>: {base}"));
        }

        let mut warnings = Vec::new();
        if !has_title {
            warnings.push("Add a descriptive <title> element inside <head>.".to_string());
        }
        if !has_lang {
            warnings.push(
                "Declare the document language on <html> (e.g. `<html lang=\"en\">` or `<html lang=\"ko\">`).".to_string(),
            );
        }
        if !has_desc {
            warnings.push(
                "Add `<meta name=\"description\" content=\"...\">` for clean summarization."
                    .to_string(),
            );
        }

        if canonical_count == 0 {
            warnings.push(
                "Add `<link rel=\"canonical\" href=\"https://...\">` so crawlers deduplicate URL variants cleanly.".to_string(),
            );
        } else {
            let effective_base = compute_effective_base(doc.base_href.as_deref(), doc.url.as_deref());
            let mut resolved_targets = Vec::with_capacity(canonical_count);
            let mut has_relative = false;
            let mut unresolved_relative = false;

            for raw_canonical in &doc.canonical_urls {
                if let Ok(abs) = Url::parse(raw_canonical) {
                    if matches!(abs.scheme(), "http" | "https") {
                        resolved_targets.push(abs.to_string());
                    } else {
                        resolved_targets.push(raw_canonical.clone());
                    }
                } else {
                    has_relative = true;
                    match effective_base
                        .as_ref()
                        .and_then(|base| base.join(raw_canonical).ok())
                    {
                        Some(resolved) => {
                            let serialized = resolved.to_string();
                            facts.push(format!("Resolved relative canonical: {serialized}"));
                            resolved_targets.push(serialized);
                        }
                        None => {
                            unresolved_relative = true;
                        }
                    }
                }
            }

            if unresolved_relative {
                // Without a real base URL, we cannot determine whether relative canonicals (e.g. `./guide` vs `guide`)
                // resolve to the same or different URLs; skip instead of asserting a false conflict.
                return CheckOutcome::skip(
                    "Relative canonical URL(s) cannot be resolved without a document URL or absolute <base href>.",
                );
            }

            if canonical_count > 1 {
                let unique_resolved: BTreeSet<&str> =
                    resolved_targets.iter().map(String::as_str).collect();
                if unique_resolved.len() > 1 {
                    let targets: Vec<&str> = unique_resolved.into_iter().collect();
                    facts.push(format!("Conflicting canonical targets: {}", targets.join(" vs ")));
                    return CheckOutcome::fail(
                        format!(
                            "Found {canonical_count} conflicting <link rel=\"canonical\"> elements resolving to {} different URLs.",
                            targets.len()
                        ),
                        facts,
                        vec![
                            "Remove conflicting <link rel=\"canonical\"> tags so only one authoritative target URL is declared.".to_string(),
                        ],
                    );
                }

                // RFC 6596 §3 recommends a single canonical link; identical normalized duplicates are WARN.
                warnings.push(format!(
                    "Found {canonical_count} duplicate <link rel=\"canonical\"> elements resolving to the same URL; keep a single tag per RFC 6596 §3."
                ));
            }

            if has_relative {
                warnings.push(
                    "Relative canonical URL is valid per RFC 6596 §3, but an absolute URL (`https://...`) is recommended for unambiguous crawling.".to_string(),
                );
            }
        }

        if !warnings.is_empty() {
            return CheckOutcome::warn(
                format!("{} metadata/canonical recommendation(s).", warnings.len()),
                facts,
                warnings,
            );
        }

        CheckOutcome::pass(
            "Title, language, meta description, and canonical URL are all valid.",
            facts,
        )
    }
}

fn compute_effective_base(base_href: Option<&str>, doc_url: Option<&str>) -> Option<Url> {
    let parsed_doc = doc_url
        .and_then(|u| Url::parse(u).ok())
        .filter(|u| matches!(u.scheme(), "http" | "https"));

    match (base_href, parsed_doc) {
        (Some(base), doc_opt) => {
            if let Ok(abs_base) = Url::parse(base) {
                if matches!(abs_base.scheme(), "http" | "https") {
                    return Some(abs_base);
                }
            }
            doc_opt.and_then(|d| d.join(base).ok())
        }
        (None, doc_opt) => doc_opt,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_canonical_via_whatwg_url_preserving_empty_segments_and_filename() {
        let base_post = compute_effective_base(None, Some("https://example.test/docs/post.html")).unwrap();
        assert_eq!(
            base_post.join("?lang=ko").unwrap().as_str(),
            "https://example.test/docs/post.html?lang=ko"
        );
        assert_ne!(
            base_post.join("/a//b").unwrap().as_str(),
            base_post.join("/a/b").unwrap().as_str()
        );
        assert_eq!(
            Url::parse("https://EXAMPLE.TEST:443/docs/").unwrap().as_str(),
            Url::parse("https://example.test/docs/").unwrap().as_str()
        );
    }
}
