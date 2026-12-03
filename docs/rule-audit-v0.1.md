# v0.1 규칙 오탐 인벤토리 (PR 1 감사 기록)

| 규칙 ID | 현재(PR 1) `FAIL` 조건 | 의도적 변경 대상 (PR 2 / PR 3) |
| --- | --- | --- |
| `robots-txt-ai-bots` | 정책 없이 검색 봇 차단 시 `FAIL`/`WARN`; 빈 `robots.txt`를 `None`으로 버림 | **PR 2**: 관찰 사실만 기록(정책 없으면 차단으로 `FAIL` 금지), `Claude-SearchBot` 분리, RFC 9309 정밀화, 빈 파일=`Some("")` 기본 허용, 정책 불일치만 `robots.policy-mismatch`로 `FAIL` |
| `meta-robots-ai` | `noai` 및 벤더 미확인 봇 이름 메타 태그도 일괄 `FAIL` | **PR 2**: `noindex`/`none` 및 벤더 근거 확인 봇만 해석, 정책 미지정 시 관찰 보고, 미확인 토큰은 참고 정보로 분리 |
| `raw-html-text` | 빈 CSR 셸을 `FAIL` 처리 | **PR 3**: SSR 본문 포함 `#root`는 `PASS`, 빈 셸은 관찰 근거와 함께 `WARN` |
| `llms-txt-spec` | 링크 0개인 H1 한 줄 문서를 `FAIL` 처리 | **PR 3**: v2.1 기준 H1 한 줄 유효, 상대 링크 허용, 파일 미제공 `SKIP` |
| `canonical-and-meta` | 상대 canonical 경로를 `FAIL` 처리 | **PR 3**: `<base href>` + 문서 URL로 상대 canonical 해석, 절대 URL 권장은 `WARN`, 기준 URL 없으면 `SKIP` 사유 기록 |
| `json-ld-spec` | 깨진 JSON=`FAIL`, 필드 누락=`WARN` | **PR 3**: 기준 유지 + 배열/`@graph`/상위 `@context` 공유 정상 fixture 보강 |
| `semantic-landmarks` | `hidden` 포함 모든 `<main>` 중복을 `FAIL` | **PR 3**: `hidden`이 없는 `<main>` 중복만 `FAIL`, `<article>` 부재로 빌드 차단 금지 |
| `heading-outline` | 헤딩 0개·H1 0개를 `FAIL` 처리 | **PR 3**: 관행 위반(복수 H1·단계 건너뛰기·H1 부재)만으로 빌드 차단 금지 (`WARN`) |
