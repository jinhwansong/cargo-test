use std::collections::BTreeSet;

use crate::parser::ParsedDocument;
use crate::rule::{Category, CheckOutcome, Rule, Severity};

/// Verifies HTML metadata (`<title>`, `<html lang>`, `<meta name="description">`) and RFC 6596 canonical links.
///
/// - Relative canonical URLs are resolved per RFC 3986 §5.2.2 against HTML `<base href>` and/or document URL.
/// - Duplicate canonical links resolving to the **same** target URL emit `WARN` (RFC 6596 §3 recommends one).
/// - Duplicate canonical links resolving to **different** target URLs emit `FAIL` (conflicting targets).
/// - Recommending an absolute canonical URL emits `WARN`, and relative canonicals without any base URL emit `SKIP`.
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
        "Checks <title>, <html lang>, <meta description>, and resolves canonical links per RFC 3986 & RFC 6596."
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
            let mut resolved_targets = Vec::with_capacity(canonical_count);
            let mut has_relative = false;
            let mut unresolved_relative = false;

            for raw_canonical in &doc.canonical_urls {
                if is_absolute_http_url(raw_canonical) {
                    resolved_targets.push(raw_canonical.clone());
                } else {
                    has_relative = true;
                    match resolve_relative_url(
                        raw_canonical,
                        doc.base_href.as_deref(),
                        doc.url.as_deref(),
                    ) {
                        Some(resolved) => {
                            facts.push(format!("Resolved relative canonical: {resolved}"));
                            resolved_targets.push(resolved);
                        }
                        None => {
                            unresolved_relative = true;
                        }
                    }
                }
            }

            if canonical_count > 1 {
                if unresolved_relative {
                    // Compare raw strings when base URL is absent; if distinct raw values conflict, fail.
                    let unique_raw: BTreeSet<&str> =
                        doc.canonical_urls.iter().map(String::as_str).collect();
                    if unique_raw.len() > 1 {
                        return CheckOutcome::fail(
                            format!(
                                "Found {canonical_count} conflicting <link rel=\"canonical\"> elements with different targets."
                            ),
                            facts,
                            vec![
                                "Keep a single <link rel=\"canonical\"> pointing to one authoritative URL."
                                    .to_string(),
                            ],
                        );
                    }
                    return CheckOutcome::skip(
                        "Duplicate relative canonical URLs cannot be resolved without a document URL or absolute <base href>.",
                    );
                }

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

                // RFC 6596 §3 recommends a single canonical link; identical duplicates are WARN, not FAIL.
                warnings.push(format!(
                    "Found {canonical_count} duplicate <link rel=\"canonical\"> elements pointing to the same URL; keep a single tag per RFC 6596 §3."
                ));
            } else if unresolved_relative {
                return CheckOutcome::skip(
                    "Relative canonical URL cannot be resolved without a document URL or absolute <base href>.",
                );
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

fn is_absolute_http_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Resolves a relative URL against an optional `<base href>` and document URL per RFC 3986 §5.2.2.
fn resolve_relative_url(
    target: &str,
    base_href: Option<&str>,
    doc_url: Option<&str>,
) -> Option<String> {
    if is_absolute_http_url(target) {
        return Some(target.to_string());
    }

    let effective_base = match (base_href, doc_url) {
        (Some(base), _) if is_absolute_http_url(base) => base.to_string(),
        (Some(base), Some(doc)) if is_absolute_http_url(doc) => resolve_against(base, doc)?,
        (None, Some(doc)) if is_absolute_http_url(doc) => doc.to_string(),
        _ => return None,
    };

    resolve_against(target, &effective_base)
}

/// RFC 3986 §5.2.2 reference resolution against an absolute HTTP(S) `base` URL.
fn resolve_against(reference: &str, base: &str) -> Option<String> {
    let base_no_frag = base.split('#').next().unwrap_or(base);
    let scheme_end = base_no_frag.find("://")?;
    let scheme = &base_no_frag[..scheme_end];
    let after_scheme = &base_no_frag[scheme_end + 3..];
    let (authority, base_path_and_query) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => (after_scheme, "/"),
    };
    let (base_path, base_query) = match base_path_and_query.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (base_path_and_query, None),
    };

    let (ref_no_frag, ref_frag) = match reference.split_once('#') {
        Some((r, f)) => (r, Some(f)),
        None => (reference, None),
    };

    let resolved_no_frag = if let Some(rest) = ref_no_frag.strip_prefix("//") {
        format!("{scheme}://{rest}")
    } else if ref_no_frag.is_empty() {
        // Empty reference or fragment-only reference preserves base path and base query
        match base_query {
            Some(q) => format!("{scheme}://{authority}{base_path}?{q}"),
            None => format!("{scheme}://{authority}{base_path}"),
        }
    } else if let Some(query) = ref_no_frag.strip_prefix('?') {
        // RFC 3986 §5.2.2: query-only reference preserves the entire base path (including filename)
        format!("{scheme}://{authority}{base_path}?{query}")
    } else {
        let (ref_path, ref_query) = match ref_no_frag.split_once('?') {
            Some((p, q)) => (p, Some(q)),
            None => (ref_no_frag, None),
        };
        let merged = if ref_path.starts_with('/') {
            ref_path.to_string()
        } else {
            let base_dir = match base_path.rfind('/') {
                Some(idx) => &base_path[..=idx],
                None => "/",
            };
            format!("{base_dir}{ref_path}")
        };
        let clean_path = normalize_dot_segments(&merged);
        match ref_query {
            Some(q) => format!("{scheme}://{authority}{clean_path}?{q}"),
            None => format!("{scheme}://{authority}{clean_path}"),
        }
    };

    match ref_frag {
        Some(f) => Some(format!("{resolved_no_frag}#{f}")),
        None => Some(resolved_no_frag),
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
    fn resolves_relative_canonical_including_query_only_per_rfc3986() {
        assert_eq!(
            resolve_relative_url(
                "?lang=ko",
                None,
                Some("https://example.test/docs/post.html")
            )
            .as_deref(),
            Some("https://example.test/docs/post.html?lang=ko")
        );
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
