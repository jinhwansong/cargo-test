/// Sans-I/O input bundle for technical GEO linting.
///
/// Pass the page's raw HTML along with optional `url`, `robots.txt`, and `llms.txt` contents.
/// Note that an **existing empty** `robots.txt` (`with_robots_txt("")`) is preserved as `Some("")`
/// (default-allow under RFC 9309) and is distinct from a **missing** file (`None`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentInput {
    html: String,
    url: Option<String>,
    robots_txt: Option<String>,
    llms_txt: Option<String>,
}

impl DocumentInput {
    /// Creates a new [`DocumentInput`] from raw HTML markup.
    pub fn from_html(html: impl Into<String>) -> Self {
        Self {
            html: html.into(),
            url: None,
            robots_txt: None,
            llms_txt: None,
        }
    }

    /// Attaches the page URL (used to resolve path rules in `robots.txt` and canonical checks).
    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        let trimmed = url.into().trim().to_string();
        if !trimmed.is_empty() {
            self.url = Some(trimmed);
        }
        self
    }

    /// Attaches the site's `robots.txt` contents for RFC 9309 AI crawler simulation.
    ///
    /// Passing an empty string preserves `Some("")` so an existing empty `robots.txt`
    /// is evaluated as default-allow rather than treated as missing.
    pub fn with_robots_txt(mut self, robots_txt: impl Into<String>) -> Self {
        self.robots_txt = Some(robots_txt.into());
        self
    }

    /// Attaches the site's `llms.txt` contents for `llmstxt.org` specification validation.
    pub fn with_llms_txt(mut self, llms_txt: impl Into<String>) -> Self {
        self.llms_txt = Some(llms_txt.into());
        self
    }

    pub fn html(&self) -> &str {
        &self.html
    }

    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    pub fn robots_txt(&self) -> Option<&str> {
        self.robots_txt.as_deref()
    }

    pub fn llms_txt(&self) -> Option<&str> {
        self.llms_txt.as_deref()
    }
}
