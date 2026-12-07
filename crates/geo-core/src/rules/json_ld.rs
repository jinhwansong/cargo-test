use serde_json::Value;

use crate::parser::ParsedDocument;
use crate::rule::{Category, CheckOutcome, Rule, Severity};

/// Validates `<script type="application/ld+json">` JSON syntax and partial JSON-LD / Schema.org structure.
///
/// Scope (v0.1): verifies valid JSON grammar, object/array root, valid local `@context` types
/// (string, object, null, or array thereof per JSON-LD 1.1 context processing), and recommended
/// Schema.org fields for common types. Does not perform full remote context expansion.
pub struct JsonLdSpecRule;

impl Rule for JsonLdSpecRule {
    fn id(&self) -> &'static str {
        "json-ld-spec"
    }

    fn name(&self) -> &'static str {
        "JSON-LD Syntax & Partial Schema.org Checks"
    }

    fn spec_ref(&self) -> &'static str {
        "JSON Syntax & Partial JSON-LD / Schema.org Checks"
    }

    fn description(&self) -> &'static str {
        "Parses application/ld+json blocks for valid JSON syntax, valid local @context types, @type presence, and recommended Schema.org fields (partial check, no remote context expansion)."
    }

    fn category(&self) -> Category {
        Category::StructuredData
    }

    fn severity(&self) -> Severity {
        Severity::Warning
    }

    fn check(&self, doc: &ParsedDocument) -> CheckOutcome {
        if doc.json_ld_blocks.is_empty() {
            return CheckOutcome::warn(
                "No <script type=\"application/ld+json\"> structured data blocks found.",
                vec!["JSON-LD blocks: 0".to_string()],
                vec![
                    "Add a JSON-LD block (e.g. Article, FAQPage, Product, or Organization) with \"@context\": \"https://schema.org\".".to_string(),
                ],
            );
        }

        let mut facts = vec![format!("JSON-LD blocks found: {}", doc.json_ld_blocks.len())];
        let mut hard_errors = Vec::new();
        let mut schema_warnings = Vec::new();
        let mut detected_types = Vec::new();

        for (idx, raw) in doc.json_ld_blocks.iter().enumerate() {
            let block_num = idx + 1;
            let parsed: Value = match serde_json::from_str(raw) {
                Ok(v) => v,
                Err(err) => {
                    hard_errors.push(format!("Block #{block_num} invalid JSON syntax: {err}"));
                    continue;
                }
            };

            if !is_valid_json_ld_root(&parsed) {
                hard_errors.push(format!(
                    "Block #{block_num} root must be a JSON object or an array of JSON objects (primitives such as numbers/strings are invalid JSON-LD)."
                ));
                continue;
            }

            if let Some(err) = validate_local_context(&parsed, block_num) {
                hard_errors.push(err);
                continue;
            }

            if let Some(err) = validate_graph_structure(&parsed, block_num) {
                hard_errors.push(err);
                continue;
            }

            let items = flatten_json_ld_nodes(&parsed);
            if items.is_empty() {
                // Per JSON-LD 1.1 §9, empty top-level arrays (`[]`) and empty `@graph` arrays are valid JSON-LD.
                schema_warnings.push(format!(
                    "Block #{block_num} is syntactically valid JSON-LD but contains 0 node objects."
                ));
                continue;
            }

            let root_has_schema_ctx = has_schema_org_context(&parsed);

            for obj in items {
                if let Some(err) = validate_local_context(obj, block_num) {
                    hard_errors.push(err);
                    continue;
                }

                let has_ctx = root_has_schema_ctx || has_schema_org_context(obj);
                if !has_ctx {
                    schema_warnings.push(format!(
                        "Block #{block_num} is missing a schema.org `@context`."
                    ));
                }

                let types = extract_node_types(obj);
                if types.is_empty() {
                    schema_warnings.push(format!("Block #{block_num} node is missing `@type`."));
                    continue;
                }

                for ty in &types {
                    if !detected_types.contains(ty) {
                        detected_types.push(ty.clone());
                    }
                    for missing in missing_recommended_fields(ty, obj) {
                        schema_warnings.push(format!(
                            "Block #{block_num} (`{ty}`) is missing recommended field `{missing}`."
                        ));
                    }
                }
            }
        }

        if !detected_types.is_empty() {
            facts.push(format!("Detected @type: {}", detected_types.join(", ")));
        }

        if !hard_errors.is_empty() {
            facts.extend(hard_errors);
            return CheckOutcome::fail(
                "One or more JSON-LD blocks failed JSON syntax or local JSON-LD grammar validation.",
                facts,
                vec![
                    "Ensure <script type=\"application/ld+json\"> contains a valid JSON object/array with a valid `@context` (string, object, null, or array thereof).".to_string(),
                ],
            );
        }

        if !schema_warnings.is_empty() {
            facts.extend(schema_warnings.clone());
            return CheckOutcome::warn(
                format!(
                    "JSON syntax passed, with {} partial Schema.org structure notice(s).",
                    schema_warnings.len()
                ),
                facts,
                vec![
                    "Populate the missing @context, @type, or recommended Schema.org fields for unambiguous entity extraction.".to_string(),
                ],
            );
        }

        CheckOutcome::pass(
            format!(
                "All {} JSON-LD block(s) passed JSON syntax and partial Schema.org structure checks.",
                doc.json_ld_blocks.len()
            ),
            facts,
        )
    }
}

