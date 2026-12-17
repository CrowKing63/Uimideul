# 홈페이지 (GitHub Pages) 디자인 명세

- **방향·배치: 확정 (2026-12-17, 사용자 확인)** — 앱 UI 반영 미니멀 / `docs/` 루트 (CI 없음)
- 섹션 문구·시각 디테일: 초안 — 사이트 빌드 완료, 사용자 시각 검증 대기
- 2026-12-17 개정: 스크린샷 섹션 제거(히어로 스크린샷 쌍으로 충분 — 사용자 지시), 전체 문구 korean-humanizer 윤문
- 2026-12-17 크리틱 후속: 카드 그리드를 앱 카드 문법으로 재해석(헤드워드 행 + 스펙 칩 + 예문식 인용), eyebrow 제거(craft-floor 금지), muted 파생 토큰(WCAG AA), 모바일 nav 칩 행, 스크린샷 프레임 차별화, 다운로드 버전·용량 줄 추가
- 2026-12-17: 다운로드 버전·용량을 GitHub Releases API 런타임 fetch로 전환(사용자 지시) — 릴리즈 시 수동 갱신 불필요, API 실패 시 정적 폴백

## 1. 목적·범위

- `CrowKing63/Uimideul` 공개 저장소의 제품 홈페이지. 단일 페이지, 한국어 전용.
- GitHub Pages legacy 소스: `main` 브랜치의 `/docs` 폴더. 배포 URL: `https://crowking63.github.io/Uimideul/`
- CI 워크플로우 없음. `docs/`의 조사·디자인 문서 .md도 함께 서빙되나 이미 공개 저장소에 있어 추가 노출은 없다 (사용자 확인 2026-12-17).

## 2. 디자인 방향 (확정)

- **앱 UI 반영 미니멀** — 팝업 카드 디자인 토큰(`design-popup-card.md` §3, `src/tokens.rs`)을 사이트 토큰으로 그대로 이식. 밝음/어둠 테마 토글은 설정 창의 테마 세그먼트(밝음·어둠·시스템)를 반영.
- 에디토리얼 세리프 방향(AltKey 사이트 방식)은 배제 — 사용자가 앱 UI 반영을 선택.
- 브랜드 글리프(아이콘)는 인라인 SVG 스프라이트 + `currentColor`만 사용 — 테마 텍스트 색을 자동 따르므로 고대비·다크에서 깨지지 않는다 (raster PNG 금지). 앱 아이콘 자체는 PNG 참조 허용.

## 3. 페이지 구조

| 순서 | 섹션 | 내용 |
|---|---|---|
| 1 | 헤더 (sticky) | 앱 아이콘 + 의미들 / nav: 기능·사용 방법·라이선스·다운로드 / 테마 세그먼트 (밝음·어둠·시스템) |
| 2 | 히어로 | H1 + 리드 문단 + 다운로드 CTA 2개 + 스크린샷 쌍(밝음 `popup-card-light-1` 흰 프레임 · 어두운 `popup-card-dark-1` 다크 프레임 — 프레임 차별화로 시각 무게 균형) |
| 3 | 기능 (`#features`) | 6카드 그리드 — 앱 카드 문법 재해석: 헤드워드 행(제목+헤어라인) + 스펙 칩 행 + 본문, 1·6번 카드에만 예문식 인용 블록(라벤더 바). 카드: 로컬 사전 / 뜻풀이·예문·동의어 / 떠 있는 버튼 / 포커스를 빼앗지 않는 팝업 / 테마·위치·단축키 / PC 안에서만 처리 |
| 4 | 사용 방법 (`#how`) | 3단계(선택 → `Ctrl+Alt+S` → 확인) + 한 단어 정책 안내 블록(앱 예문 블록 스타일 재사용: 라벤더 좌측 바) |
| 5 | 데이터와 라이선스 (`#data`) | 비공식 개인 개발자 프로젝트 고지 + 데이터 출처(NIKL 포함 다중 소스) + LICENSE(MIT)·LICENSE-DATA.md 링크 |
| 6 | 다운로드 (`#download`) | CTA 재배치 + 팝업 카드 재노출(`popup-card-light-2`) + Windows 10/11·버전·용량 줄 — 버전·용량은 **GitHub Releases API 런타임 fetch**(`#release-info`, API 실패 시 HTML 정적 폴백 값 유지) |
| 7 | 푸터 | 브랜드 한 줄 + GitHub·Store·데이터 라이선스 링크 + © 2026 CrowKing63 |

## 4. 색상 토큰

앱 토큰(`design-popup-card.md` §3)에서 그대로 가져오고, 페이지 전용 2개만 파생:

