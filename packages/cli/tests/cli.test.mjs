import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import test from 'node:test';
import { filePathToPathname } from '../dist/scanner.js';

const CLI_BIN = resolve(import.meta.dirname, '../dist/cli.js');
const CLEAN_HTML = `<!doctype html>
<html lang="en">
  <head>
    <title>Docs Page</title>
    <meta name="description" content="Static documentation page." />
    <link rel="canonical" href="https://docs.example.com/docs/install/" />
  </head>
  <body>
    <main>
      <h1>Docs Page</h1>
      <p>Static HTML documentation content readable by non-JS crawlers without requiring hydration.</p>
    </main>
  </body>
</html>
`;

function runCli(args, cwd) {
  try {
    const stdout = execFileSync(process.execPath, [CLI_BIN, ...args], {
      cwd,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    return { exitCode: 0, stdout, stderr: '' };
  } catch (err) {
    return {
      exitCode: err.status ?? 2,
      stdout: err.stdout?.toString() ?? '',
      stderr: err.stderr?.toString() ?? '',
    };
  }
}

function makeTempWorkspace() {
  return mkdtempSync(join(tmpdir(), 'geo-cli-test-'));
}

test('filePathToPathname handles Windows separators, index.html, spaces, Korean, #, and literal %', () => {
  assert.equal(filePathToPathname('index.html'), '/');
  assert.equal(filePathToPathname('docs/install/index.html'), '/docs/install/');
  assert.equal(filePathToPathname('docs\\install\\index.html'), '/docs/install/');
  assert.equal(filePathToPathname('guide.html'), '/guide.html');
  assert.equal(filePathToPathname('docs/a#b.html'), '/docs/a%23b.html');
  assert.equal(filePathToPathname('a%2Fb.html'), '/a%252Fb.html');
  assert.equal(
    filePathToPathname('가이드 문서\\소개 페이지.html'),
    '/%EA%B0%80%EC%9D%B4%EB%93%9C%20%EB%AC%B8%EC%84%9C/%EC%86%8C%EA%B0%9C%20%ED%8E%98%EC%9D%B4%EC%A7%80.html',
  );
});

test('policy fixture fails on install OAI-SearchBot (exit 1) and passes after narrowing robots.txt (exit 0)', () => {
  const dir = makeTempWorkspace();
  try {
    mkdirSync(join(dir, 'dist', 'docs', 'install'), { recursive: true });
    mkdirSync(join(dir, 'dist', 'docs', 'drafts', 'note'), { recursive: true });
    writeFileSync(join(dir, 'dist', 'docs', 'install', 'index.html'), CLEAN_HTML);
    writeFileSync(join(dir, 'dist', 'docs', 'drafts', 'note', 'index.html'), CLEAN_HTML);
    writeFileSync(
      join(dir, 'dist', 'robots.txt'),
      'User-agent: OAI-SearchBot\nDisallow: /docs/\n\nUser-agent: GPTBot\nDisallow: /docs/\n',
    );
    writeFileSync(
      join(dir, 'geo.config.json'),
      JSON.stringify(
        {
          baseUrl: 'https://docs.example.com/',
          policies: [
            { path: '/docs/**', bots: { 'OAI-SearchBot': 'allow', GPTBot: 'disallow' } },
            { path: '/docs/drafts/**', bots: { 'OAI-SearchBot': 'disallow' } },
          ],
        },
        null,
        2,
      ),
    );

    // Human output (exit 1)
    const human = runCli(['./dist', '--config', 'geo.config.json'], dir);
    assert.equal(human.exitCode, 1);
    assert.equal(human.stderr, '');
    assert.match(human.stdout, /FAIL\s+\/docs\/install\/\s+OAI-SearchBot\s+expected=allow\s+actual=disallow/);
    assert.match(human.stdout, /robots\.txt:2\s+Disallow: \/docs\//);
    assert.match(human.stdout, /policy: geo\.config\.json\s+policies\[0\]/);
    assert.match(human.stdout, /2 pages · 4 bot\/path checks · 1 policy failure/);

    // JSON output (exit 1) & deterministic across repeated runs
    const json1 = runCli(['./dist', '--config', 'geo.config.json', '--format', 'json'], dir);
    const json2 = runCli(['./dist', '--config', 'geo.config.json', '--format', 'json'], dir);
    assert.equal(json1.exitCode, 1);
    assert.equal(json1.stderr, '');
    assert.equal(json1.stdout, json2.stdout);

    const parsed = JSON.parse(json1.stdout);
    assert.equal(parsed.schemaVersion, 1);
    assert.equal(parsed.summary.pages, 2);
    assert.equal(parsed.summary.policyChecks, 4);
    assert.equal(parsed.summary.policyFailures, 1);
    assert.equal(parsed.diagnostics.length, 1);
    assert.equal(parsed.diagnostics[0].ruleId, 'robots.policy-mismatch');
    assert.equal(parsed.diagnostics[0].url, 'https://docs.example.com/docs/install/');
    assert.equal(parsed.diagnostics[0].bot, 'OAI-SearchBot');
    assert.equal(parsed.diagnostics[0].source.line, 2);
    assert.equal(parsed.diagnostics[0].policy.index, 0);

    // Narrow robots.txt line 2 to `/docs/drafts/` -> exit 0, all 4 checks pass
    writeFileSync(
      join(dir, 'dist', 'robots.txt'),
      'User-agent: OAI-SearchBot\nDisallow: /docs/drafts/\n\nUser-agent: GPTBot\nDisallow: /docs/\n',
    );
    const fixed = runCli(['./dist', '--config', 'geo.config.json', '--format', 'json'], dir);
    assert.equal(fixed.exitCode, 0);
    const fixedJson = JSON.parse(fixed.stdout);
    assert.equal(fixedJson.summary.policyChecks, 4);
    assert.equal(fixedJson.summary.policyFailures, 0);
    assert.equal(fixedJson.diagnostics.length, 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('handles missing robots.txt (exit 2 with policy vs SKIP without policy) and empty robots.txt', () => {
  const dir = makeTempWorkspace();
  try {
    mkdirSync(join(dir, 'dist', 'docs'), { recursive: true });
    writeFileSync(join(dir, 'dist', 'docs', 'index.html'), CLEAN_HTML);
    writeFileSync(
      join(dir, 'geo.config.json'),
      JSON.stringify({
        baseUrl: 'https://docs.example.com/',
        policies: [{ path: '/docs/**', bots: { 'OAI-SearchBot': 'allow' } }],
      }),
    );

    // No config, no robots.txt -> SKIP, exit 0
    const noConfig = runCli(['./dist', '--format', 'json'], dir);
    assert.equal(noConfig.exitCode, 0);
    const noConfigJson = JSON.parse(noConfig.stdout);
    assert.equal(noConfigJson.summary.policyChecks, 0);

    // Explicit policy, missing robots.txt -> exit 2 with reason on stderr
    const missingRobots = runCli(['./dist', '--config', 'geo.config.json'], dir);
    assert.equal(missingRobots.exitCode, 2);
    assert.match(missingRobots.stderr, /no robots\.txt was found/i);

    // Existing empty robots.txt -> default allow -> OAI-SearchBot expected=allow passes (exit 0)
    writeFileSync(join(dir, 'dist', 'robots.txt'), '');
    const emptyRobots = runCli(['./dist', '--config', 'geo.config.json'], dir);
    assert.equal(emptyRobots.exitCode, 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('returns exit 2 for 0 HTML files or unknown bot name, and warns on unmatched policy path', () => {
  const dir = makeTempWorkspace();
  try {
    mkdirSync(join(dir, 'empty-dist'), { recursive: true });
    const zeroHtml = runCli(['./empty-dist'], dir);
    assert.equal(zeroHtml.exitCode, 2);
    assert.match(zeroHtml.stderr, /No HTML files found/);

    mkdirSync(join(dir, 'dist', '가이드 문서'), { recursive: true });
    writeFileSync(join(dir, 'dist', '가이드 문서', '소개 페이지.html'), CLEAN_HTML);
    writeFileSync(join(dir, 'dist', 'robots.txt'), 'User-agent: *\nAllow: /\n');

    writeFileSync(
      join(dir, 'bad-bot.json'),
      JSON.stringify({ policies: [{ path: '/**', bots: { UnknownCrawler: 'allow' } }] }),
    );
    const badBot = runCli(['./dist', '--config', 'bad-bot.json'], dir);
    assert.equal(badBot.exitCode, 2);
    assert.match(badBot.stderr, /unknown bot name/i);

    writeFileSync(
      join(dir, 'unmatched.json'),
      JSON.stringify({
        baseUrl: 'https://docs.example.com/',
        policies: [{ path: '/nonexistent/**', bots: { 'OAI-SearchBot': 'allow' } }],
      }),
    );
    const unmatched = runCli(['./dist', '--config', 'unmatched.json', '--format', 'json'], dir);
    assert.equal(unmatched.exitCode, 0);
    const parsed = JSON.parse(unmatched.stdout);
    assert.equal(parsed.summary.policyChecks, 0);
    assert.ok(parsed.warnings.some((w) => w.ruleId === 'policy.unmatched-path'));

    // Typo in config key (`polices` instead of `policies`) -> exit 2
    writeFileSync(
      join(dir, 'typo.json'),
      JSON.stringify({ polices: [{ path: '/**', bots: { 'OAI-SearchBot': 'allow' } }] }),
    );
    const typo = runCli(['./dist', '--config', 'typo.json'], dir);
    assert.equal(typo.exitCode, 2);
    assert.match(typo.stderr, /unknown field `polices`/i);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('handles Korean robots rule, a#b.html, 0-byte robots disallow, unreadable robots, and 0-byte llms.txt', () => {
  const dir = makeTempWorkspace();
  try {
    mkdirSync(join(dir, 'dist', '문서'), { recursive: true });
    mkdirSync(join(dir, 'dist', 'docs'), { recursive: true });
    writeFileSync(join(dir, 'dist', '문서', 'index.html'), CLEAN_HTML);
    writeFileSync(join(dir, 'dist', 'docs', 'a#b.html'), CLEAN_HTML);
    writeFileSync(
      join(dir, 'dist', 'robots.txt'),
      'User-agent: OAI-SearchBot\nDisallow: /문서/\nDisallow: /docs/a%23b.html$\n',
    );
    writeFileSync(
      join(dir, 'geo.config.json'),
      JSON.stringify({
        baseUrl: 'https://docs.example.com/',
        policies: [
          { path: '/문서/**', bots: { 'OAI-SearchBot': 'allow' } },
          { path: '/docs/a%23b.html', bots: { 'OAI-SearchBot': 'allow' } },
        ],
      }),
    );

    const res = runCli(['./dist', '--config', 'geo.config.json', '--format', 'json'], dir);
    assert.equal(res.exitCode, 1);
    const parsed = JSON.parse(res.stdout);
    assert.equal(parsed.summary.policyFailures, 2);
    const koDiag = parsed.diagnostics.find((d) => d.path === '/%EB%AC%B8%EC%84%9C/');
    const hashDiag = parsed.diagnostics.find((d) => d.path === '/docs/a%23b.html');
    assert.equal(koDiag.actual, 'disallow');
    assert.equal(koDiag.source.line, 2);
    assert.equal(hashDiag.actual, 'disallow');
    assert.equal(hashDiag.source.line, 3);

    // 0-byte robots.txt + disallow expectation -> FAIL (exit 1)
    writeFileSync(join(dir, 'dist', 'robots.txt'), '');
    writeFileSync(
      join(dir, 'disallow.json'),
      JSON.stringify({
        baseUrl: 'https://docs.example.com/',
        policies: [{ path: '/문서/**', bots: { 'OAI-SearchBot': 'disallow' } }],
      }),
    );
    const emptyDisallow = runCli(['./dist', '--config', 'disallow.json'], dir);
    assert.equal(emptyDisallow.exitCode, 1);

    // 0-byte llms.txt -> FAIL (exit 1), NOT SKIP
    writeFileSync(join(dir, 'dist', 'llms.txt'), '');
    const emptyLlms = runCli(['./dist', '--format', 'json'], dir);
    assert.equal(emptyLlms.exitCode, 1);
    const emptyLlmsJson = JSON.parse(emptyLlms.stdout);
    assert.ok(emptyLlmsJson.diagnostics.some((d) => d.ruleId === 'llms-txt-spec'));

    // Unreadable robots.txt (directory where file expected) -> exit 2 (not swallowed as absent)
    rmSync(join(dir, 'dist', 'robots.txt'));
    rmSync(join(dir, 'dist', 'llms.txt'));
    mkdirSync(join(dir, 'dist', 'robots.txt'));
    const unreadableRobots = runCli(['./dist'], dir);
    assert.equal(unreadableRobots.exitCode, 2);
    assert.match(unreadableRobots.stderr, /Expected robots\.txt to be a regular file/i);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('subpath baseUrl matches public pathname consistently, rejects invalid baseUrl, and handles CR/empty JSON-LD/duplicate canonical/human warnings', () => {
  const dir = makeTempWorkspace();
  try {
    mkdirSync(join(dir, 'dist', 'docs'), { recursive: true });
    writeFileSync(
      join(dir, 'dist', 'docs', 'index.html'),
      `<!doctype html>
<html lang="en">
  <head>
    <title>Subpath Docs</title>
    <meta name="description" content="Docs under subpath." />
    <meta name="robots" content="noindex" />
    <link rel="canonical" href="https://example.test/project/docs/" />
    <link rel="canonical" href="https://example.test/project/docs/" />
    <script type="application/ld+json">[]</script>
    <script type="application/ld+json">{"@context":"https://schema.org","@graph":[]}</script>
  </head>
  <body><main><h1>Subpath Docs</h1><p>Static HTML content hosted under /project/ subpath for GitHub Pages.</p></main></body>
</html>`,
    );
    // Standalone CR (\r) line endings per RFC 9309 §2.2
    writeFileSync(
      join(dir, 'dist', 'robots.txt'),
      'User-agent: GPTBot\rDisallow: /project/docs/\r',
    );

    // 1) Invalid baseUrl "https://" -> exit 2
    writeFileSync(
      join(dir, 'bad-base.json'),
      JSON.stringify({
        baseUrl: 'https://',
        policies: [{ path: '/docs/**', bots: { GPTBot: 'allow' } }],
      }),
    );
    assert.equal(runCli(['./dist', '--config', 'bad-base.json'], dir).exitCode, 2);

    // 2) Policy `/docs/**` does NOT match `/project/docs/` -> exit 0, policyChecks 0, 1 unmatched warning, human output accurate
    writeFileSync(
      join(dir, 'wrong-prefix.json'),
      JSON.stringify({
        baseUrl: 'https://example.test/project/',
        policies: [{ path: '/docs/**', bots: { GPTBot: 'allow' } }],
      }),
    );
    const wrongPrefixJson = runCli(['./dist', '--config', 'wrong-prefix.json', '--format', 'json'], dir);
    assert.equal(wrongPrefixJson.exitCode, 0);
    const wp = JSON.parse(wrongPrefixJson.stdout);
    assert.equal(wp.summary.policyChecks, 0);
    assert.equal(wp.summary.ruleFailures, 0);
    assert.equal(
      wp.warnings.filter((w) => w.ruleId === 'policy.unmatched-path').length,
      1,
    );
    assert.ok(wp.warnings.some((w) => w.ruleId === 'meta-robots-ai'));
    assert.ok(wp.warnings.some((w) => w.ruleId === 'json-ld-spec'));
    assert.ok(wp.warnings.some((w) => w.ruleId === 'canonical-and-meta'));

    const wrongPrefixHuman = runCli(['./dist', '--config', 'wrong-prefix.json'], dir);
    assert.equal(wrongPrefixHuman.exitCode, 0);
    assert.doesNotMatch(wrongPrefixHuman.stdout, /no --config provided/);
    assert.match(wrongPrefixHuman.stdout, /0 bot\/path checks matched/);
    assert.match(wrongPrefixHuman.stdout, /--format json/);

    // 3) Policy `/project/docs/**` matches `/project/docs/` -> exit 1, 1 failure at line 2 (CR), 0 unmatched warnings
    writeFileSync(
      join(dir, 'right-prefix.json'),
      JSON.stringify({
        baseUrl: 'https://example.test/project/',
        policies: [{ path: '/project/docs/**', bots: { GPTBot: 'allow' } }],
      }),
    );
    const rightPrefix = runCli(['./dist', '--config', 'right-prefix.json', '--format', 'json'], dir);
    assert.equal(rightPrefix.exitCode, 1);
    const rp = JSON.parse(rightPrefix.stdout);
    assert.equal(rp.summary.policyChecks, 1);
    assert.equal(rp.summary.policyFailures, 1);
    assert.equal(
      rp.warnings.filter((w) => w.ruleId === 'policy.unmatched-path').length,
      0,
    );
    assert.equal(rp.diagnostics[0].source.line, 2);
    assert.equal(rp.diagnostics[0].source.directive, 'Disallow: /project/docs/');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('normalizes dot-segment baseUrl, accepts IDN host, normalizes canonicals, and rejects non-object @graph', () => {
  const dir = makeTempWorkspace();
  try {
    mkdirSync(join(dir, 'dist', 'docs'), { recursive: true });
    writeFileSync(
      join(dir, 'dist', 'docs', 'index.html'),
      `<!doctype html>
<html lang="en">
  <head>
    <title>Normalized</title>
    <meta name="description" content="desc" />
    <link rel="canonical" href="https://EXAMPLE.TEST:443/docs/" />
    <link rel="canonical" href="https://example.test/docs/" />
  </head>
  <body><main><h1>Normalized</h1><p>Static HTML content long enough for raw HTML visibility checks.</p></main></body>
</html>`,
    );
    writeFileSync(
      join(dir, 'dist', 'robots.txt'),
      'User-agent: GPTBot\nDisallow: /project/docs/\n',
    );

    // 1) Dot-segment baseUrl `https://example.test/project/v1/../` -> normalized `/project/docs/` -> exit 1, 1 failure, 0 unmatched
    writeFileSync(
      join(dir, 'dot-base.json'),
      JSON.stringify({
        baseUrl: 'https://example.test/project/v1/../',
        policies: [{ path: '/project/docs/**', bots: { GPTBot: 'allow' } }],
      }),
    );
    const dotRes = runCli(['./dist', '--config', 'dot-base.json', '--format', 'json'], dir);
    assert.equal(dotRes.exitCode, 1);
    const dotJson = JSON.parse(dotRes.stdout);
    assert.equal(dotJson.summary.policyChecks, 1);
    assert.equal(dotJson.summary.policyFailures, 1);
    assert.equal(dotJson.diagnostics[0].source.line, 2);
    assert.equal(dotJson.warnings.filter((w) => w.ruleId === 'policy.unmatched-path').length, 0);
    // Identical canonicals with uppercase host + :443 -> WARN (not FAIL)
    assert.equal(dotJson.summary.ruleFailures, 0);

    // 2) IDN baseUrl `https://도메인.example/project/` -> valid (NOT exit 2), evaluates policy -> exit 1
    writeFileSync(
      join(dir, 'idn-base.json'),
      JSON.stringify({
        baseUrl: 'https://도메인.example/project/',
        policies: [{ path: '/project/docs/**', bots: { GPTBot: 'allow' } }],
      }),
    );
    const idnRes = runCli(['./dist', '--config', 'idn-base.json', '--format', 'json'], dir);
    assert.equal(idnRes.exitCode, 1);
    assert.equal(JSON.parse(idnRes.stdout).summary.policyFailures, 1);

    // 3) `/a//b` vs `/a/b` -> FAIL (exit 1); `./guide` vs `guide` without base -> SKIP (exit 0); `@graph: [42]` -> FAIL (exit 1)
    writeFileSync(
      join(dir, 'dist', 'docs', 'index.html'),
      `<!doctype html><html lang="en"><head><title>T</title><meta name="description" content="d"/><link rel="canonical" href="/a//b"/><link rel="canonical" href="/a/b"/></head><body><main><h1>T</h1><p>Enough static visible text for raw HTML check.</p></main></body></html>`,
    );
    assert.equal(runCli(['./dist', '--config', 'dot-base.json'], dir).exitCode, 1);
    const emptySegNoPolicy = runCli(['./dist', '--format', 'json'], dir);
    // Without baseUrl, relative canonicals cannot be resolved -> SKIP (exit 0)
    assert.equal(emptySegNoPolicy.exitCode, 0);
    writeFileSync(
      join(dir, 'only-base.json'),
      JSON.stringify({ baseUrl: 'https://example.test/', policies: [] }),
    );
    assert.equal(runCli(['./dist', '--config', 'only-base.json'], dir).exitCode, 1);

    writeFileSync(
      join(dir, 'dist', 'docs', 'index.html'),
      `<!doctype html><html lang="en"><head><title>T</title><meta name="description" content="d"/><link rel="canonical" href="./guide"/><link rel="canonical" href="guide"/></head><body><main><h1>T</h1><p>Enough static visible text for raw HTML check.</p></main></body></html>`,
    );
    assert.equal(runCli(['./dist'], dir).exitCode, 0);

    writeFileSync(
      join(dir, 'dist', 'docs', 'index.html'),
      `<!doctype html><html lang="en"><head><title>T</title><meta name="description" content="d"/><script type="application/ld+json">{"@context":"https://schema.org","@type":"Thing","@graph":[42]}</script></head><body><main><h1>T</h1><p>Enough static visible text for raw HTML check.</p></main></body></html>`,
    );
    const badGraph = runCli(['./dist', '--format', 'json'], dir);
    assert.equal(badGraph.exitCode, 1);
    assert.ok(JSON.parse(badGraph.stdout).diagnostics.some((d) => d.ruleId === 'json-ld-spec'));

    // Top-level array wrapping invalid @graph: [42] -> FAIL (exit 1)
    writeFileSync(
      join(dir, 'dist', 'docs', 'index.html'),
      `<!doctype html><html lang="en"><head><title>T</title><meta name="description" content="d"/><script type="application/ld+json">[{"@context":"https://schema.org","@type":"Thing","@graph":[42]}]</script></head><body><main><h1>T</h1><p>Enough static visible text for raw HTML check.</p></main></body></html>`,
    );
    const badArrayGraph = runCli(['./dist', '--format', 'json'], dir);
    assert.equal(badArrayGraph.exitCode, 1);
    assert.ok(JSON.parse(badArrayGraph.stdout).diagnostics.some((d) => d.ruleId === 'json-ld-spec'));

    // Top-level array wrapping valid @graph node objects -> PASS (exit 0)
    writeFileSync(
      join(dir, 'dist', 'docs', 'index.html'),
      `<!doctype html><html lang="en"><head><title>T</title><meta name="description" content="d"/><script type="application/ld+json">[{"@context":"https://schema.org","@type":"Thing","@graph":[{"@type":"Thing"}]}]</script></head><body><main><h1>T</h1><p>Enough static visible text for raw HTML check.</p></main></body></html>`,
    );
    assert.equal(runCli(['./dist'], dir).exitCode, 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
