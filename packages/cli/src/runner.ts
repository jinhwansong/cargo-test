import { existsSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { relative, resolve } from 'node:path';
import { scanStaticDirectory, toPosixPath } from './scanner.js';

export type DiagnosticStatus = 'PASS' | 'WARN' | 'FAIL' | 'SKIP';

export interface PolicySource {
  file: string;
  line?: number;
  directive: string;
}

export interface PolicyOrigin {
  file: string;
  index: number;
}

export interface CliDiagnostic {
  ruleId: string;
  status: DiagnosticStatus;
  url: string;
  file?: string;
  path?: string;
  bot?: string;
  expected?: 'allow' | 'disallow';
  actual?: 'allow' | 'disallow';
  message?: string;
  source?: PolicySource;
  policy?: PolicyOrigin;
}

export interface CliSummary {
  pages: number;
  policyChecks: number;
  policyFailures: number;
  ruleFailures: number;
  warnings: number;
  skipped: number;
  configProvided: boolean;
}

export interface CliJsonReport {
  schemaVersion: 1;
  summary: CliSummary;
  diagnostics: CliDiagnostic[];
  warnings: CliDiagnostic[];
}

export interface RunOptions {
  targetDir: string;
  configPath?: string;
  cwd?: string;
}

export interface RunOutcome {
  exitCode: 0 | 1 | 2;
  report?: CliJsonReport;
  errorMessage?: string;
}

interface WasmPolicyRule {
  path: string;
  bots: Record<string, 'allow' | 'disallow'>;
}

interface WasmPolicyConfig {
  baseUrl?: string | null;
  policies: WasmPolicyRule[];
}

interface WasmPolicyCheckResult {
  ruleId: string;
  status: 'pass' | 'warn' | 'fail' | 'skip';
  url: string;
  path: string;
  bot: string;
  expected: 'allow' | 'disallow';
  actual: 'allow' | 'disallow';
  source: PolicySource;
  policy: PolicyOrigin;
}

interface WasmCheckResult {
  rule_id: string;
  status: 'pass' | 'warn' | 'fail' | 'skip';
  summary: string;
  facts: string[];
  fixes: string[];
}

interface WasmReport {
  summary: {
    passed: number;
    warnings: number;
    failed: number;
    skipped: number;
  };
  checks: WasmCheckResult[];
  policy_checks?: WasmPolicyCheckResult[];
}

interface GeoWasmModule {
  analyze_document: (
    html: string,
    url?: string,
    robotsTxt?: string,
    llmsTxt?: string,
    disabledRules?: string[],
  ) => WasmReport;
  analyze_document_with_policy: (
    html: string,
    url?: string,
    robotsTxt?: string,
    llmsTxt?: string,
    policyJson?: string,
    policyFile?: string,
    disabledRules?: string[],
  ) => WasmReport;
  validate_policy: (policyJson: string) => WasmPolicyConfig;
  matches_policy_path: (pattern: string, path: string) => boolean;
  library_version: () => string;
}

let cachedWasm: GeoWasmModule | null = null;

/** Loads the Node.js Wasm target once per process and reuses it across every HTML page. */
export function loadWasm(): GeoWasmModule {
  if (!cachedWasm) {
    const require = createRequire(import.meta.url);
    cachedWasm = require('../wasm/geo_wasm.js') as GeoWasmModule;
  }
  return cachedWasm;
}

/** Runs the Technical GEO & crawl policy audit against a local static HTML directory. */
export function runAudit(options: RunOptions): RunOutcome {
  const cwd = options.cwd ?? process.cwd();
  const resolvedTarget = resolve(cwd, options.targetDir);

  let wasm: GeoWasmModule;
  try {
    wasm = loadWasm();
  } catch (err) {
    return {
      exitCode: 2,
      errorMessage: `Failed to load WebAssembly module: ${formatError(err)}`,
    };
  }

  let rawPolicyJson: string | undefined;
  let validatedPolicy: WasmPolicyConfig | undefined;
  let relativeConfigLabel: string | undefined;

  if (options.configPath) {
    const resolvedConfig = resolve(cwd, options.configPath);
    if (!existsSync(resolvedConfig)) {
      return {
        exitCode: 2,
        errorMessage: `Config file not found: ${options.configPath}`,
      };
    }
    try {
      rawPolicyJson = readFileSync(resolvedConfig, 'utf8');
    } catch (err) {
      return {
        exitCode: 2,
        errorMessage: `Unable to read config file ${options.configPath}: ${formatError(err)}`,
      };
    }

    try {
      validatedPolicy = wasm.validate_policy(rawPolicyJson);
    } catch (err) {
      return {
        exitCode: 2,
        errorMessage: `Invalid policy config (${options.configPath}): ${formatError(err)}`,
      };
    }

    relativeConfigLabel = toPosixPath(relative(cwd, resolvedConfig)) || toPosixPath(options.configPath);
  }

  let scan;
  try {
    scan = scanStaticDirectory(resolvedTarget, validatedPolicy?.baseUrl ?? undefined);
  } catch (err) {
    return {
      exitCode: 2,
      errorMessage: formatError(err),
    };
  }

  if (scan.pages.length === 0) {
    return {
      exitCode: 2,
      errorMessage: `No HTML files found in directory: ${options.targetDir}`,
    };
  }

  const hasExplicitBotPolicies =
    validatedPolicy?.policies.some((p) => Object.keys(p.bots).length > 0) ?? false;

  // Explicit policy expectations cannot be evaluated without a local robots.txt (exit 2).
  // An existing empty robots.txt (`""`) is valid and evaluated as default-allow.
  if (hasExplicitBotPolicies && scan.robotsTxt === undefined) {
    return {
      exitCode: 2,
      errorMessage: `Policy config (${relativeConfigLabel}) defines explicit bot expectations, but no robots.txt was found at ${toPosixPath(relative(cwd, resolve(resolvedTarget, 'robots.txt')))}. Local file absence is not assumed to be HTTP 404.`,
    };
  }

  const diagnostics: CliDiagnostic[] = [];
  const warningDiagnostics: CliDiagnostic[] = [];

  let policyChecksTotal = 0;
  let policyFailures = 0;
  let ruleFailures = 0;
  let totalSkipped = 0;

  const matchedPolicyIndices = new Set<number>();

  for (const page of scan.pages) {
    let html: string;
    try {
      html = readFileSync(page.absolutePath, 'utf8');
    } catch (err) {
      return {
        exitCode: 2,
        errorMessage: `Failed to read HTML file ${page.relativePath}: ${formatError(err)}`,
      };
    }

    if (validatedPolicy) {
      validatedPolicy.policies.forEach((rule, idx) => {
        if (wasm.matches_policy_path(rule.path, page.publicPathname)) {
          matchedPolicyIndices.add(idx);
        }
      });
    }

    let report: WasmReport;
    try {
      if (rawPolicyJson !== undefined) {
        report = wasm.analyze_document_with_policy(
          html,
          page.publicUrl,
          scan.robotsTxt,
          scan.llmsTxt,
          rawPolicyJson,
          relativeConfigLabel,
        );
      } else {
        report = wasm.analyze_document(
          html,
          page.publicUrl,
          scan.robotsTxt,
          scan.llmsTxt,
        );
      }
    } catch (err) {
      return {
        exitCode: 2,
        errorMessage: `Analysis error on ${page.relativePath}: ${formatError(err)}`,
      };
    }

    totalSkipped += report.summary.skipped;

    for (const pc of report.policy_checks ?? []) {
      policyChecksTotal += 1;
      if (pc.status === 'fail') {
        policyFailures += 1;
        diagnostics.push({
          ruleId: pc.ruleId,
          status: 'FAIL',
          url: pc.url,
          file: page.relativePath,
          path: pc.path,
          bot: pc.bot,
          expected: pc.expected,
          actual: pc.actual,
          source: pc.source,
          policy: pc.policy,
        });
      }
    }

    for (const check of report.checks) {
      if (check.status === 'fail') {
        ruleFailures += 1;
        diagnostics.push({
          ruleId: check.rule_id,
          status: 'FAIL',
          url: page.publicUrl,
          file: page.relativePath,
          path: page.publicPathname,
          message: check.summary,
        });
      } else if (check.status === 'warn') {
        warningDiagnostics.push({
          ruleId: check.rule_id,
          status: 'WARN',
          url: page.publicUrl,
          file: page.relativePath,
          path: page.publicPathname,
          message: check.summary,
        });
      }
    }
  }

  // Warn about any configured policy path that matched zero static HTML pages.
  if (validatedPolicy && relativeConfigLabel) {
    validatedPolicy.policies.forEach((rule, idx) => {
      if (!matchedPolicyIndices.has(idx)) {
        warningDiagnostics.push({
          ruleId: 'policy.unmatched-path',
          status: 'WARN',
          url: rule.path,
          path: rule.path,
          message: `Policy path "${rule.path}" did not match any HTML page in ${toPosixPath(options.targetDir)}.`,
          policy: { file: relativeConfigLabel, index: idx },
        });
      }
    });
  }

  // If no config was provided, record policy checks as skipped in summary count.
  if (!hasExplicitBotPolicies) {
    totalSkipped += 1;
  }

  const sortDiagnostics = (a: CliDiagnostic, b: CliDiagnostic): number =>
    a.url.localeCompare(b.url, 'en') ||
    a.ruleId.localeCompare(b.ruleId, 'en') ||
    (a.bot ?? '').localeCompare(b.bot ?? '', 'en') ||
    (a.file ?? '').localeCompare(b.file ?? '', 'en');

  diagnostics.sort(sortDiagnostics);
  warningDiagnostics.sort(sortDiagnostics);

  const finalReport: CliJsonReport = {
    schemaVersion: 1,
    summary: {
      pages: scan.pages.length,
      policyChecks: policyChecksTotal,
      policyFailures,
      ruleFailures,
      warnings: warningDiagnostics.length,
      skipped: totalSkipped,
      configProvided: Boolean(options.configPath),
    },
    diagnostics,
    warnings: warningDiagnostics,
  };

  const exitCode: 0 | 1 = policyFailures > 0 || ruleFailures > 0 ? 1 : 0;
  return { exitCode, report: finalReport };
}

function formatError(err: unknown): string {
  if (typeof err === 'string') return err;
  if (err instanceof Error) return err.message;
  return String(err);
}
