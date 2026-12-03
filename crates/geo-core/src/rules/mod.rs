mod canonical_meta;
mod heading_outline;
mod json_ld;
mod llms_txt;
mod meta_robots;
mod raw_html_text;
mod robots_txt;
mod semantic_landmarks;

pub use canonical_meta::CanonicalAndMetaRule;
pub use heading_outline::HeadingOutlineRule;
pub use json_ld::{extract_json_ld_types, JsonLdSpecRule};
pub use llms_txt::LlmsTxtSpecRule;
pub use meta_robots::MetaRobotsAiRule;
pub use raw_html_text::RawHtmlTextRule;
pub(crate) use robots_txt::normalize_robots_path;
pub use robots_txt::{
    canonical_bot_name, evaluate_bot_access, simulate_ai_bots, KnownAiBot, RobotsTxtAiBotsRule,
    KNOWN_AI_BOTS,
};
pub use semantic_landmarks::SemanticLandmarksRule;

use crate::rule::Rule;

/// Returns the default suite of 8 specification-based technical GEO checks.
pub fn default_rules() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(RawHtmlTextRule),
        Box::new(MetaRobotsAiRule),
        Box::new(RobotsTxtAiBotsRule),
        Box::new(JsonLdSpecRule),
        Box::new(LlmsTxtSpecRule),
        Box::new(CanonicalAndMetaRule),
        Box::new(SemanticLandmarksRule),
        Box::new(HeadingOutlineRule),
    ]
}
