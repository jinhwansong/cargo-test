use std::sync::OnceLock;

use scraper::{ElementRef, Html, Node, Selector};
use url::Url;

use crate::error::GeoError;
use crate::input::DocumentInput;

/// A heading extracted from the HTML document in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// Heading level from `1` (`<h1>`) to `6` (`<h6>`).
    pub level: u8,
    /// Normalized visible text inside the heading.
    pub text: String,
}

/// A `<meta name="..." content="...">` directive tag extracted from `<head>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaDirective {
    pub name: String,
    pub content: String,
}

/// Pre-parsed structural and technical facts extracted once from [`DocumentInput`].
#[derive(Debug, Clone)]
pub struct ParsedDocument {
    pub url: Option<String>,
    pub path: String,
    pub base_href: Option<String>,
    pub lang: Option<String>,
    pub title: Option<String>,
    pub meta_description: Option<String>,
    pub canonical_urls: Vec<String>,
    pub meta_directives: Vec<MetaDirective>,

    // Structural landmarks (HTML Living Standard)
    pub main_count: usize,
    pub visible_main_count: usize,
    pub article_count: usize,
    pub header_count: usize,
    pub nav_count: usize,
    pub footer_count: usize,
    pub section_count: usize,

    // Raw HTML / CSR signals
    pub script_count: usize,
    pub has_spa_root: bool,
    pub visible_char_count: usize,
    pub visible_word_count: usize,

    // Headings & JSON-LD raw blocks
    pub headings: Vec<Heading>,
    pub json_ld_blocks: Vec<String>,

    // Optional site-level files
    pub robots_txt: Option<String>,
    pub llms_txt: Option<String>,
}

struct Selectors {
    html: Selector,
    base: Selector,
    title: Selector,
    body: Selector,
    meta_desc: Selector,
    meta_named: Selector,
    canonical: Selector,
    main: Selector,
    article: Selector,
    header: Selector,
    nav: Selector,
    footer: Selector,
    section: Selector,
    div: Selector,
    script: Selector,
    headings: Selector,
    json_ld: Selector,
}

