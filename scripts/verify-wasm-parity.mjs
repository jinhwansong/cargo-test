import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const root = resolve(import.meta.dirname, '..');
const wasmJsUrl = pathToFileURL(resolve(root, 'web/src/wasm/geo_wasm.js')).href;
const wasmBytes = readFileSync(resolve(root, 'web/src/wasm/geo_wasm_bg.wasm'));

const { initSync, analyze_document } = await import(wasmJsUrl);
initSync({ module: wasmBytes });

const cleanHtml = readFileSync(resolve(root, 'fixtures/baseline/clean-doc.html'), 'utf8');
const brokenHtml = readFileSync(resolve(root, 'fixtures/baseline/broken-spa.html'), 'utf8');
const robots = readFileSync(resolve(root, 'fixtures/baseline/robots-block-docs.txt'), 'utf8');
const llms = readFileSync(resolve(root, 'fixtures/baseline/llms-h1-only.txt'), 'utf8');

function statusMap(report) {
  return Object.fromEntries(report.checks.map((c) => [c.rule_id, c.status]));
}

const cleanReport = analyze_document(
  cleanHtml,
  'https://docs.example.com/docs/install/',
  robots,
  llms,
);
const brokenReport = analyze_document(brokenHtml, 'https://docs.example.com/app/');

const expectedClean = {
  'raw-html-text': 'pass',
  'meta-robots-ai': 'pass',
  'robots-txt-ai-bots': 'pass',
  'json-ld-spec': 'pass',
  'llms-txt-spec': 'pass',
  'canonical-and-meta': 'pass',
  'semantic-landmarks': 'pass',
  'heading-outline': 'pass',
};

const expectedBroken = {
  'raw-html-text': 'warn',
  'meta-robots-ai': 'warn',
  'robots-txt-ai-bots': 'skip',
  'json-ld-spec': 'fail',
  'llms-txt-spec': 'skip',
  'canonical-and-meta': 'warn',
  'semantic-landmarks': 'warn',
  'heading-outline': 'warn',
};

for (const [label, actual, expected] of [
  ['clean-doc', statusMap(cleanReport), expectedClean],
  ['broken-spa', statusMap(brokenReport), expectedBroken],
]) {
  for (const [rule, exp] of Object.entries(expected)) {
    if (actual[rule] !== exp) {
      console.error(`Parity mismatch in ${label} for ${rule}: actual=${actual[rule]} expected=${exp}`);
      process.exit(1);
    }
  }
}

console.log('Calibrated parity verified: Rust geo-core === web/src/wasm');
