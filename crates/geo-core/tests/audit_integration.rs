use geo_core::{
    Category, CheckOutcome, CheckStatus, DocumentInput, GeoAnalyzer, GeoError, ParsedDocument,
    Rule, Severity,
};

fn status_of(report: &geo_core::GeoReport, rule_id: &str) -> CheckStatus {
    report
        .checks
        .iter()
        .find(|c| c.rule_id == rule_id)
        .unwrap()
        .status
}

#[test]
fn empty_html_returns_error() {
    let err = GeoAnalyzer::default()
        .analyze(&DocumentInput::from_html("   \n  "))
        .unwrap_err();
    assert!(matches!(err, GeoError::EmptyInput));
}

#[test]
fn ssr_content_inside_root_passes_and_hidden_main_does_not_fail() {
    let html = r#"
        <!doctype html>
        <html lang="ko">
          <head>
            <base href="https://docs.example.com/docs/" />
            <title>SSR Next Export Page</title>
            <meta name="description" content="Valid static export page with SSR text inside #root." />
            <link rel="canonical" href="install/" />
            <script type="application/ld+json">
              {
                "@context": "https://schema.org",
                "@graph": [
                  { "@type": "Organization", "name": "Example Corp" },
                  { "@type": "Article", "headline": "Install", "author": "Docs", "datePublished": "2026-01-01" }
                ]
              }
            </script>
          </head>
          <body>
            <div id="root">
              <main>
                <h1>Install</h1>
                <h1>Secondary H1</h1>
                <h3>Skipped H2</h3>
                <p>Server-rendered documentation text inside #root is fully readable by non-JS crawlers and must pass raw-html-text without false positives.</p>
              </main>
              <main hidden>
                <p>Hidden secondary view</p>
              </main>
            </div>
            <script src="/bundle.js"></script>
          </body>
        </html>
    "#;

    let llms = "# Example Docs\n\n## Guides\n- [Install](./install/)\n";
    let input = DocumentInput::from_html(html).with_llms_txt(llms);
    let report = GeoAnalyzer::default().analyze(&input).unwrap();

    assert!(report.has_no_failures(), "report was: {report:#?}");
    assert_eq!(status_of(&report, "raw-html-text"), CheckStatus::Pass);
    assert_eq!(status_of(&report, "semantic-landmarks"), CheckStatus::Pass);
    assert_eq!(status_of(&report, "json-ld-spec"), CheckStatus::Pass);
    assert_eq!(status_of(&report, "llms-txt-spec"), CheckStatus::Pass);
    assert_eq!(status_of(&report, "canonical-and-meta"), CheckStatus::Warn);
    assert_eq!(status_of(&report, "heading-outline"), CheckStatus::Warn);
    assert_eq!(report.facts.json_ld_types, vec!["Organization", "Article"]);
}

#[test]
fn relative_canonical_without_any_base_url_skips_with_reason() {
    let html = r#"
        <html lang="en">
          <head>
            <title>Relative Canonical Without Base</title>
            <link rel="canonical" href="/docs/install/" />
          </head>
          <body>
            <main>
              <h1>Relative Canonical</h1>
              <p>Enough visible text to pass raw HTML checks cleanly even without a document URL.</p>
            </main>
          </body>
        </html>
    "#;

    let report = GeoAnalyzer::default()
        .analyze(&DocumentInput::from_html(html))
        .unwrap();
    let canonical = report
        .checks
        .iter()
        .find(|c| c.rule_id == "canonical-and-meta")
        .unwrap();
    assert_eq!(canonical.status, CheckStatus::Skip);
    assert!(canonical.summary.contains("without a document URL"));
}

#[test]
fn json_ld_array_and_duplicate_visible_main_behave_per_spec() {
    let html = r#"
        <html lang="en">
          <head>
            <title>Array JSON-LD &amp; Duplicate Main</title>
            <script type="application/ld+json">
              [
                { "@context": "https://schema.org", "@type": "WebSite", "name": "Docs", "url": "https://docs.example.com/" },
                { "@context": "https://schema.org", "@type": "Organization", "name": "Docs Org" }
              ]
            </script>
          </head>
          <body>
            <main><p>First visible main landmark with plenty of content for static inspection.</p></main>
            <main><p>Second visible main landmark violates HTML spec.</p></main>
          </body>
        </html>
    "#;

    let report = GeoAnalyzer::default()
        .analyze(&DocumentInput::from_html(html))
        .unwrap();
    assert_eq!(status_of(&report, "json-ld-spec"), CheckStatus::Pass);
    assert_eq!(status_of(&report, "semantic-landmarks"), CheckStatus::Fail);
}