/// Extracts unique `@type` names from all syntactically valid JSON-LD blocks.
pub fn extract_json_ld_types(blocks: &[String]) -> Vec<String> {
    let mut types = Vec::new();
    for raw in blocks {
        let Ok(parsed) = serde_json::from_str::<Value>(raw) else {
            continue;
        };
        if !is_valid_json_ld_root(&parsed) {
            continue;
        }
        for node in flatten_json_ld_nodes(&parsed) {
            for ty in extract_node_types(node) {
                if !types.contains(&ty) {
                    types.push(ty);
                }
            }
        }
    }
    types
}

fn is_valid_json_ld_root(value: &Value) -> bool {
    match value {
        Value::Object(_) => true,
        // Per JSON-LD 1.1 §9, an empty array `[]` is a valid JSON-LD document containing 0 nodes.
        Value::Array(arr) => arr.iter().all(|v| v.is_object()),
        _ => false,
    }
}

/// Per JSON-LD 1.1 context processing, a local `@context` value must be a string, object, null,
/// or an array whose elements are strings, objects, or null (numbers/booleans are invalid).
fn validate_local_context(value: &Value, block_num: usize) -> Option<String> {
    let ctx = value.get("@context")?;
    if is_valid_context_value(ctx) {
        None
    } else {
        Some(format!(
            "Block #{block_num} has an invalid local `@context` value (must be string, object, null, or array of those)."
        ))
    }
}

fn is_valid_context_value(ctx: &Value) -> bool {
    match ctx {
        Value::String(s) => !s.trim().is_empty(),
        Value::Object(_) | Value::Null => true,
        Value::Array(arr) => arr.iter().all(is_valid_context_item),
        Value::Bool(_) | Value::Number(_) => false,
    }
}

fn is_valid_context_item(item: &Value) -> bool {
    match item {
        Value::String(s) => !s.trim().is_empty(),
        Value::Object(_) | Value::Null => true,
        Value::Bool(_) | Value::Number(_) | Value::Array(_) => false,
    }
}

/// Recursively validates that every `@graph` member (whether on a root object, inside a
/// top-level JSON-LD array, or nested inside another `@graph`) is a node object or an array
/// containing strictly node objects (`@graph: []` is valid).
fn validate_graph_structure(value: &Value, block_num: usize) -> Option<String> {
    match value {
        Value::Array(arr) => {
            for item in arr {
                if let Some(err) = validate_graph_structure(item, block_num) {
                    return Some(err);
                }
            }
            None
        }
        Value::Object(map) => {
            let graph = map.get("@graph")?;
            match graph {
                Value::Object(_) => validate_graph_structure(graph, block_num),
                Value::Array(arr) => {
                    if !arr.iter().all(|v| v.is_object()) {
                        return Some(format!(
                            "Block #{block_num} `@graph` must be a node object or an array of node objects (found non-object element)."
                        ));
                    }
                    for item in arr {
                        if let Some(err) = validate_graph_structure(item, block_num) {
                            return Some(err);
                        }
                    }
                    None
                }
                _ => Some(format!(
                    "Block #{block_num} `@graph` must be a node object or an array of node objects."
                )),
            }
        }
        _ => None,
    }
}

fn flatten_json_ld_nodes(value: &Value) -> Vec<&Value> {
    match value {
        Value::Object(map) => match map.get("@graph") {
            Some(Value::Array(graph)) => graph.iter().filter(|v| v.is_object()).collect(),
            Some(node @ Value::Object(_)) => vec![node],
            _ => vec![value],
        },
        Value::Array(arr) => arr.iter().filter(|v| v.is_object()).collect(),
        _ => Vec::new(),
    }
}

fn has_schema_org_context(value: &Value) -> bool {
    let Some(ctx) = value.get("@context") else {
        return false;
    };
    match ctx {
        Value::String(s) => s.to_ascii_lowercase().contains("schema.org"),
        Value::Array(arr) => arr.iter().any(|item| {
            item.as_str()
                .map(|s| s.to_ascii_lowercase().contains("schema.org"))
                .unwrap_or(false)
        }),
        Value::Object(_) => true,
        _ => false,
    }
}

fn extract_node_types(node: &Value) -> Vec<String> {
    let Some(ty) = node.get("@type") else {
        return Vec::new();
    };
    match ty {
        Value::String(s) if !s.trim().is_empty() => vec![s.trim().to_string()],
        Value::Array(arr) => arr
            .iter()
            .filter_map(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

fn missing_recommended_fields(schema_type: &str, obj: &Value) -> Vec<&'static str> {
    let required: &[&str] = match schema_type {
        "Article" | "BlogPosting" | "NewsArticle" | "TechArticle" => {
            &["headline", "author", "datePublished"]
        }
        "FAQPage" => &["mainEntity"],
        "Product" => &["name", "description"],
        "Organization" | "Person" => &["name"],
        "WebPage" | "WebSite" => &["name", "url"],
        _ => &[],
    };

    required
        .iter()
        .copied()
        .filter(|field| match obj.get(*field) {
            None | Some(Value::Null) => true,
            Some(Value::String(s)) => s.trim().is_empty(),
            Some(Value::Array(a)) => a.is_empty(),
            _ => false,
        })
        .collect()
}