fn selectors() -> &'static Selectors {
    static SELECTORS: OnceLock<Selectors> = OnceLock::new();
    SELECTORS.get_or_init(|| Selectors {
        html: Selector::parse("html").expect("valid static selector"),
        base: Selector::parse("base[href]").expect("valid static selector"),
        title: Selector::parse("title").expect("valid static selector"),
        body: Selector::parse("body").expect("valid static selector"),
        meta_desc: Selector::parse(r#"meta[name="description"], meta[name="Description"]"#)
            .expect("valid static selector"),
        meta_named: Selector::parse("meta[name][content]").expect("valid static selector"),
        canonical: Selector::parse(r#"link[rel="canonical"]"#).expect("valid static selector"),
        main: Selector::parse("main").expect("valid static selector"),
        article: Selector::parse("article").expect("valid static selector"),
        header: Selector::parse("header").expect("valid static selector"),
        nav: Selector::parse("nav").expect("valid static selector"),
        footer: Selector::parse("footer").expect("valid static selector"),
        section: Selector::parse("section").expect("valid static selector"),
        div: Selector::parse("div").expect("valid static selector"),
        script: Selector::parse("script").expect("valid static selector"),
        headings: Selector::parse("h1, h2, h3, h4, h5, h6").expect("valid static selector"),
        json_ld: Selector::parse(r#"script[type="application/ld+json"]"#)
            .expect("valid static selector"),
    })
}

impl ParsedDocument {
    /// Parses a [`DocumentInput`] into a [`ParsedDocument`].
    pub fn parse(input: &DocumentInput) -> Result<Self, GeoError> {
        if input.html().trim().is_empty() {
            return Err(GeoError::EmptyInput);
        }

        let sel = selectors();
        let doc = Html::parse_document(input.html());

        let url = input.url().map(str::to_string);
        let path = url
            .as_deref()
            .map(extract_path)
            .unwrap_or_else(|| "/".to_string());

        let base_href = doc
            .select(&sel.base)
            .next()
            .and_then(|el| el.value().attr("href"))
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        let lang = doc
            .select(&sel.html)
            .next()
            .and_then(|el| el.value().attr("lang"))
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        let title = doc
            .select(&sel.title)
            .next()
            .map(visible_text)
            .filter(|t| !t.is_empty());

        let meta_description = doc
            .select(&sel.meta_desc)
            .next()
            .and_then(|el| el.value().attr("content"))
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        let canonical_urls = doc
            .select(&sel.canonical)
            .filter_map(|el| el.value().attr("href"))
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .collect();

        let meta_directives = doc
            .select(&sel.meta_named)
            .filter_map(|el| {
                let name = el.value().attr("name")?.trim().to_ascii_lowercase();
                let content = el.value().attr("content")?.trim().to_string();
                if name.is_empty() || content.is_empty() {
                    return None;
                }
                Some(MetaDirective { name, content })
            })
            .collect();

        let main_elements: Vec<ElementRef<'_>> = doc.select(&sel.main).collect();
        let main_count = main_elements.len();
        let visible_main_count = main_elements
            .iter()
            .filter(|el| el.value().attr("hidden").is_none())
            .count();

        let article_count = doc.select(&sel.article).count();
        let header_count = doc.select(&sel.header).count();
        let nav_count = doc.select(&sel.nav).count();
        let footer_count = doc.select(&sel.footer).count();
        let section_count = doc.select(&sel.section).count();

        let script_count = doc.select(&sel.script).count();
        let has_spa_root = doc.select(&sel.div).any(|el| {
            matches!(
                el.value().id(),
                Some("root" | "app" | "__next" | "__nuxt" | "svelte")
            )
        });

        let body_el = doc.select(&sel.body).next();
        let full_text = body_el
            .map(visible_text)
            .unwrap_or_else(|| visible_text(doc.root_element()));
        let visible_word_count = full_text.split_whitespace().count();
        let visible_char_count = full_text.chars().filter(|c| !c.is_whitespace()).count();

        let headings = doc
            .select(&sel.headings)
            .filter_map(|el| {
                let level = match el.value().name().to_ascii_lowercase().as_str() {
                    "h1" => 1,
                    "h2" => 2,
                    "h3" => 3,
                    "h4" => 4,
                    "h5" => 5,
                    "h6" => 6,
                    _ => return None,
                };
                Some(Heading {
                    level,
                    text: visible_text(el),
                })
            })
            .collect();

        let json_ld_blocks = doc
            .select(&sel.json_ld)
            .map(|el| el.text().collect::<String>().trim().to_string())
            .collect();

        Ok(Self {
            url,
            path,
            base_href,
            lang,
            title,
            meta_description,
            canonical_urls,
            meta_directives,
            main_count,
            visible_main_count,
            article_count,
            header_count,
            nav_count,
            footer_count,
            section_count,
            script_count,
            has_spa_root,
            visible_char_count,
            visible_word_count,
            headings,
            json_ld_blocks,
            robots_txt: input.robots_txt().map(str::to_string),
            llms_txt: input.llms_txt().map(str::to_string),
        })
    }
}

fn visible_text(el: ElementRef<'_>) -> String {
    let mut out = String::new();
    collect_visible_text(el, &mut out);
    out.trim().to_string()
}

fn collect_visible_text(el: ElementRef<'_>, out: &mut String) {
    for child in el.children() {
        match child.value() {
            Node::Text(text) => push_normalized_text(out, text),
            Node::Element(child_el) => {
                let name = child_el.name();
                if is_non_visible_tag(name) {
                    continue;
                }
                if let Some(child_ref) = ElementRef::wrap(child) {
                    let is_block = is_block_tag(name);
                    if is_block && !out.is_empty() && !out.ends_with(' ') {
                        out.push(' ');
                    }
                    collect_visible_text(child_ref, out);
                    if is_block && !out.is_empty() && !out.ends_with(' ') {
                        out.push(' ');
                    }
                }
            }
            _ => {}
        }
    }
}

fn push_normalized_text(out: &mut String, text: &str) {
    let mut prev_space = out.is_empty() || out.ends_with(' ');
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
}

fn is_non_visible_tag(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "script" | "style" | "noscript" | "template" | "svg" | "head"
    )
}

fn is_block_tag(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "p" | "div"
            | "section"
            | "article"
            | "main"
            | "header"
            | "footer"
            | "nav"
            | "aside"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "li"
            | "ul"
            | "ol"
            | "dl"
            | "dt"
            | "dd"
            | "table"
            | "tr"
            | "td"
            | "th"
            | "blockquote"
            | "pre"
            | "br"
            | "hr"
    )
}

fn extract_path(raw_url: &str) -> String {
    if let Ok(parsed) = Url::parse(raw_url) {
        return match parsed.query() {
            Some(q) => format!("{}?{q}", parsed.path()),
            None => parsed.path().to_string(),
        };
    }

    let without_scheme = raw_url
        .strip_prefix("https://")
        .or_else(|| raw_url.strip_prefix("http://"))
        .or_else(|| raw_url.strip_prefix("//"));

    let rest = match without_scheme {
        Some(after_scheme) => match after_scheme.find('/') {
            Some(idx) => &after_scheme[idx..],
            None => "/",
        },
        None => {
            if raw_url.starts_with('/') {
                raw_url
            } else {
                "/"
            }
        }
    };

    let path_only = rest.split('#').next().unwrap_or("/");
    if path_only.is_empty() {
        "/".to_string()
    } else {
        path_only.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_path_base_href_and_visible_main_count() {
        let html = r#"
            <html lang="ko">
              <head>
                <base href="https://docs.example.com/v2/" />
                <title>Test</title>
                <link rel="canonical" href="guide/" />
                <script type="application/ld+json">{"@type":"Article"}</script>
              </head>
              <body>
                <script>console.log("hidden");</script>
                <main><p>Visible content</p></main>
                <main hidden><p>Hidden tab</p></main>
              </body>
            </html>
        "#;
        let input = DocumentInput::from_html(html).with_url("https://example.com/blog/post?x=1#top");
        let doc = ParsedDocument::parse(&input).unwrap();
        assert_eq!(doc.path, "/blog/post?x=1");
        assert_eq!(doc.base_href.as_deref(), Some("https://docs.example.com/v2/"));
        assert_eq!(doc.main_count, 2);
        assert_eq!(doc.visible_main_count, 1);
    }
}
