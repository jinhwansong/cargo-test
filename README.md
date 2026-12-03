# `geo-lint` — Specification-Based Technical GEO Linter & CLI

임의의 0~100 가중치 점수 대신 **공개 규격(RFC 9309, JSON-LD 1.1 / Schema.org, HTML Living Standard, `llmstxt.org`)과 프로젝트 정책(`geo.config.json`)**을 기준으로 검증하는 Rust + WebAssembly 린터 워크스페이스입니다.

## 아키텍처

```text
geo-lint/
├── crates/
│   ├── geo-core/        # 순수 Rust Sans-I/O 코어 (HTML/RFC 9309/정책 판정 소유)
│   └── geo-wasm/        # 단일 Wasm 크레이트 → 웹(--target web) & Node(--target nodejs) 이중 빌드
├── packages/
│   └── cli/             # Node.js CLI (`crawl-policy-lint`, Rust 설치 없이 npm tarball 실행)
├── web/                 # 기존 React + Vite 브라우저 데모
├── fixtures/            # Rust·Wasm·CLI 공용 테스트 fixture
└── scripts/             # Wasm 동등성·tarball 소비자 검증 스크립트
```

## 소비자 프로젝트 CI 적용 예시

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

```sh
npm ci
npm run build
npm run --silent geo:check -- --format json > geo-report.json
```

> **관측 범위 (v0.1)**: 로컬 정적 HTML(`dist/`, Next.js `output: 'export'`의 `out/`), 루트 `robots.txt`·`llms.txt`를 검사합니다. HTTP 응답 헤더, CDN 차단, SSR/ISR 런타임 응답, AI 인용률은 범위 밖입니다.

## 로컬 빌드 & 전체 검증

```bash
# 1. Rust 테스트 & Clippy
cargo test
cargo clippy --all-targets -- -D warnings

# 2. 이중 Wasm 빌드 (웹 + Node CLI)
cargo build --release --target wasm32-unknown-unknown -p geo-wasm
wasm-bindgen --target web --out-dir web/src/wasm target/wasm32-unknown-unknown/release/geo_wasm.wasm
wasm-bindgen --target nodejs --out-dir packages/cli/wasm target/wasm32-unknown-unknown/release/geo_wasm.wasm

# 3. 기존 Vite 웹 빌드 & 동등성 검증
npm --prefix web run build
node scripts/verify-wasm-parity.mjs

# 4. Node CLI 빌드·테스트 & 실제 npm pack tarball 소비자 검증
npm --prefix packages/cli run build
npm --prefix packages/cli test
node scripts/verify-tarball.mjs
```
