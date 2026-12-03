use geo_core::{CheckStatus, DocumentInput, GeoAnalyzer};

fn status_of(report: &geo_core::GeoReport, rule_id: &str) -> CheckStatus {
    report
        .checks
        .iter()
        .find(|c| c.rule_id == rule_id)
        .unwrap_or_else(|| panic!("missing rule {rule_id}"))
        .status
}

#[test]
fn calibrated_clean_doc_without_policy_has_zero_failures() {
    let html = include_str!("../../../fixtures/baseline/clean-doc.html");
    let robots = include_str!("../../../fixtures/baseline/robots-block-docs.txt");
    let llms = include_str!("../../../fixtures/baseline/llms-h1-only.txt");

    let input = DocumentInput::from_html(html)
        .with_url("https://docs.example.com/docs/install/")
        .with_robots_txt(robots)
        .with_llms_txt(llms);

    let report = GeoAnalyzer::default().analyze(&input).unwrap();
    assert!(report.has_no_failures());
    assert_eq!(status_of(&report, "raw-html-text"), CheckStatus::Pass);
    assert_eq!(status_of(&report, "meta-robots-ai"), CheckStatus::Pass);
    // PR 2: observed blocks without explicit policy never fail
    assert_eq!(status_of(&report, "robots-txt-ai-bots"), CheckStatus::Pass);
    assert_eq!(status_of(&report, "json-ld-spec"), CheckStatus::Pass);
    // PR 3: H1-only llms.txt is valid per llmstxt.org
    assert_eq!(status_of(&report, "llms-txt-spec"), CheckStatus::Pass);
    assert_eq!(status_of(&report, "canonical-and-meta"), CheckStatus::Pass);
    assert_eq!(status_of(&report, "semantic-landmarks"), CheckStatus::Pass);
    assert_eq!(status_of(&report, "heading-outline"), CheckStatus::Pass);
}

#[test]
fn calibrated_broken_spa_only_fails_on_hard_spec_violation() {
    let html = include_str!("../../../fixtures/baseline/broken-spa.html");
    let input = DocumentInput::from_html(html).with_url("https://docs.example.com/app/");
    let report = GeoAnalyzer::default().analyze(&input).unwrap();

    // PR 3: empty CSR shell is WARN with evidence
    assert_eq!(status_of(&report, "raw-html-text"), CheckStatus::Warn);
    // PR 2: meta robots noindex without policy is WARN
    assert_eq!(status_of(&report, "meta-robots-ai"), CheckStatus::Warn);
    assert_eq!(status_of(&report, "robots-txt-ai-bots"), CheckStatus::Skip);
    // Hard syntax error in JSON-LD stays FAIL
    assert_eq!(status_of(&report, "json-ld-spec"), CheckStatus::Fail);
    assert_eq!(status_of(&report, "llms-txt-spec"), CheckStatus::Skip);
    // PR 3: relative canonical resolved with doc URL -> WARN (absolute recommended)
    assert_eq!(status_of(&report, "canonical-and-meta"), CheckStatus::Warn);
    assert_eq!(status_of(&report, "semantic-landmarks"), CheckStatus::Warn);
    // PR 3: missing headings -> WARN
    assert_eq!(status_of(&report, "heading-outline"), CheckStatus::Warn);
}
