export interface AuditPreset {
  id: string;
  label: string;
  badge: string;
  url: string;
  html: string;
  robotsTxt: string;
  llmsTxt: string;
}

export const AUDIT_PRESETS: AuditPreset[] = [
  {
    id: 'spec-compliant',
    label: '규격 완벽 충족',
    badge: '8/8 PASS',
    url: 'https://example.com/docs/geo',
    html: `<!doctype html>
<html lang="ko">
  <head>
    <title>GEO 기술 규격 체크리스트</title>
    <meta name="description" content="RFC 9309, JSON-LD 1.1, llmstxt.org 기반 기술 점검 가이드" />
    <link rel="canonical" href="https://example.com/docs/geo" />
    <script type="application/ld+json">
      {
        "@context": "https://schema.org",
        "@type": "TechArticle",
        "headline": "GEO 기술 규격 체크리스트",
        "author": { "@type": "Organization", "name": "geo-lint" },
        "datePublished": "2026-03-01"
      }
    </script>
  </head>
  <body>
    <header>
      <nav><a href="/">홈</a> · <a href="/docs">문서</a></nav>
    </header>
    <main>
      <article>
        <h1>GEO 기술 규격 체크리스트</h1>
        <p>주관적인 종합 점수 대신 RFC 9309, Schema.org JSON-LD, HTML Living Standard, llmstxt.org 같은 공개 규격을 기준으로 통과(PASS)와 결함(FAIL)을 객관적으로 진단합니다.</p>
        <h2>원시 HTML과 AI 크롤러 접근성</h2>
        <p>서버 사이드 렌더링(SSR)으로 초기 HTML에 본문을 포함하면 JavaScript를 실행하지 않는 AI 크롤러도 페이지 내용을 안정적으로 수집할 수 있습니다.</p>
      </article>
    </main>
    <footer>© 2026 geo-lint</footer>
  </body>
</html>`,
    robotsTxt: `# RFC 9309 AI Crawler Policy
User-agent: *
Allow: /
Disallow: /admin/
`,
    llmsTxt: `# geo-lint

> 공개 기술 규격(RFC 9309, JSON-LD, llmstxt.org) 기반 Rust GEO Linter입니다.

## Documentation
- [GEO 기술 규격 체크리스트](https://example.com/docs/geo): O/X 기반 기술 점검 기준 안내
- [API 레퍼런스](https://example.com/docs/api): Rust 및 WebAssembly API 명세
`,
  },
  {
    id: 'selective-bots',
    label: 'AI 봇 선택 차단 + 경고',
    badge: '실무 흔한 케이스',
    url: 'https://myshop.dev/blog/release',
    html: `<!doctype html>
<html lang="ko">
  <head>
    <title>2026 제품 업데이트 안내</title>
    <link rel="canonical" href="https://myshop.dev/blog/release" />
    <script type="application/ld+json">
      {
        "@context": "https://schema.org",
        "@type": "Article",
        "headline": "2026 제품 업데이트 안내"
      }
    </script>
  </head>
  <body>
    <main>
      <h1>2026 제품 업데이트 안내</h1>
      <h3>H2 없이 H3로 건너뛴 소제목</h3>
      <p>이번 업데이트에서는 검색 인덱싱 파이프라인을 Rust로 재작성하여 처리 지연을 크게 줄였습니다. 학습용 크롤러는 차단하고 검색용 AI 봇만 선택 허용한 robots.txt 예시입니다.</p>
    </main>
  </body>
</html>`,
    robotsTxt: `# 검색 AI 봇은 허용, 학습용 크롤러(GPTBot, CCBot)는 차단
User-agent: *
Allow: /

User-agent: GPTBot
Disallow: /

User-agent: CCBot
Disallow: /

User-agent: OAI-SearchBot
Allow: /blog/
Disallow: /private/
`,
    llmsTxt: '',
  },
  {
    id: 'broken-spa',
    label: '결함 많은 SPA',
    badge: 'CRITICAL FAIL',
    url: 'https://spa-app.example.com/private/dashboard',
    html: `<!doctype html>
<html>
  <head>
    <meta name="robots" content="noindex, noai" />
    <link rel="canonical" href="/relative-path-error" />
    <script type="application/ld+json">
      { "@context": "https://schema.org", "@type": "Article", "broken": }
    </script>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>`,
    robotsTxt: `User-agent: *
Disallow: /private/
`,
    llmsTxt: `여기는 H1 제목도 없고 마크다운 링크도 없는 잘못된 llms.txt 입니다.`,
  },
];
