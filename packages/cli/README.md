# `crawl-policy-lint`

정적 HTML 사이트(`dist/`, Next.js `output: 'export'`의 `out/` 등)를 대상으로 **AI 크롤러 정책(`robots.txt` RFC 9309)과 기술 규격(JSON-LD, `llms.txt`, HTML 메타/랜드마크)**을 검사하는 Rust + WebAssembly 기반 Node.js CLI입니다.

- **설치 시 Rust 컴파일러 불필요**: Node.js용 `.wasm` 바이너리와 JS glue가 패키지에 함께 포함됩니다.
- **관측 범위**: 로컬 정적 HTML과 루트 `robots.txt` / `llms.txt`만 검사합니다. HTTP 헤더, CDN 차단, SSR/ISR 런타임 응답, AI 인용률은 범위 밖입니다.

## 빠른 시작 (`geo.config.json` + `package.json`)

프로젝트 루트에 최소 정책 파일 `geo.config.json`을 작성하세요.
*(하위 경로 배포 시 예: `baseUrl: "https://example.test/project/"`인 경우, 정책의 `path`도 공개 URL pathname인 `/project/docs/**` 기준으로 적습니다.)*

```json
{
  "baseUrl": "https://docs.example.com/",
  "policies": [
    { "path": "/docs/**", "bots": { "OAI-SearchBot": "allow", "GPTBot": "disallow" } },
    { "path": "/docs/drafts/**", "bots": { "OAI-SearchBot": "disallow" } }
  ]
}
```

CLI를 `devDependencies`로 설치하고 lockfile(`package-lock.json`)을 커밋해 버전을 고정하세요.

```json
{
  "devDependencies": {
    "crawl-policy-lint": "^0.1.0"
  },
  "scripts": {
    "geo:check": "crawl-policy-lint ./dist --config geo.config.json"
  }
}
```

### CI 실행 단계

```sh
npm ci
npm run build
npm run --silent geo:check -- --format json > geo-report.json
```

> `--silent`를 사용하면 npm의 스크립트 안내 문구가 `geo-report.json` 앞부분에 섞이는 것을 방지합니다.

## 종료 코드

- `0`: `FAIL` 없음 (`WARN` 및 선택 파일 `SKIP` 허용)
- `1`: 검사 정상 완료, 1건 이상의 `FAIL` 존재
- `2`: 입력/설정 오류, 잘못된 `baseUrl`, HTML 0개, 모르는 봇 이름, 또는 명시된 정책을 검증할 `robots.txt` 누락
