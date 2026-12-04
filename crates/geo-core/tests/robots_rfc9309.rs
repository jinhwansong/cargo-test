use geo_core::rules::{evaluate_bot_access, simulate_ai_bots};

#[test]
fn rfc9309_merges_multiple_groups_for_same_bot_without_merging_wildcard() {
    let robots = r#"
User-agent: *
Disallow: /secret/

User-agent: OAI-SearchBot
Disallow: /private/

User-agent: OAI-SearchBot
Disallow: /tmp/
"#;

    // Specific OAI-SearchBot groups merge (/private/ and /tmp/), but `*` (/secret/) is NOT merged!
    let secret = evaluate_bot_access(robots, "OAI-SearchBot", "/secret/page").unwrap();
    assert!(secret.allowed, "specific bot must not inherit wildcard group");

    let private = evaluate_bot_access(robots, "OAI-SearchBot", "/private/page").unwrap();
    assert!(!private.allowed);
    assert_eq!(private.matched_line, Some(6));

    let tmp = evaluate_bot_access(robots, "OAI-SearchBot", "/tmp/a").unwrap();
    assert!(!tmp.allowed);
    assert_eq!(tmp.matched_line, Some(9));

    // Unlisted bot falls back to `*`
    let claude_search = evaluate_bot_access(robots, "Claude-SearchBot", "/secret/page").unwrap();
    assert!(!claude_search.allowed);
    assert_eq!(claude_search.matched_group, "*");
    assert_eq!(claude_search.matched_line, Some(3));
}

#[test]
fn rfc9309_longest_match_and_allow_precedence_on_ties() {
    let robots = r#"
User-agent: *
Disallow: /docs/
Allow: /docs/
Disallow: /docs/drafts/
Allow: /docs/drafts/public/
"#;

    let docs = evaluate_bot_access(robots, "OAI-SearchBot", "/docs/install/").unwrap();
    assert!(docs.allowed, "equal length Allow must win over Disallow");
    assert_eq!(docs.matched_line, Some(4));

    let draft = evaluate_bot_access(robots, "OAI-SearchBot", "/docs/drafts/note/").unwrap();
    assert!(!draft.allowed);
    assert_eq!(draft.matched_line, Some(5));

    let draft_pub = evaluate_bot_access(robots, "OAI-SearchBot", "/docs/drafts/public/x").unwrap();
    assert!(draft_pub.allowed);
    assert_eq!(draft_pub.matched_line, Some(6));
}

#[test]
fn rfc9309_wildcards_end_anchor_and_percent_encoding() {
    let robots = r#"
User-agent: *
Disallow: /*.pdf$
Disallow: /~private/
Disallow: /encoded/%2f/
"#;

    assert!(!evaluate_bot_access(robots, "GPTBot", "/docs/guide.pdf").unwrap().allowed);
    assert!(evaluate_bot_access(robots, "GPTBot", "/docs/guide.pdf?v=1").unwrap().allowed);

    // %7E / %7e is unreserved `~` per RFC 9309 §2.2.2
    assert!(!evaluate_bot_access(robots, "GPTBot", "/%7eprivate/a").unwrap().allowed);
    assert!(!evaluate_bot_access(robots, "GPTBot", "/%7Eprivate/a").unwrap().allowed);

    // Reserved `%2F` stays distinct from literal `/` and normalizes hex case
    assert!(!evaluate_bot_access(robots, "GPTBot", "/encoded/%2F/x").unwrap().allowed);
    assert!(evaluate_bot_access(robots, "GPTBot", "/encoded///x").unwrap().allowed);
}

#[test]
fn empty_robots_txt_allows_all_bots_by_default() {
    let all = simulate_ai_bots("", "/docs/install/");
    assert_eq!(all.len(), 7);
    assert!(all.iter().all(|b| b.allowed));
    assert!(all.iter().any(|b| b.bot == "Claude-SearchBot"));
    assert!(all.iter().any(|b| b.bot == "ClaudeBot"));
    assert!(all.iter().any(|b| b.bot == "Google-Extended"));
}

#[test]
fn rfc9309_sitemap_does_not_split_user_agent_group() {
    let robots = "User-agent: GPTBot\nSitemap: https://docs.example.com/sitemap.xml\nDisallow: /docs/\n";
    let res = evaluate_bot_access(robots, "GPTBot", "/docs/install/").unwrap();
    assert!(!res.allowed, "Sitemap: must not terminate User-agent group per RFC 9309 §2.2.4");
    assert_eq!(res.matched_line, Some(3));
}

#[test]
fn rfc9309_utf8_korean_hash_and_encoded_slash_boundaries() {
    // 1) Raw UTF-8 Korean rule matches percent-encoded public URL path
    let robots_ko = "User-agent: OAI-SearchBot\nDisallow: /문서/\n";
    let ko = evaluate_bot_access(robots_ko, "OAI-SearchBot", "/%EB%AC%B8%EC%84%9C/").unwrap();
    assert!(!ko.allowed);
    assert_eq!(ko.matched_line, Some(2));

    // 2) Encoded `#` (`%23`) is not stripped as fragment
    let robots_hash = "User-agent: OAI-SearchBot\nDisallow: /docs/a%23b.html$\n";
    let hash_hit = evaluate_bot_access(robots_hash, "OAI-SearchBot", "/docs/a%23b.html").unwrap();
    let hash_other = evaluate_bot_access(robots_hash, "OAI-SearchBot", "/docs/a").unwrap();
    assert!(!hash_hit.allowed);
    assert_eq!(hash_hit.matched_line, Some(2));
    assert!(hash_other.allowed);

    // 3) Encoded slash `%2F` is NOT decoded to path separator `/`
    let robots_slash = "User-agent: *\nDisallow: /a/b$\n";
    let encoded_slash = evaluate_bot_access(robots_slash, "OAI-SearchBot", "/a%2Fb").unwrap();
    assert!(encoded_slash.allowed, "%2F must not match literal /");
}

#[test]
fn rfc9309_supports_cr_lf_and_crlf_line_endings_identically() {
    let lf = "User-agent: GPTBot\nDisallow: /docs/\n";
    let crlf = "User-agent: GPTBot\r\nDisallow: /docs/\r\n";
    let cr = "User-agent: GPTBot\rDisallow: /docs/\r";

    for (label, robots) in [("LF", lf), ("CRLF", crlf), ("CR", cr)] {
        let res = evaluate_bot_access(robots, "GPTBot", "/docs/install/").unwrap();
        assert!(!res.allowed, "{label} must disallow /docs/install/");
        assert_eq!(res.matched_line, Some(2), "{label} must report line 2");
        assert_eq!(res.matched_directive.as_deref(), Some("Disallow: /docs/"));
    }
}