| 변수 | 밝음 | 어둠 | 출처 |
|---|---|---|---|
| `--bg` (페이지 바닥) | `#F8F7FC` | `#14111C` | **파생** — 밝음: 바이올렛 기운 흰 바닥 / 어둠: 카드 배경 `#1E1A28`보다 깊게 해서 카드가 뜨게 |
| `--surface` (카드) | `#FFFFFF` | `#1E1A28` | 앱 카드 배경 |
| `--border` | `#E8E4F0` | `#3A3350` | 앱 카드 경계선 |
| `--hairline` | `#ECE8F4` | `#332D42` | 앱 HAIRLINE |
| `--text-primary` | `#17151F` | `#F2F0F7` | 앱 TEXT_PRIMARY |
| `--text-body` | `#26232E` | `#E3E0EB` | 앱 TEXT_MEANING |
| `--text-secondary` | `#5A5764` | `#A6A3B6` | 앱 TEXT_SECONDARY |
| `--text-muted` | `#6E6A7A` | `#8B8899` | **파생(diverge)** — 앱 TEXT_MUTED(`#928E9E`/`#7E7B8E`)는 웹 WCAG AA 미달(밝음 2.99:1·어두운 4.14:1, 카드 배경 기준). 사이트 전용 파생: 밝음 4.92:1·어두운 4.93:1. 앱 값은 앱 유지 |
| `--accent` | `#7C3AED` | `#C4B5FD` | 앱 ACCENT (밝음 violet-600 / 다크 라벤더) |
| `--accent-ink` (액센트 위 글씨) | `#FFFFFF` | `#1E1A28` | **파생** — 다크 액센트가 밝으므로 잉크는 카드 배경색 |
| `--accent-soft` (칩 배경) | `#F1EBFB` | `#2E2840` | 앱 CHIP_BG |
| `--example-bg` | `#F8F6FC` | `#262031` | 앱 EXAMPLE_BG |
| `--accent-bar` | `#C4B5FD` | `#C4B5FD` | 앱 예문 액센트 바 |
| `--hover-bg` | `#F0ECF8` | `#332D42` | 앱 × 호버 배경 |

## 5. 타이포그래피

- 본문·제목 모두 **Noto Sans KR** (Google Fonts CDN, 400·500·700, `display=swap`) + `"Malgun Gothic", "Segoe UI", system-ui` 폴백 — 앱이 system_fonts로 Noto Sans KR/맑은 고딕을 쓰는 것과 동일한 결.
- 본문 15–16px / line-height 1.7, `word-break: keep-all` (한글 단어 중간 줄바꿈 금지), 짧은 리드·제목 `text-wrap: balance`, 긴 단락 `text-wrap: pretty`.
- H1 `clamp(32px, 5vw, 48px)` 700, 자간 `-0.02em`. 섹션 H2 26–28px 700.

## 6. 테마 모델

- `<html data-theme="system|light|dark">` — CSS가 세 값 모두 처리: 밝음 블록은 `[data-theme="light"], [data-theme="system"]` 선택자 공유, 어둠 블록은 `[data-theme="dark"]` + `@media (prefers-color-scheme: dark)` 안의 `[data-theme="system"]`에 중복 정의 (JS 없이도 시스템 테마가 실시간 반영).
- 선택값은 localStorage 키 `uimideul-site-theme`에 저장. `<head>`의 인라인 부트스트랩 스크립트가 저장값을 즉시 반영해 깜빡임을 방지, `main.js`(defer)가 세그먼트 버튼·저장을 담당.
- JS 껐을 때: 기본 `data-theme="system"`이 CSS 미디어 쿼리로 동작.

## 7. 에셋

- 기존 에셋 상대경로 참조 (복사 없음): `assets/popup-card-{light,dark}-{1,2}.png`, `assets/store-icon-{150,300}.png`
- 신규: `docs/favicon.ico` (16·32px), `docs/apple-touch-icon.png` (180px) — `store-icon-300x300.png`에서 PIL 생성. **앱 아이콘 교체 시 두 파일도 함께 재생성.**
- og:image는 Pages 배포 후 절대 URL: `https://crowking63.github.io/Uimideul/assets/store-icon-300x300.png`

## 8. 문구 원칙

- 한국어 전용. 기술 용어(SQLite·Ctrl+Alt+S·NIKL 등)는 원어 유지.
- 실제 존재하는 기능만 서술 — 떠 있는 버튼 기본 off, 한 단어만 조회(공백 포함 선택 무시) 같은 제약도 그대로 공개.
- "PC 안에서만 처리" 주장 근거: `Cargo.toml`에 네트워크 의존성(reqwest·ureq류) 전무 — 조회는 로컬 SQLite뿐.
- DB 원시 카운트는 싣지 않는다 — `data/ko_core.db` 실측 소스 구성이 복잡(opendict·Wiktionary 계열·kengdic 등 17종 혼재)해서 단일 숫자로 요약하면 과장·오해 위험. README의 "NIKL 포함 다중 소스" 수준 표현이 안전선.

## 9. 게시 절차·품질 게이트

1. 사이트 변경은 사용자 시각 검증 전 커밋 금지 (기존 규칙).
2. 검증: 로컬 `python3 -m http.server 8765 --directory docs` + 브라우저 테마×섹션 스크린샷 + `python tools/check_comments.py` (html·css·js 주석 금지 게이트). impeccable 크리틱 스냅샷: `.impeccable/critique/2026-12-17T03-13-18Z__docs-index-html.md` (22/32, 2026-12-17).
3. 사용자 확인 → 커밋·푸시 → Pages 활성화:
   `gh api repos/CrowKing63/Uimideul/pages -X POST -f "source[branch]=main" -f "source[path]=/docs"`
   + 저장소 homepage 필드를 배포 URL로 설정.
4. 배포 후 `https://crowking63.github.io/Uimideul/` 실제 렌더 확인.

## 10. 미결정 · 다음 단계

1. **프라이버시 정책 페이지** — Store 제출 요건으로 필요한지 별도 확인 (이 페이지 범위 밖).
2. **README에 홈페이지 링크 추가** — Pages 개설 후 판단.
3. **서브페이지(피드백 등)** — 필요해지면 AltKey `feedback.html` 패턴으로 확장.