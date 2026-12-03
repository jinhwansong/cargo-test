#!/usr/bin/env node
import { parseArgs } from 'node:util';
import { formatHumanReport, formatJsonReport } from './formatter.js';
import { loadWasm, runAudit } from './runner.js';

const USAGE = `Usage: crawl-policy-lint <html-dir> [options]

Options:
  --config <path>          Path to geo.config.json crawl policy file
  --format <human|json>    Output format on stdout (default: human)
  -v, --version            Print CLI & Rust Wasm core version
  -h, --help               Show this help message

Exit codes:
  0  No FAIL diagnostics (WARN and optional SKIP allowed)
  1  Audit completed with one or more FAIL diagnostics
  2  Invalid input/config, runtime error, or explicit policy cannot be evaluated
`;

function main(): void {
  let parsed;
  try {
    parsed = parseArgs({
      allowPositionals: true,
      options: {
        config: { type: 'string' },
        format: { type: 'string', default: 'human' },
        version: { type: 'boolean', short: 'v', default: false },
        help: { type: 'boolean', short: 'h', default: false },
      },
    });
  } catch (err) {
    process.stderr.write(`Error: ${err instanceof Error ? err.message : String(err)}\n\n${USAGE}`);
    process.exitCode = 2;
    return;
  }

  if (parsed.values.help) {
    process.stdout.write(USAGE);
    process.exitCode = 0;
    return;
  }

  if (parsed.values.version) {
    const wasm = loadWasm();
    process.stdout.write(`crawl-policy-lint v${wasm.library_version()}\n`);
    process.exitCode = 0;
    return;
  }

  const format = parsed.values.format;
  if (format !== 'human' && format !== 'json') {
    process.stderr.write(`Error: invalid --format "${format}". Expected "human" or "json".\n`);
    process.exitCode = 2;
    return;
  }

  if (parsed.positionals.length !== 1) {
    process.stderr.write(`Error: expected exactly one HTML directory argument.\n\n${USAGE}`);
    process.exitCode = 2;
    return;
  }

  const outcome = runAudit({
    targetDir: parsed.positionals[0],
    configPath: parsed.values.config,
  });

  if (outcome.exitCode === 2 || !outcome.report) {
    process.stderr.write(`Error: ${outcome.errorMessage ?? 'unknown execution error'}\n`);
    process.exitCode = 2;
    return;
  }

  if (format === 'json') {
    process.stdout.write(formatJsonReport(outcome.report));
  } else {
    process.stdout.write(formatHumanReport(outcome.report));
  }

  // Use process.exitCode (never abrupt process.exit) so large piped stdout drains cleanly.
  process.exitCode = outcome.exitCode;
}

main();
