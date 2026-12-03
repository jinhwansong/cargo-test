use geo_core::{policy_path_matches, Category, DocumentInput, GeoAnalyzer, PolicyConfig, Severity};
use serde::Serialize;
use wasm_bindgen::prelude::*;

fn to_js_object<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    let serializer = serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true);
    value
        .serialize(&serializer)
        .map_err(|err| JsValue::from_str(&format!("failed to serialize value: {err}")))
}

/// Lightweight metadata describing a built-in specification-based rule.
#[derive(Debug, Serialize)]
pub struct RuleMeta {
    pub id: String,
    pub name: String,
    pub spec_ref: String,
    pub description: String,
    pub category: Category,
    pub severity: Severity,
}

/// Runs the specification-based Technical GEO Linter in WebAssembly (existing browser API).
#[wasm_bindgen]
pub fn analyze_document(
    html: &str,
    url: Option<String>,
    robots_txt: Option<String>,
    llms_txt: Option<String>,
    disabled_rules: Option<Vec<String>>,
) -> Result<JsValue, JsValue> {
    run_analysis(html, url, robots_txt, llms_txt, None, None, disabled_rules)
}

/// Runs technical GEO checks plus project crawl policy evaluation inside Rust/Wasm.
///
/// - `robots_txt`: `Some("")` represents an existing empty `robots.txt` (default-allow),
///   whereas `None`/`undefined` represents a missing file.
/// - `policy_json`: JSON string conforming to [`geo_core::PolicyConfig`].
/// - `policy_file`: Relative config filename reported in diagnostics (e.g. `"geo.config.json"`).
#[wasm_bindgen]
pub fn analyze_document_with_policy(
    html: &str,
    url: Option<String>,
    robots_txt: Option<String>,
    llms_txt: Option<String>,
    policy_json: Option<String>,
    policy_file: Option<String>,
    disabled_rules: Option<Vec<String>>,
) -> Result<JsValue, JsValue> {
    run_analysis(
        html,
        url,
        robots_txt,
        llms_txt,
        policy_json,
        policy_file,
        disabled_rules,
    )
}

/// Validates a `geo.config.json` string using Rust's [`PolicyConfig::from_json_str`].
///
/// Returns the validated canonicalized policy object on success, or throws a JS error on invalid
/// syntax, invalid path patterns, or unknown crawler names.
#[wasm_bindgen]
pub fn validate_policy(policy_json: &str) -> Result<JsValue, JsValue> {
    let cfg =
        PolicyConfig::from_json_str(policy_json).map_err(|err| JsValue::from_str(&err.to_string()))?;
    to_js_object(&cfg)
}

/// Returns metadata for all built-in specification checks in `geo-core`.
#[wasm_bindgen]
pub fn list_rules() -> Result<JsValue, JsValue> {
    let analyzer = GeoAnalyzer::default();
    let metas: Vec<RuleMeta> = analyzer
        .rules()
        .iter()
        .map(|rule| RuleMeta {
            id: rule.id().to_string(),
            name: rule.name().to_string(),
            spec_ref: rule.spec_ref().to_string(),
            description: rule.description().to_string(),
            category: rule.category(),
            severity: rule.severity(),
        })
        .collect();

    to_js_object(&metas)
}

/// Checks whether a pathname matches a v0.1 policy pattern (exact path or trailing `/**`).
#[wasm_bindgen]
pub fn matches_policy_path(pattern: &str, path: &str) -> bool {
    policy_path_matches(pattern, path)
}

/// Returns the crate version compiled into the WebAssembly module.
#[wasm_bindgen]
pub fn library_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn run_analysis(
    html: &str,
    url: Option<String>,
    robots_txt: Option<String>,
    llms_txt: Option<String>,
    policy_json: Option<String>,
    policy_file: Option<String>,
    disabled_rules: Option<Vec<String>>,
) -> Result<JsValue, JsValue> {
    let mut input = DocumentInput::from_html(html);
    if let Some(page_url) = url {
        input = input.with_url(page_url);
    }
    if let Some(robots) = robots_txt {
        input = input.with_robots_txt(robots);
    }
    if let Some(llms) = llms_txt {
        input = input.with_llms_txt(llms);
    }

    let mut analyzer = GeoAnalyzer::default();
    if let Some(disabled) = disabled_rules {
        for rule_id in disabled {
            analyzer = analyzer.without_rule(&rule_id);
        }
    }

    let report = if let Some(raw_policy) = policy_json {
        let cfg = PolicyConfig::from_json_str(&raw_policy)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        let file_label = policy_file.unwrap_or_else(|| "geo.config.json".to_string());
        analyzer
            .analyze_with_policy(&input, &cfg, &file_label)
            .map_err(|err| JsValue::from_str(&err.to_string()))?
    } else {
        analyzer
            .analyze(&input)
            .map_err(|err| JsValue::from_str(&err.to_string()))?
    };

    to_js_object(&report)
}
