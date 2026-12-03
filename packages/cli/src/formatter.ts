import type { CliJsonReport } from './runner.js';

/** Formats a [`CliJsonReport`] as concise human-readable CI output. */
export function formatHumanReport(report: CliJsonReport): string {
  const lines: string[] = [];

  for (const diag of report.diagnostics) {
    if (diag.ruleId === 'robots.policy-mismatch' && diag.bot && diag.expected && diag.actual) {
      const displayPath = diag.path ?? diag.url;
      lines.push(
        `FAIL  ${displayPath}  ${diag.bot}  expected=${diag.expected}  actual=${diag.actual}`,
      );
      if (diag.source) {
        const loc =
          diag.source.line !== undefined
            ? `${diag.source.file}:${diag.source.line}`
            : diag.source.file;
        lines.push(`      ${loc}  ${diag.source.directive}`);
      }
      if (diag.policy) {
        lines.push(`      policy: ${diag.policy.file}  policies[${diag.policy.index}]`);
      }
    } else {
      const loc = diag.file ?? diag.url;
      lines.push(`FAIL  ${loc}  [${diag.ruleId}]  ${diag.message ?? ''}`.trimEnd());
    }
  }

  for (const warn of report.warnings) {
    if (warn.ruleId === 'policy.unmatched-path' && warn.policy) {
      lines.push(
        `WARN  ${warn.path ?? warn.url}  ${warn.message ?? ''} (${warn.policy.file} policies[${warn.policy.index}])`,
      );
    }
  }

  const { pages, policyChecks, policyFailures, ruleFailures } = report.summary;
  const pageLabel = pages === 1 ? 'page' : 'pages';
  const checkLabel = policyChecks === 1 ? 'bot/path check' : 'bot/path checks';
  const failureLabel = policyFailures === 1 ? 'policy failure' : 'policy failures';

  if (policyFailures > 0 || ruleFailures > 0) {
    const parts = [`${pages} ${pageLabel}`];
    if (policyChecks > 0) {
      parts.push(`${policyChecks} ${checkLabel}`);
      parts.push(`${policyFailures} ${failureLabel}`);
    }
    if (ruleFailures > 0) {
      parts.push(`${ruleFailures} rule ${ruleFailures === 1 ? 'failure' : 'failures'}`);
    }
    lines.push(parts.join(' · '));
  } else if (policyChecks > 0) {
    lines.push(
      `PASS  ${pages} ${pageLabel} · ${policyChecks} ${checkLabel} · 0 policy failures`,
    );
  } else {
    lines.push(
      `PASS  ${pages} ${pageLabel} · 0 failures (policy checks skipped: no --config provided)`,
    );
  }

  return `${lines.join('\n')}\n`;
}

/** Formats a [`CliJsonReport`] as a single deterministic JSON document for stdout. */
export function formatJsonReport(report: CliJsonReport): string {
  return `${JSON.stringify(report, null, 2)}\n`;
}
