export type Category =
  | 'crawlability'
  | 'structured_data'
  | 'ai_discovery'
  | 'metadata'
  | 'dom_structure';

export type Severity = 'info' | 'warning' | 'critical';
export type CheckStatus = 'pass' | 'warn' | 'fail' | 'skip';

export interface RuleMeta {
  id: string;
  name: string;
  spec_ref: string;
  description: string;
  category: Category;
  severity: Severity;
}

export interface AiBotStatus {
  bot: string;
  provider: string;
  purpose: string;
  allowed: boolean;
  matched_group: string;
  matched_rule: string;
}

export interface CheckResult {
  rule_id: string;
  name: string;
  spec_ref: string;
  description: string;
  category: Category;
  severity: Severity;
  status: CheckStatus;
  summary: string;
  facts: string[];
  fixes: string[];
}

export interface ChecklistSummary {
  passed: number;
  warnings: number;
  failed: number;
  skipped: number;
  applicable: number;
  pass_rate_percent: number;
}

export interface DocumentFacts {
  url: string | null;
  checked_path: string;
  title: string | null;
  lang: string | null;
  visible_char_count: number;
  visible_word_count: number;
  heading_count: number;
  json_ld_types: string[];
  has_robots_txt: boolean;
  has_llms_txt: boolean;
}

export interface PolicyCheckResult {
  ruleId: string;
  status: CheckStatus;
  url: string;
  path: string;
  bot: string;
  expected: 'allow' | 'disallow';
  actual: 'allow' | 'disallow';
  source: { file: string; line?: number; directive: string };
  policy: { file: string; index: number };
}

export interface GeoReport {
  summary: ChecklistSummary;
  facts: DocumentFacts;
  ai_bots: AiBotStatus[];
  checks: CheckResult[];
  policy_checks?: PolicyCheckResult[];
}
