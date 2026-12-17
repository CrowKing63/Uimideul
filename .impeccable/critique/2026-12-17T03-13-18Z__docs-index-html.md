---
target: design review pass (docs/index.html)
total_score: 22
max_score: 32
na_heuristics: 7,10
p0_count: 0
p1_count: 3
target_identity: "file:C:\\Users\\uitaek\\Uimideul\\docs\\index.html"
target_fingerprint: "sha256:05f21d9f35f1b6805d0bde56528ad3eb752db58729c7a66ba161ad826d17298f"
target_path: "C:\\Users\\uitaek\\Uimideul\\docs\\index.html"
timestamp: 2026-12-17T03-13-18Z
slug: docs-index-html
---
Method: dual-agent (A: sa-0-c9a5e537 · B: sa-0-0aea0f9a)

# 디자인 크리틱 — 의미들 랜딩 (docs/index.html)

브리프: 앱 UI 반영 미니멀 · Persuade 서피스 · 한국어 전용

## Design Health Score

| # | Heuristic | Score | Key Issue |
|---|-----------|-------|-----------|
| 1 | Visibility of System Status | 2 | 테마 토글은 aria-pressed 피드백 있으나 nav에 현재 섹션 표시(scroll-spy)가 없어 스크롤 위치감 부재 |
| 2 | Match System / Real World | 3 | 한국어 평어·앱 용어 정확("떠 있는 버튼", "Esc나 ×로"). 사이트 내부 용어 일관 |
| 3 | User Control and Freedom | 3 | 테마 토글은 되돌리기 가능, 강제 인터랙션 없음 |
| 4 | Consistency and Standards | 3 | 토큰·버튼·필 문법 테마 간 일관. link-pill(radius 10)와 chip(999) 반경 혼용은 경미 |
| 5 | Error Prevention | 3 | 양식 없음. "한 단어만 조회" 제약을 사전 고지해 오해 방지 |
| 6 | Recognition Rather Than Recall | 3 | 단축키가 화면에 노출되나 히어로 리드는 단축키를 언급 안 해 Ctrl+Alt+S는 2단계에서 처음 등장 |
| 7 | Flexibility and Efficiency | n/a | Persuade 서피스 — 랜딩에 반복 작업자 없음 |
| 8 | Aesthetic and Minimalist Design | 3 | 절제된 팔레트·여백. 다만 6카드+3스텝 카드 반복으로 페이지가 길어지고, 디텍터가 slop 신호 3건(side-tab, hairline+shadow ×2) 플래그 |
| 9 | Error Recovery | 2 | 랜딩 특성상 오류 상태 적으나 다운로드 실패 시 대체 경로 안내(용량·버전) 부족 |
| 10 | Help and Documentation | n/a | 랜딩 범위 밖. 라이선스 링크는 존재 |
| **Total** | | **22/32** | **Acceptable (68.75% — Good 경계 바로 아래)** |

## Design Specificity Verdict

**Start here.**

**LLM assessment (A)**: 부분적 rooted. 색 토큰·테마 모델·예문 블록 문법은 앱에 실제로 rooted다 — 사이트 팔레트가 design-popup-card.md §3 표와 값 단위로 일치하고, 테마 세그먼트(밝음·어둠·시스템)가 앱 설정 창을 미러링하며, 다크 배경 #14111C는 보라 기운 파생색(tinted near-black 티글 회피). 그러나 레이아웃 언어는 제너릭하다: 기능 6카드가 전형적 SaaS 카드 키트(동일 반경·보더, "아이콘→제목→본문" 반복 구조)이고, 히어로 공식(아이라인+H1+리드+이중 CTA+스크린샷 쌍)은 카테고리 관습 그대로다. 앱 카드의 시그니처 문법(품사 칩·헤어라인 구분·헤드워드 행)은 사이트에서 .how-note 한 곳에서만 등장 — 제품 시각 보이스가 히어로 스크린샷 "속"에 갇혀 있다. AI 기본형 체크리스트: SaaS 카드 키트 hit, 푸터 em-dash 라벨 패턴 잔재 티글. 단 대문자 eyebrow·"→"·모노 라벨·제너릭 fade-slide는 없음 — 티글 대부분은 의식적으로 회피.

