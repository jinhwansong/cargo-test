use geo_core::{
    policy_path_matches, BotExpectation, CheckStatus, DocumentInput, GeoAnalyzer, GeoError,
    PolicyConfig,
};

#[test]
fn policy_path_glob_matches_prefix_boundaries_strictly() {
    assert!(policy_path_matches("/docs/**", "/docs"));
    assert!(policy_path_matches("/docs/**", "/docs/"));
    assert!(policy_path_matches("/docs/**", "/docs/install/"));
    assert!(!policy_path_matches("/docs/**", "/docs-old/"));
    assert!(!policy_path_matches("/docs/**", "/docs-old/install/"));
    assert!(policy_path_matches("/guide.html", "/guide.html"));
    assert!(!policy_path_matches("/guide.html", "/guide.html/sub"));
}

#[test]
fn docs_fixture_fails_only_install_search_bot_and_passes_after_fix() {
    let config_raw = include_str!("../../../fixtures/policy/geo.config.json");
    let robots_bad = include_str!("../../../fixtures/policy/robots.txt");
    let robots_fixed = include_str!("../../../fixtures/policy/robots-fixed.txt");
    let html = include_str!("../../../fixtures/baseline/clean-doc.html");

    let policy = PolicyConfig::from_json_str(config_raw).unwrap();
    let analyzer = GeoAnalyzer::default();

    // 1) Broken robots.txt: install -> OAI-SearchBot FAIL (line 2, policies[0]), GPTBot PASS
    let install_input = DocumentInput::from_html(html)
        .with_url("https://docs.example.com/docs/install/")
        .with_robots_txt(robots_bad);
    let install_report = analyzer
        .analyze_with_policy(&install_input, &policy, "geo.config.json")
        .unwrap();

    assert_eq!(install_report.policy_checks.len(), 2);
    let oai = install_report
        .policy_checks
        .iter()
        .find(|p| p.bot == "OAI-SearchBot")
        .unwrap();
    assert_eq!(oai.status, CheckStatus::Fail);
    assert_eq!(oai.expected, BotExpectation::Allow);
    assert_eq!(oai.actual, BotExpectation::Disallow);
    assert_eq!(oai.source.line, Some(2));
    assert_eq!(oai.source.directive, "Disallow: /docs/");
    assert_eq!(oai.policy.index, 0);

    let gpt = install_report
        .policy_checks
        .iter()
        .find(|p| p.bot == "GPTBot")
        .unwrap();
    assert_eq!(gpt.status, CheckStatus::Pass);

    // 2) Broken robots.txt: drafts -> both OAI-SearchBot (policies[1]) and GPTBot (inherited policies[0]) PASS
    let drafts_input = DocumentInput::from_html(html)
        .with_url("https://docs.example.com/docs/drafts/note/")
        .with_robots_txt(robots_bad);
    let drafts_report = analyzer
        .analyze_with_policy(&drafts_input, &policy, "geo.config.json")
        .unwrap();
    assert_eq!(drafts_report.policy_checks.len(), 2);
    assert!(drafts_report
        .policy_checks
        .iter()
        .all(|p| p.status == CheckStatus::Pass));
    assert_eq!(
        drafts_report
            .policy_checks
            .iter()
            .find(|p| p.bot == "OAI-SearchBot")
            .unwrap()
            .policy
            .index,
        1
    );
    assert_eq!(
        drafts_report
            .policy_checks
            .iter()
            .find(|p| p.bot == "GPTBot")
            .unwrap()
            .policy
            .index,
        0
    );

    // 3) Fixed robots.txt: all 4 checks across both pages PASS
    for url in [
        "https://docs.example.com/docs/install/",
        "https://docs.example.com/docs/drafts/note/",
    ] {
        let input = DocumentInput::from_html(html)
            .with_url(url)
            .with_robots_txt(robots_fixed);
        let report = analyzer
            .analyze_with_policy(&input, &policy, "geo.config.json")
            .unwrap();
        assert_eq!(report.policy_checks.len(), 2);
        assert!(report
            .policy_checks
            .iter()
            .all(|p| p.status == CheckStatus::Pass));
    }
}