#[test]
fn rejects_invalid_json_ld_primitives_and_numeric_context_and_empty_llms_txt() {
    // Invalid JSON-LD grammar -> FAIL (including non-object elements in root or top-level array @graph)
    for invalid_ld in [
        "42",
        r#"{"@context": 3, "@type": "Article"}"#,
        r#"{"@context": "https://schema.org", "@type": "Thing", "@graph": [42]}"#,
        r#"[{"@context": "https://schema.org", "@type": "Thing", "@graph": [42]}]"#,
    ] {
        let html = format!(
            r#"<html lang="en"><head><title>Bad LD</title><script type="application/ld+json">{invalid_ld}</script></head><body><main><h1>Bad LD</h1><p>Static body text long enough to pass raw HTML visibility checks.</p></main></body></html>"#
        );
        let report = GeoAnalyzer::default()
            .analyze(&DocumentInput::from_html(html))
            .unwrap();
        assert_eq!(
            status_of(&report, "json-ld-spec"),
            CheckStatus::Fail,
            "expected FAIL for JSON-LD payload `{invalid_ld}`"
        );
    }

    // Valid top-level array containing an object with valid @graph node objects -> PASS
    let valid_array_graph = r#"<html lang="en"><head><title>Ok</title><script type="application/ld+json">[{"@context":"https://schema.org","@type":"Thing","@graph":[{"@type":"Thing"}]}]</script></head><body><main><h1>Ok</h1><p>Static body text long enough to pass raw HTML visibility checks.</p></main></body></html>"#;
    let valid_array_graph_rep = GeoAnalyzer::default()
        .analyze(&DocumentInput::from_html(valid_array_graph))
        .unwrap();
    assert_eq!(
        status_of(&valid_array_graph_rep, "json-ld-spec"),
        CheckStatus::Pass
    );

    // Valid empty JSON-LD documents (`[]` and empty `@graph`) -> WARN (NOT FAIL)
    for empty_valid_ld in ["[]", r#"{"@context":"https://schema.org","@graph":[]}"#] {
        let html = format!(
            r#"<html lang="en"><head><title>Empty Valid LD</title><script type="application/ld+json">{empty_valid_ld}</script></head><body><main><h1>Ok</h1><p>Static body text long enough to pass raw HTML visibility checks.</p></main></body></html>"#
        );
        let report = GeoAnalyzer::default()
            .analyze(&DocumentInput::from_html(html))
            .unwrap();
        assert_eq!(
            status_of(&report, "json-ld-spec"),
            CheckStatus::Warn,
            "expected WARN (not FAIL) for valid empty JSON-LD `{empty_valid_ld}`"
        );
    }

    // Identical duplicate canonical (including case/default port normalization) -> WARN;
    // conflicting canonical (including `/a//b` vs `/a/b`) -> FAIL;
    // unresolved relative duplicates (`./guide` vs `guide` without base) -> SKIP
    let dup_same = r#"<html lang="en"><head><title>Dup</title><meta name="description" content="desc"/><link rel="canonical" href="https://EXAMPLE.TEST:443/docs/"/><link rel="canonical" href="https://example.test/docs/"/></head><body><main><h1>Dup</h1><p>Static body text long enough to pass raw HTML visibility checks.</p></main></body></html>"#;
    let dup_same_rep = GeoAnalyzer::default()
        .analyze(&DocumentInput::from_html(dup_same))
        .unwrap();
    assert_eq!(status_of(&dup_same_rep, "canonical-and-meta"), CheckStatus::Warn);

    let dup_empty_seg = r#"<html lang="en"><head><title>EmptySeg</title><meta name="description" content="desc"/><link rel="canonical" href="/a//b"/><link rel="canonical" href="/a/b"/></head><body><main><h1>EmptySeg</h1><p>Static body text long enough to pass raw HTML visibility checks.</p></main></body></html>"#;
    let dup_empty_seg_rep = GeoAnalyzer::default()
        .analyze(&DocumentInput::from_html(dup_empty_seg).with_url("https://example.test/docs/"))
        .unwrap();
    assert_eq!(status_of(&dup_empty_seg_rep, "canonical-and-meta"), CheckStatus::Fail);

    let dup_rel_nobase = r#"<html lang="en"><head><title>RelNoBase</title><meta name="description" content="desc"/><link rel="canonical" href="./guide"/><link rel="canonical" href="guide"/></head><body><main><h1>RelNoBase</h1><p>Static body text long enough to pass raw HTML visibility checks.</p></main></body></html>"#;
    let dup_rel_nobase_rep = GeoAnalyzer::default()
        .analyze(&DocumentInput::from_html(dup_rel_nobase))
        .unwrap();
    assert_eq!(status_of(&dup_rel_nobase_rep, "canonical-and-meta"), CheckStatus::Skip);

    let dup_conflict = r#"<html lang="en"><head><title>Conflict</title><meta name="description" content="desc"/><link rel="canonical" href="https://example.test/a/"/><link rel="canonical" href="https://example.test/b/"/></head><body><main><h1>Conflict</h1><p>Static body text long enough to pass raw HTML visibility checks.</p></main></body></html>"#;
    let dup_conflict_rep = GeoAnalyzer::default()
        .analyze(&DocumentInput::from_html(dup_conflict))
        .unwrap();
    assert_eq!(status_of(&dup_conflict_rep, "canonical-and-meta"), CheckStatus::Fail);

    // Query-only relative canonical preserves filename per RFC 3986 §5.2.2
    let query_canon = r#"<html lang="en"><head><title>Post</title><meta name="description" content="desc"/><link rel="canonical" href="?lang=ko"/></head><body><main><h1>Post</h1><p>Static body text long enough to pass raw HTML visibility checks.</p></main></body></html>"#;
    let query_rep = GeoAnalyzer::default()
        .analyze(&DocumentInput::from_html(query_canon).with_url("https://example.test/docs/post.html"))
        .unwrap();
    let canon_check = query_rep
        .checks
        .iter()
        .find(|c| c.rule_id == "canonical-and-meta")
        .unwrap();
    assert_eq!(canon_check.status, CheckStatus::Warn);
    assert!(
        canon_check
            .facts
            .iter()
            .any(|f| f.contains("https://example.test/docs/post.html?lang=ko")),
        "expected filename preserved in resolved canonical, facts={:?}",
        canon_check.facts
    );

    // Existing 0-byte llms.txt must FAIL (missing required H1), NOT SKIP
    let html = r#"<html lang="en"><head><title>Empty llms</title></head><body><main><h1>Ok</h1><p>Static body text long enough to pass raw HTML visibility checks.</p></main></body></html>"#;
    let empty_llms = GeoAnalyzer::default()
        .analyze(&DocumentInput::from_html(html).with_llms_txt(""))
        .unwrap();
    assert_eq!(status_of(&empty_llms, "llms-txt-spec"), CheckStatus::Fail);

    // Missing llms.txt must SKIP
    let missing_llms = GeoAnalyzer::default()
        .analyze(&DocumentInput::from_html(html))
        .unwrap();
    assert_eq!(status_of(&missing_llms, "llms-txt-spec"), CheckStatus::Skip);
}