**Deterministic scan (B)**: `impeccable detect` exit 2 — 룰 3종 / findings 5건. side-tab ×1(.how-note의 border-left 3px), low-contrast ×2(figcaption, 다크 #7E7B8E on #1E1A28 = 4.1:1 < 4.5:1), gpt-thin-border-wide-shadow advisory ×2(.shot 프레임 1px border + 30px shadow). 브라우저 오버레이(live-server 주입) 콘솔 findings 5건이 CLI와 룰·snippet·요소 단위로 완전 일치 — 교차 검증 통과.

**일치·불일치**:
- low-contrast는 실검출(오판 아님) — 다만 디텍터는 다크 4.1:1만 잡았고, A의 페르소나 패스(Riley)가 밝음 테마 --text-muted #928E9E on #F8F7FC = 2.99:1(더 심각)을 별도 적출. cta-note·푸터 등 동일 토큰 요소가 individual 플래그되지 않아 디텍터 under-report 경향.
- side-tab(.how-note)은 디텍터와 A의 긴장 지점: A는 "앱 예문 블록 문법 재사용"으로 평가(브리프 정합), 디텍터는 3px 좌측 accent bar를 생성 UI 신호로 플래그. 오판 분석도 "콜아웃 좌측 보더는 정통 편집 패턴이나 신호 자체는 실재" — 브리프상 유지가 합리적이지만 차별화 검토 가치 있음.
- hairline+wide-shadow(.shot ×2)는 오판 가능 — 스크린샷 프레임의 헤어라인 보더+소프트 섀도우 병용은 관례적이며 advisory seviety가 이를 반영. 수정 우선순위 낮음.

**Visual overlays**: 오버레이는 평가자 격리 세션에서 렌더링되어 findings 5건 확인. live-server(port 8400)는 종료됨. 사용자 미리보기(port 8765)는 영향 없음, 실행 유지 중(중지: 해당 터미널 세션 종료).

## Overall Impression

Works는 "진실됨"이다 — honest한 토큰 이식, honest한 카피, 절제. Doesn't work는 "정체성"이다 — 보라색만 바꾸면 아무 앱 랜딩과 구분 불가. 단일 최대 기회: 앱 카드의 시그니처 문법(칩·헤드워드 행·예문 블록)을 .how-note에서 카드 그리드·히어로 전체로 확장하는 것. 브리프 핵심인 "앱 UI 반영"을 실현하는 최단 경로다.其次는 다운로드 결정 직전의 신뢰 정보(무료·버전·용량) 결핍.

## What's Working

1. **토큰 충실도**: 사이트 팔레트가 앱 팝업 카드 §3 표와 값 단위로 일치하고, 테마 모델(밝음·어둠·시스템 + localStorage + JS-off 폴백)이 앱 설정을 미러링 — "앱 UI 반영" 브리프가 색장식이 아닌 구조 수준에서 실행됨.
2. **정직한 카피**: 한 단어 제한, 떠 있는 버튼 기본 off, 비공식 개인 프로젝트 같은 제약을 숨기지 않고 공개 — 과장 없는 신뢰 구축이 랜딩의 설득력과 일치.
3. **절제**: 등장 애니메이션·그라데이션 워시·"→" 크롬 없음, 다크는 보라 기운 파생색 — AI 티글 대부분을 의식적으로 회피.

## Priority Issues

**[P1] 기능 6카드 그리드가 제너릭 SaaS 카드 키트** (major)
- Why it matters: 보라색만 바꾸면 아무 앱 랜딩과 구분 불가 — 브리프 핵심인 "앱 UI 반영"이 히어로 스크린샷 내부에 갇힘.
- Fix: 카드를 앱 카드 문법으로 재해석 — 카드 상단을 헤드워드 행(제목+헤어라인)으로, 관련 항목을 칩 pill로, 예문식 인용을 라벤더 바 블록으로. 또는 6→4 카드 축약.
- Recommended command: /impeccable bolder

**[P1] 다운로드 고stakes 순간의 안심 정보 결핍** (major)
- Why it matters: Persuade 서피스에서 결정 직전 가장 큰 미해결 질문(가격)이 남으면 이탈로 직결. "무료"라는 문구가 페이지 어디에도 없음.
- Fix: CTA-row 아래 "무료 · Windows 10/11 · vX.Y" 한 줄 추가, 최종 CTA 근처에 팝업 카드 1장 재노출. ("무료" 명기 여부는 사용자 확인 필요)
- Recommended command: /impeccable clarify

**[P1] 밝음 테마 --text-muted 대비 2.99:1 — WCAG AA 미달** (major)
- Why it matters: #928E9E on #F8F7FC = 2.99:1로 cta-note·figcaption·푸터 카피라이트(12.5-13px) 전부 실패. 다크 4.1:1도 미달(디텍터 실측). 앱 토큰 충실성과 웹 가독성의 충돌.
- Fix: 사이트 전용 파생 muted(예: #6F6B7B 수준, 4.5:1+)를 도입하고 앱 토큰과의 의도적 diverge를 design-homepage.md에 기록.
- Recommended command: /impeccable audit

**[P2] ≤760px에서 nav 소멸 + 모바일 sticky CTA 없음** (minor)
- Why it matters: 모바일 유저는 히어로 이후 다운로드 복귀 수단이 스크롤뿐.
- Fix: nav를 압축 칩 행으로 유지, 또는 히어로 하단 고정 다운로드 바로 대체.
- Recommended command: /impeccable adapt

**[P3] 히어로 어두운 스크린샷이 흰 프레임 안에서 무게 급증** (polish)
- Why it matters: 밝음/어두운 비교 쌍이 대칭이 아니라 비대칭 시각 경험.
- Fix: 어두운 shot 프레임 표면을 다크 --surface(#1E1A28)로 렌더하거나 프레임 패딩·그림자 차별화.
- Recommended command: /impeccable polish

## Persona Red Flags

**Jordan (첫 방문자)**: CTA 클릭 전까지 "무료" 정보가 전혀 없음 — Store로 가야 확인할 수 있음. 히어로 오른쪽 스크린샷(어두운 테마)이 흰 프레임 안에서 거의 완전한 검정 블록으로 보여 쌍의 무게 불균형. "떠 있는 버튼" 카드가 "기본은 꺼져 있습니다"까지만 말하고 켜는 경로(설정 위치)는 다른 카드에 분산.

**Riley (스트레스 테스터)**: "조회는 SQLite라 ms 단위" — 근거 없는 정량 주장, 검증 불가. 페이지에 버전/체인지로그 링크 없음 — Releases로 가야 신뢰 확보. og:image가 300x300 아이콘 — 공유 미리보기에 제품魅力 없음. 본문 skip-link 없고 ≤760px에서 nav가 통째로 사라지고 대체 수 없음. 밝음 muted 대비 2.99:1 (AA 실패).

**Casey (모바일 산만 유저)**: ≤760px에서 .site-nav가 display:none — 햄버거도 스크롤 외 안내도 없어 섹션 이동 수단 소멸. ≤600px에서 hero-shots가 1열 스택 — 스크린샷 쌍의 비교 임팩트가 세로로 늘어짐. 모바일 sticky 다운로드 CTA 없음.

## Minor Observations

- .shot-grid 클래스가 CSS에 정의되어 있으나 HTML에서 미사용(사망 코드)
- 푸터 "의미들 — Windows 로컬 팝업 사전 앱"의 em-dash 라벨 패턴은 template chrome 티글 잔재
- 스텝 2번 카드 본문이 1줄, 1·3번이 2줄 — 카드 내 밀도 불균형으로 2번 하단이 빔
- steps가 ≤900px에서 1열 전환되나 번호 원형 마커가 세로 스택에서 순서 신호 역할을 못 함(연결선 부재)

## Questions to Consider

- 보라색을 거두면 이 페이지에서 "의미들"임을 알려주는 시각적 증거가 남는가 — 구조는 어느 앱에나 interchangeable해 보이는 지금, 아이덴티티는 색과 스크린샷 두 다리에만 서 있는 것 아닌가?
- 앱 카드에서 가장 개성 있는 순간은 라벤더 바 예문 블록인데, 왜 그 문법은 사이트에서 .how-note 한 번만 쓰고 카드·히어로에서는 침묵하는가 — 앱의 voice를 사이트 전체로 확장하면?
- 이 페이지는 끝까지 "무료"라고 말하지 않는다 — Store 사용자는 알지만 첫 방문자의 가장 큰 질문을 랜딩이 회피하는 것이 맞는가?
