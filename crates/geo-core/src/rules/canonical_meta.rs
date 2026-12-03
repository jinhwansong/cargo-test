use crate::parser::ParsedDocument;
use crate::rule::{Category, CheckOutcome, Rule, Severity};

/// Verifies HTML metadata (`<title>`, `<html lang>`, `<meta name="description">`) and RFC 6596 canonical links.
///
/// Relative canonical URLs are resolved against a valid HTML `<base href>` and/or document URL.
/// Recommending an absolute canonical URL is emitted as `WARN` (not `FAIL`), and if no base URL
/// is available to resolve a relative canonical, the rule reports `SKIP` with an explicit reason.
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
        "Checks <title>, <html lang>, <meta description>, and resolves relative canonical links against <base href> and document URL."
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
                "<link rel=\"canonical\">: {}",
                doc.canonical_urls
                    .first()
                    .map(String::as_str)
                    .unwrap_or("(missing)")
            ),
        ];

        if let Some(base) = doc.base_href.as_deref() {
            facts.push(format!("<base href>: {base}"));
        }

        // Hard spec violation: multiple conflicting canonical links (RFC 6596)
        if canonical_count > 1 {
            return CheckOutcome::fail(
                format!("Found {canonical_count} canonical links; RFC 6596 allows at most one."),
                facts,
                vec![
                    "Keep a single <link rel=\"canonical\"> element per HTML document.".to_string(),
                ],
            );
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
            let raw_canonical = &doc.canonical_urls[0];
            if !is_absolute_http_url(raw_canonical) {
                match resolve_relative_url(raw_canonical, doc.base_href.as_deref(), doc.url.as_deref()) {
                    Some(resolved) => {
                        facts.push(format!("Resolved relative canonical: {resolved}"));
                        warnings.push(
                            "Relative canonical URL is valid per RFC 6596 §3, but an absolute URL (`https://...`) is recommended for unambiguous crawling.".to_string(),
                        );
                    }
                    None => {
                        return CheckOutcome::skip(
                            "Relative canonical URL cannot be resolved without a document URL or absolute <base href>.",
                        );
                    }
                }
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

fn is_absolute_http_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Resolves a relative URL against an optional `<base href>` and document URL.
fn resolve_relative_url(
    target: &str,
    base_href: Option<&str>,
    doc_url: Option<&str>,
) -> Option<String> {
    if is_absolute_http_url(target) {
        return Some(target.to_string());
    }

    // Effective base: `<base href>` resolved against `doc_url` if needed.
    let effective_base = match (base_href, doc_url) {
        (Some(base), _) if is_absolute_http_url(base) => base.to_string(),
        (Some(base), Some(doc)) if is_absolute_http_url(doc) => resolve_against(base, doc)?,
        (None, Some(doc)) if is_absolute_http_url(doc) => doc.to_string(),
        _ => return None,
    };

    resolve_against(target, &effective_base)
}

fn resolve_against(reference: &str, base: &str) -> Option<String> {
    let scheme_end = base.find("://")?;
    let scheme = &base[..scheme_end];
    let after_scheme = &base[scheme_end + 3..];
    let (authority, base_path) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => (after_scheme, "/"),
    };

    if let Some(rest) = reference.strip_prefix("//") {
        return Some(format!("{scheme}://{rest}"));
    }

    let raw_path = if reference.starts_with('/') {
        reference.to_string()
    } else {
        let base_dir = match base_path.rfind('/') {
            Some(idx) => &base_path[..=idx],
            None => "/",
        };
        format!("{base_dir}{reference}")
    };

    let (path_part, query_part) = match raw_path.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (raw_path.as_str(), None),
    };
    let clean_path = normalize_dot_segments(path_part);

    match query_part {
        Some(q) => Some(format!("{scheme}://{authority}{clean_path}?{q}")),
        None => Some(format!("{scheme}://{authority}{clean_path}")),
    }
}

fn normalize_dot_segments(path: &str) -> String {
    let trailing_slash = path.ends_with('/') || path.ends_with("/.") || path.ends_with("/..");
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            normal => stack.push(normal),
        }
    }
    let mut out = String::from("/");
    out.push_str(&stack.join("/"));
    if trailing_slash && out.len() > 1 {
        out.push('/');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relative_canonical_with_base_and_doc_url() {
        assert_eq!(
            resolve_relative_url(
                "install/",
                Some("https://docs.example.com/docs/"),
                Some("https://other.example.com/")
            )
            .as_deref(),
            Some("https://docs.example.com/docs/install/")
        );
        assert_eq!(
            resolve_relative_url(
                "../guide/",
                None,
                Some("https://docs.example.com/docs/install/")
            )
            .as_deref(),
            Some("https://docs.example.com/docs/guide/")
        );
        assert_eq!(resolve_relative_url("/docs/install/", None, None), None);
    }
}