#[test]
fn unknown_bot_and_missing_robots_txt_return_errors() {
    let bad_bot_cfg = r#"{"policies":[{"path":"/docs/**","bots":{"FakeBot": "allow"}}]}"#;
    let err = PolicyConfig::from_json_str(bad_bot_cfg).unwrap_err();
    assert!(matches!(err, GeoError::UnknownBot(ref b) if b == "FakeBot"));

    // Typo in top-level key (`polices` instead of `policies`) must fail via deny_unknown_fields
    let typo_cfg = r#"{"baseUrl":"https://docs.example.com/","polices":[{"path":"/docs/**","bots":{"OAI-SearchBot":"allow"}}]}"#;
    let typo_err = PolicyConfig::from_json_str(typo_cfg).unwrap_err();
    assert!(matches!(typo_err, GeoError::InvalidPolicyConfig(_)));

    // Invalid baseUrl without host (e.g. "https://", "https:///sub") must fail validation
    for bad_base in ["https://", "http://", "https:///project/", "https://bad host/"] {
        let cfg = format!(r#"{{"baseUrl":"{bad_base}","policies":[]}}"#);
        let err = PolicyConfig::from_json_str(&cfg).unwrap_err();
        assert!(
            matches!(err, GeoError::InvalidPolicyConfig(_)),
            "expected InvalidPolicyConfig for baseUrl `{bad_base}`"
        );
    }
    // Valid baseUrl with subpath, dot-segments, and IDN host must pass validation
    for ok_base in [
        "https://example.test/project/",
        "https://example.test/project/v1/../",
        "https://도메인.example/project/",
    ] {
        let cfg = format!(r#"{{"baseUrl":"{ok_base}","policies":[]}}"#);
        assert!(
            PolicyConfig::from_json_str(&cfg).is_ok(),
            "expected valid baseUrl `{ok_base}`"
        );
    }

    // Korean raw UTF-8 policy path matches percent-encoded public URL path
    assert!(policy_path_matches("/문서/**", "/%EB%AC%B8%EC%84%9C/"));
    assert!(policy_path_matches("/문서/**", "/%EB%AC%B8%EC%84%9C/guide/"));
    assert!(!policy_path_matches("/문서/**", "/%EB%AC%B8%EC%84%9C2/"));

    // <base href="https://cdn.example/"> affects relative canonical, NOT crawl policy path
    let html_with_base = r#"
        <html lang="en">
          <head>
            <base href="https://cdn.example/" />
            <title>Install</title>
            <link rel="canonical" href="install/" />
          </head>
          <body><main><h1>Install</h1><p>Static documentation content with base href set to a CDN host.</p></main></body>
        </html>
    "#;
    let valid_cfg =
        PolicyConfig::from_json_str(include_str!("../../../fixtures/policy/geo.config.json"))
            .unwrap();
    let robots_bad = include_str!("../../../fixtures/policy/robots.txt");
    let base_input = DocumentInput::from_html(html_with_base)
        .with_url("https://docs.example.com/docs/install/")
        .with_robots_txt(robots_bad);
    let base_report = GeoAnalyzer::default()
        .analyze_with_policy(&base_input, &valid_cfg, "geo.config.json")
        .unwrap();
    let oai_base = base_report
        .policy_checks
        .iter()
        .find(|p| p.bot == "OAI-SearchBot")
        .unwrap();
    assert_eq!(oai_base.path, "/docs/install/");
    assert_eq!(oai_base.status, CheckStatus::Fail);

    let html = include_str!("../../../fixtures/baseline/clean-doc.html");
    let input_missing_robots =
        DocumentInput::from_html(html).with_url("https://docs.example.com/docs/install/");

    let err = GeoAnalyzer::default()
        .analyze_with_policy(&input_missing_robots, &valid_cfg, "geo.config.json")
        .unwrap_err();
    assert!(matches!(err, GeoError::MissingRobotsTxtForPolicy));

    // Existing but empty robots.txt is allowed by default (NOT MissingRobotsTxtForPolicy)
    let input_empty_robots = DocumentInput::from_html(html)
        .with_url("https://docs.example.com/docs/install/")
        .with_robots_txt("");
    let report = GeoAnalyzer::default()
        .analyze_with_policy(&input_empty_robots, &valid_cfg, "geo.config.json")
        .unwrap();
    assert_eq!(report.policy_checks.len(), 2);
    // OAI-SearchBot expected allow -> PASS; GPTBot expected disallow -> FAIL (default allow)
    assert_eq!(
        report
            .policy_checks
            .iter()
            .find(|p| p.bot == "OAI-SearchBot")
            .unwrap()
            .status,
        CheckStatus::Pass
    );
    assert_eq!(
        report
            .policy_checks
            .iter()
            .find(|p| p.bot == "GPTBot")
            .unwrap()
            .status,
        CheckStatus::Fail
    );
}
