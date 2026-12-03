use geo_core::{DocumentInput, GeoAnalyzer};

fn main() {
    let analyzer = GeoAnalyzer::default();

    let broken_page = DocumentInput::from_html(
        r#"
        <!doctype html>
        <html>
          <head>
            <meta name="robots" content="noindex" />
            <script type="application/ld+json">{ invalid json }</script>
          </head>
          <body>
            <div id="root"></div>
            <script src="/bundle.js"></script>
          </body>
        </html>
        "#,
    )
    .with_url("https://example.com/private/app")
    .with_robots_txt("User-agent: *\nDisallow: /private/\n")
    .with_llms_txt("just plain text without H1 or links");

    let clean_page = DocumentInput::from_html(
        r#"
        <!doctype html>
        <html lang="ko">
          <head>
            <title>Technical GEO Checklist</title>
            <meta name="description" content="Spec-based technical audit for AI crawlers." />
            <link rel="canonical" href="https://example.com/docs/geo" />
            <script type="application/ld+json">
              {"@context":"https://schema.org","@type":"Article","headline":"Technical GEO","author":"geo-lint","datePublished":"2026-03-01"}
            </script>
          </head>
          <body>
            <main>
              <article>
                <h1>Technical GEO Checklist</h1>
                <p>Server-rendered HTML, valid JSON-LD, RFC 9309 robots.txt, and llmstxt.org manifests are verifiable technical facts.</p>
                <h2>Specification Checks</h2>
                <p>No subjective weights—only Pass, Warn, Fail, or Skip against public standards.</p>
              </article>
            </main>
          </body>
        </html>
        "#,
    )
    .with_url("https://example.com/docs/geo")
    .with_robots_txt("User-agent: *\nAllow: /\n\nUser-agent: CCBot\nDisallow: /\n")
    .with_llms_txt("# geo-lint\n\n> Spec-based Technical GEO Linter.\n\n## Docs\n- [Guide](https://example.com/docs/geo): Spec overview\n");

    for (label, input) in [
        ("1) 기술적 결함이 많은 페이지", broken_page),
        ("2) 규격 충족 페이지 (CCBot만 의도적 차단)", clean_page),
    ] {
        let report = analyzer.analyze(&input).expect("valid input");
        println!("========================================");
        println!("{label}");
        println!(
            "Passed: {}/{} ({}%) | Warn: {} | Fail: {} | Skip: {}",
            report.summary.passed,
            report.summary.applicable,
            report.summary.pass_rate_percent,
            report.summary.warnings,
            report.summary.failed,
            report.summary.skipped
        );
        for check in &report.checks {
            println!(
                "  - [{:?}] {:<20} [{}] — {}",
                check.status, check.rule_id, check.spec_ref, check.summary
            );
        }
    }
}
