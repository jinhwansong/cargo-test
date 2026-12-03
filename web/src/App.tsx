import { useEffect, useMemo, useState } from 'react';
import initWasm, {
  analyze_document,
  analyze_document_with_policy,
  library_version,
  list_rules,
} from './wasm/geo_wasm';
import { AUDIT_PRESETS } from './presets';
import type { CheckStatus, GeoReport, RuleMeta } from './types';

const STATUS_META: Record<
  CheckStatus,
  { label: string; color: string; bg: string }
> = {
  pass: { label: 'PASS', color: '#052e16', bg: '#34d399' },
  warn: { label: 'WARN', color: '#451a03', bg: '#fbbf24' },
  fail: { label: 'FAIL', color: '#450a0a', bg: '#f87171' },
  skip: { label: 'SKIP', color: '#cbd5e1', bg: '#334155' },
};

export default function App() {
  const [wasmReady, setWasmReady] = useState(false);
  const [wasmVersion, setWasmVersion] = useState('');
  const [initError, setInitError] = useState<string | null>(null);

  const [rules, setRules] = useState<RuleMeta[]>([]);
  const [disabledRules, setDisabledRules] = useState<string[]>([]);

  const [activePresetId, setActivePresetId] = useState<string>(AUDIT_PRESETS[0].id);
  const [url, setUrl] = useState<string>(AUDIT_PRESETS[0].url);
  const [html, setHtml] = useState<string>(AUDIT_PRESETS[0].html);
  const [robotsTxt, setRobotsTxt] = useState<string>(AUDIT_PRESETS[0].robotsTxt);
  const [llmsTxt, setLlmsTxt] = useState<string>(AUDIT_PRESETS[0].llmsTxt);
  const [policyJson, setPolicyJson] = useState<string>('');

  const [inputTab, setInputTab] = useState<'html' | 'robots' | 'llms' | 'policy'>('html');
  const [outputTab, setOutputTab] = useState<'checklist' | 'json'>('checklist');
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let cancelled = false;
    initWasm()
      .then(() => {
        if (cancelled) return;
        setWasmVersion(library_version());
        setRules(list_rules() as RuleMeta[]);
        (window as unknown as Record<string, unknown>).__geoWasm = {
          analyze_document,
          analyze_document_with_policy,
          list_rules,
          library_version,
        };
        setWasmReady(true);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setInitError(err instanceof Error ? err.message : String(err));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const auditResult = useMemo<{
    report: GeoReport | null;
    error: string | null;
    elapsedMs: number;
  }>(() => {
    if (!wasmReady) {
      return { report: null, error: null, elapsedMs: 0 };
    }
    const start = performance.now();
    try {
      const report = (
        policyJson.trim()
          ? analyze_document_with_policy(
              html,
              url.trim() ? url.trim() : undefined,
              robotsTxt,
              llmsTxt.trim() ? llmsTxt : undefined,
              policyJson,
              'geo.config.json',
              disabledRules.length > 0 ? disabledRules : undefined,
            )
          : analyze_document(
              html,
              url.trim() ? url.trim() : undefined,
              robotsTxt.trim() ? robotsTxt : undefined,
              llmsTxt.trim() ? llmsTxt : undefined,
              disabledRules.length > 0 ? disabledRules : undefined,
            )
      ) as GeoReport;
      return { report, error: null, elapsedMs: performance.now() - start };
    } catch (err: unknown) {
      return {
        report: null,
        error: typeof err === 'string' ? err : err instanceof Error ? err.message : String(err),
        elapsedMs: performance.now() - start,
      };
    }
  }, [wasmReady, html, url, robotsTxt, llmsTxt, policyJson, disabledRules]);

  const handleSelectPreset = (presetId: string) => {
    const preset = AUDIT_PRESETS.find((p) => p.id === presetId);
    if (!preset) return;
    setActivePresetId(preset.id);
    setUrl(preset.url);
    setHtml(preset.html);
    setRobotsTxt(preset.robotsTxt);
    setLlmsTxt(preset.llmsTxt);
  };

  const toggleRule = (ruleId: string) => {
    setDisabledRules((prev) =>
      prev.includes(ruleId) ? prev.filter((id) => id !== ruleId) : [...prev, ruleId],
    );
  };

  const handleCopyJson = async () => {
    if (!auditResult.report) return;
    await navigator.clipboard.writeText(JSON.stringify(auditResult.report, null, 2));
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  const report = auditResult.report;

  return (
    <div className="app-shell">
      <header className="top-bar">
        <div className="brand">
          <div className="brand-mark">GEO</div>
          <div>
            <h1>geo-lint — Technical Spec Linter</h1>
            <p>임의 점수 대신 공개 규격(RFC 9309 · JSON-LD · HTML · llmstxt.org) O/X 검증</p>
          </div>
        </div>

        <div className="status-pills">
          <span className="pill pill-rust">
            🦀 geo-core {wasmVersion ? `v${wasmVersion}` : 'loading...'} (Wasm)
          </span>
          {wasmReady && (
            <span className="pill pill-speed">⚡ {auditResult.elapsedMs.toFixed(2)} ms</span>
          )}
        </div>
      </header>

      {initError && (
        <div className="banner-error">WebAssembly 모듈 초기화 실패: {initError}</div>
      )}

      <main className="workspace-grid">
        {/* Left panel: Inputs */}
        <section className="panel input-panel">
          <div className="panel-header">
            <h2>입력 문서 &amp; 프리셋</h2>
            <div className="preset-group">
              {AUDIT_PRESETS.map((preset) => (
                <button
                  key={preset.id}
                  type="button"
                  className={`preset-btn ${activePresetId === preset.id ? 'active' : ''}`}
                  onClick={() => handleSelectPreset(preset.id)}
                >
                  <span>{preset.label}</span>
                  <small>{preset.badge}</small>
                </button>
              ))}
            </div>
          </div>

          <label className="field-label">
            <span>검사 대상 URL (경로에 따라 `robots.txt` Allow/Disallow 결과가 즉시 바뀝니다)</span>
            <input
              type="url"
              className="url-input"
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              placeholder="https://example.com/docs/geo"
            />
          </label>

          <div className="editor-tabs">
            <button
              type="button"
              className={`editor-tab ${inputTab === 'html' ? 'active' : ''}`}
              onClick={() => setInputTab('html')}
            >
              index.html <span className="tab-dot ok" />
            </button>
            <button
              type="button"
              className={`editor-tab ${inputTab === 'robots' ? 'active' : ''}`}
              onClick={() => setInputTab('robots')}
            >
              robots.txt{' '}
              <span className={`tab-dot ${robotsTxt.trim() ? 'ok' : 'off'}`} />
            </button>
            <button
              type="button"
              className={`editor-tab ${inputTab === 'llms' ? 'active' : ''}`}
              onClick={() => setInputTab('llms')}
            >
              llms.txt{' '}
              <span className={`tab-dot ${llmsTxt.trim() ? 'ok' : 'off'}`} />
            </button>
            <button
              type="button"
              className={`editor-tab ${inputTab === 'policy' ? 'active' : ''}`}
              onClick={() => setInputTab('policy')}
            >
              geo.config.json{' '}
              <span className={`tab-dot ${policyJson.trim() ? 'ok' : 'off'}`} />
            </button>
          </div>

          {inputTab === 'html' && (
            <textarea
              className="html-editor"
              value={html}
              spellCheck={false}
              onChange={(e) => {
                setActivePresetId('');
                setHtml(e.target.value);
              }}
              placeholder="<!doctype html>..."
            />
          )}

          {inputTab === 'robots' && (
            <textarea
              className="html-editor"
              value={robotsTxt}
              spellCheck={false}
              onChange={(e) => {
                setActivePresetId('');
                setRobotsTxt(e.target.value);
              }}
              placeholder={"User-agent: *\nAllow: /\n\n(비워 두면 robots-txt-ai-bots 검사는 SKIP 처리됩니다)"}
            />
          )}

          {inputTab === 'llms' && (
            <textarea
              className="html-editor"
              value={llmsTxt}
              spellCheck={false}
              onChange={(e) => {
                setActivePresetId('');
                setLlmsTxt(e.target.value);
              }}
              placeholder={"# Site Title\n\n> Summary...\n\n## Docs\n- [Guide](https://example.com/guide): Description\n\n(비워 두면 llms-txt-spec 검사는 SKIP 처리됩니다)"}
            />
          )}

          {inputTab === 'policy' && (
            <textarea
              className="html-editor"
              value={policyJson}
              spellCheck={false}
              onChange={(e) => setPolicyJson(e.target.value)}
              placeholder={'{\n  "baseUrl": "https://docs.example.com/",\n  "policies": [\n    { "path": "/docs/**", "bots": { "OAI-SearchBot": "allow", "GPTBot": "disallow" } }\n  ]\n}\n\n(입력하면 analyze_document_with_policy()가 호출됩니다)'}
            />
          )}

          {rules.length > 0 && (
            <div className="rules-toggle-box">
              <div className="rules-toggle-title">
                활성 규격 체크 ({rules.length - disabledRules.length}/{rules.length}) — Rust `list_rules()` 연동
              </div>
              <div className="rules-chips">
                {rules.map((rule) => {
                  const enabled = !disabledRules.includes(rule.id);
                  return (
                    <button
                      key={rule.id}
                      type="button"
                      className={`rule-chip ${enabled ? 'enabled' : 'disabled'}`}
                      onClick={() => toggleRule(rule.id)}
                      title={`${rule.spec_ref} — ${rule.description}`}
                    >
                      <span className="chip-dot" />
                      {rule.id}
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </section>

        {/* Right panel: Objective O/X Checklist */}
        <section className="panel report-panel">
          <div className="panel-header report-header">
            <h2>규격 기반 O/X 진단 결과</h2>
            <div className="tabs">
              <button
                type="button"
                className={`tab-btn ${outputTab === 'checklist' ? 'active' : ''}`}
                onClick={() => setOutputTab('checklist')}
              >
                O/X 체크리스트
              </button>
              <button
                type="button"
                className={`tab-btn ${outputTab === 'json' ? 'active' : ''}`}
                onClick={() => setOutputTab('json')}
              >
                Raw JSON
              </button>
            </div>
          </div>

          {!wasmReady ? (
            <div className="empty-state">WebAssembly 모듈을 불러오는 중...</div>
          ) : auditResult.error ? (
            <div className="empty-state error-text">분석 오류: {auditResult.error}</div>
          ) : report && outputTab === 'checklist' ? (
            <div className="report-body">
              {/* Objective O/X Summary Banner */}
              <div className="summary-hero">
                <div className="pass-ratio-box">
                  <div className="pass-ratio-num">
                    {report.summary.passed}
                    <span>/{report.summary.applicable}</span>
                  </div>
                  <div className="pass-ratio-label">
                    규격 통과 ({report.summary.pass_rate_percent}%)
                  </div>
                </div>

                <div className="hero-meta">
                  <div className="summary-counts four-col">
                    <div className="count-card pass">
                      <strong>{report.summary.passed}</strong>
                      <span>PASS</span>
                    </div>
                    <div className="count-card warn">
                      <strong>{report.summary.warnings}</strong>
                      <span>WARN</span>
                    </div>
                    <div className="count-card fail">
                      <strong>{report.summary.failed}</strong>
                      <span>FAIL</span>
                    </div>
                    <div className="count-card skip">
                      <strong>{report.summary.skipped}</strong>
                      <span>SKIP</span>
                    </div>
                  </div>

                  <div className="doc-facts-row">
                    <span>검사 경로: <code>{report.facts.checked_path}</code></span>
                    <span>원시 텍스트: <b>{report.facts.visible_char_count}자</b></span>
                    <span>
                      JSON-LD:{' '}
                      <b>
                        {report.facts.json_ld_types.length > 0
                          ? report.facts.json_ld_types.join(', ')
                          : '없음'}
                      </b>
                    </span>
                  </div>
                </div>
              </div>

              {/* Policy Checks (analyze_document_with_policy) */}
              {report.policy_checks && report.policy_checks.length > 0 && (
                <div className="bots-section">
                  <div className="section-title-row">
                    <h3>정책 비교 결과 (`analyze_document_with_policy`)</h3>
                    <code>{report.policy_checks.length} checks</code>
                  </div>
                  <div className="bots-grid">
                    {report.policy_checks.map((pc) => (
                      <div
                        key={`${pc.bot}-${pc.policy.index}`}
                        className={`bot-card ${pc.status === 'pass' ? 'allowed' : 'blocked'}`}
                      >
                        <div className="bot-top">
                          <strong>{pc.bot}</strong>
                          <span className={`bot-pill ${pc.status === 'pass' ? 'ok' : 'no'}`}>
                            {pc.status.toUpperCase()}
                          </span>
                        </div>
                        <div className="bot-sub">
                          expected={pc.expected} · actual={pc.actual}
                        </div>
                        <div className="bot-rule">
                          {pc.source.file}{pc.source.line ? `:${pc.source.line}` : ''} ·{' '}
                          <code>{pc.source.directive}</code> · policies[{pc.policy.index}]
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {/* AI Crawler Matrix (RFC 9309) */}
              {report.ai_bots.length > 0 && (
                <div className="bots-section">
                  <div className="section-title-row">
                    <h3>RFC 9309 AI 크롤러 접근 시뮬레이션</h3>
                    <code>path: {report.facts.checked_path}</code>
                  </div>
                  <div className="bots-grid">
                    {report.ai_bots.map((bot) => (
                      <div
                        key={bot.bot}
                        className={`bot-card ${bot.allowed ? 'allowed' : 'blocked'}`}
                      >
                        <div className="bot-top">
                          <strong>{bot.bot}</strong>
                          <span className={`bot-pill ${bot.allowed ? 'ok' : 'no'}`}>
                            {bot.allowed ? 'ALLOWED' : 'BLOCKED'}
                          </span>
                        </div>
                        <div className="bot-sub">
                          {bot.provider} · {bot.purpose}
                        </div>
                        <div className="bot-rule">
                          group: <code>{bot.matched_group}</code> · <code>{bot.matched_rule}</code>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {/* Check Cards */}
              <div className="rules-list">
                {report.checks.map((check) => {
                  const badge = STATUS_META[check.status];
                  return (
                    <article key={check.rule_id} className={`rule-card status-${check.status}`}>
                      <div className="rule-card-top">
                        <div className="rule-title-wrap">
                          <span
                            className="status-tag"
                            style={{ backgroundColor: badge.bg, color: badge.color }}
                          >
                            {badge.label}
                          </span>
                          <h3>{check.name}</h3>
                        </div>
                        <span className="spec-badge" title="검증 근거 규격">
                          {check.spec_ref}
                        </span>
                      </div>

                      <p className="rule-summary">{check.summary}</p>

                      {check.facts.length > 0 && (
                        <div className="evidence-row">
                          {check.facts.map((fact, idx) => (
                            <span key={idx} className="evidence-tag">
                              {fact}
                            </span>
                          ))}
                        </div>
                      )}

                      {check.fixes.length > 0 && (
                        <ul className="suggestion-list">
                          {check.fixes.map((fix, idx) => (
                            <li key={idx}>🔧 {fix}</li>
                          ))}
                        </ul>
                      )}
                    </article>
                  );
                })}
              </div>
            </div>
          ) : report && outputTab === 'json' ? (
            <div className="json-view">
              <div className="json-toolbar">
                <span>Rust `serde_wasm_bindgen` 직렬화 결과</span>
                <button type="button" className="copy-btn" onClick={handleCopyJson}>
                  {copied ? '복사됨 ✓' : 'JSON 복사'}
                </button>
              </div>
              <pre>{JSON.stringify(report, null, 2)}</pre>
            </div>
          ) : null}
        </section>
      </main>
    </div>
  );
}