struct RequireLangKoRule;

impl Rule for RequireLangKoRule {
    fn id(&self) -> &'static str {
        "require-lang-ko"
    }

    fn name(&self) -> &'static str {
        "Korean lang attribute"
    }

    fn spec_ref(&self) -> &'static str {
        "Custom Policy"
    }

    fn description(&self) -> &'static str {
        "Ensures <html lang> starts with ko."
    }

    fn category(&self) -> Category {
        Category::Metadata
    }

    fn severity(&self) -> Severity {
        Severity::Info
    }

    fn check(&self, doc: &ParsedDocument) -> CheckOutcome {
        if doc
            .lang
            .as_deref()
            .map(|l| l.starts_with("ko"))
            .unwrap_or(false)
        {
            CheckOutcome::pass("lang is ko", vec![])
        } else {
            CheckOutcome::fail("lang is not ko", vec![], vec!["Set lang=\"ko\"".to_string()])
        }
    }
}

#[test]
fn supports_custom_rules_and_disabling_rules() {
    let html = r#"<html lang="ko"><body><main><h1>Hi</h1></main></body></html>"#;
    let report = GeoAnalyzer::empty()
        .with_rule(RequireLangKoRule)
        .analyze(&DocumentInput::from_html(html))
        .unwrap();
    assert_eq!(report.summary.passed, 1);

    let trimmed = GeoAnalyzer::default().without_rule("llms-txt-spec");
    assert_eq!(trimmed.rules().len(), 7);
}
