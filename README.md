# 의미들

Windows에서 어떤 앱에서든 텍스트를 선택하면 의미·정의·유의어를 팝업으로 보여주는 로컬 사전 앱 (국어사전 + 한영사전 + 동의어 — 한↔한 은 구현 범위, 영어 동의어는 미결정).

## 실행 방법

Windows 10/11 · Rust (MSVC 툴체인) 필요.

```
cargo build --release --bin 의미들
```

- `의미들.exe` — 실 앱 (트레이 아이콘 + 전역 단축키 `Ctrl+Alt+S` 캡처 → 팝업). `data/ko_core.db`가 exe 옆 `data/`에 있어야 사전 조회가 동작한다.
- `의미들-샘플.exe` — 팝업 디자인 샘플 (더미 데이터)
- `의미들-설정.exe` — 설정 창 프리뷰 샘플 (더미 데이터)

기본 동작:
- 텍스트 선택 → `Ctrl+Alt+S` → 커서 위치에 의미 팝업
- 트레이 좌클릭/우클릭 메뉴 → 설정 창 (단축키 재설정·테마·위치)

실제 사전 DB(`data/ko_core.db`)는 NIKL 공식 덤프 4종(표준국어대사전·우리말샘·한국어기초사전·우리말어휘역사)과 다국어 코퍼스를 병합해 만들어진다(`tools/merge_nikl_dumps.py`), krdict 덤프의 SenseRelation은 `tools/backfill_krdict_relations.py`로 백필한다. 구 krdict 단일 DB `ko_dict.db`는 `tools/distill_krdict.py`로 만들어지며(롤백용 보존). `data/`는 gitignored이며 CI는 `scripts/fetch-data.ps1`(`UIMIDEUL_DATA_URL` 환경 변수)로 받는다. NIKL 데이터는 CC BY-SA 2.0 KR로 배포되며 배포물에 출처·라이선스 고지(`LICENSE-DATA.md`)를 함께 넣는다.

## 릴리즈

릴리즈는 GitHub Release CI가 태그 `v*` push를 트리거로 수행한다 (`.github/workflows/release.yml`) — CI(`ci.yml`)는 main/PR마다 빌드를 확인한다.

1. 버전 bump: `Cargo.toml` `version`과 `src/settings.rs`의 `VERSION` 상수(`"의미들 vX.Y.Z"`)를 함께 갱신
2. 커밋 후 태그: `git tag vX.Y.Z`
3. `git push origin main && git push origin vX.Y.Z`
4. CI가 Release를 자동 생성 — 포터블 ZIP + 설치 프로그램(per-user)을 `dist/`에 빌드해 GitHub Release에 첨부

릴리즈 본문에는 사전 데이터(`data/ko_core.db`)의 출처·라이선스 안내가 포함된다.

릴리즈 페이지에는 포터블 ZIP + 설치 프로그램만 올라간다. MSIX 패키지는 **Release에 올리지 않고** Actions 워크플로 artifact로만 남아 Store 제출에만 쓴다 (서명되지 않은 상태, Microsoft가 제출 시 다시 서명). MSIX에는 사전 데이터(`data/ko_core.db`)가 함께 포함된다 (출처·라이선스 고지 포함).

## 라이선스

[MIT](LICENSE). 코드는 MIT이며, 사전 데이터(NIKL CC BY-SA 2.0 KR을 포함한 다중 소스 모음)는 출처·라이선스 고지(`LICENSE-DATA.md`)를 함께 배포한다 — [사전 데이터 라이선스 안내](LICENSE-DATA.md) 참조.

## 상태

- [x] 조사: 텍스트 선택 감지 방법 ([docs/research-text-detection.md](docs/research-text-detection.md))
- [x] 결정: 트리거 = 전용 단축키 (기본 `Ctrl+Alt+S`, 2026-11-25) — Orbital 커스텀 핫키 패턴 참고
- [x] 조사: 사전 데이터 소스 + 데이터 계층 아키텍처 ([docs/research-dictionary-sources.md](docs/research-dictionary-sources.md))
- [x] 조사: 유의어 데이터 실현 가능성 — 기존 소스로 구현 가능 ([docs/research-synonym-feasibility.md](docs/research-synonym-feasibility.md))
- [x] 결정: 기술 스택 = Rust + egui · UIA 직접 COM (`windows` 크레이트) (2026-11-25, 사용자 확인 — 직전 C# .NET 8 + WPF 결정을 대체)
- [x] 결정: 국어사전/한영사전 확장 (2026-11-28) — 한국어 전용 결정은 이 결정으로 갱신. 한↔한 동의어 구현 범위, 영어 동의어는 추후 단계
- [x] 결정: 팝업 카드 디자인 명세 ([docs/design-popup-card.md](docs/design-popup-card.md)) — 더미 데이터 샘플로 실 스택 검증 완료 (2026-11-25)
- [x] 결정: 포커스 비탈취 = `WS_EX_NOACTIVATE`, 닫기는 × 버튼만 (전역 마우스 훅 배제 — AV 마찰 우려) (2026-11-25)
- [x] 결정: 트레이 아이콘 + 설정 창 디자인 명세 ([docs/design-tray-settings.md](docs/design-tray-settings.md)) — 좌클릭=설정, 우클릭=메뉴(설정/종료); 설정 = 단축키 재설정·테마(시스템 따르기 기본)·자동 시작·글자 크기 100/125/150%·앱 종료 (2026-11-25)
- [x] 결정: 다크 모드 토큰 세트 (`UIMIDEUL_THEME=dark` 샘플 구현, 기본은 시스템 따르기 — [design-popup-card.md](docs/design-popup-card.md) §3) (2026-11-26)
- [x] 결정: 팝업 위치 — 설정 창에서 중앙/좌상/우상/좌하/우하 선택 (기본 중앙), 샘플은 UIMIDEUL_POSITION 환경변수로 시연 (2026-11-26)
- [x] 결정: 설정 창 레이아웃 상세 (항목 행 간격·컨트롤 스타일 — [docs/design-tray-settings.md](docs/design-tray-settings.md) §2) (2026-11-26)
- [x] 결정: 동의어 chip 클릭 → 사전 항목 내비게이션 — 인플레이스 내용 교체 + 뒤로가기 스택 + 단어 없음 상태 ([docs/design-tray-settings.md](docs/design-tray-settings.md) §3, 2026-11-25)
- [x] 실 NIKL 스키마 확정 — stdict/opendict/krdict 실측 매핑 ([docs/research-dictionary-sources.md](docs/research-dictionary-sources.md) §5.1) (2026-11-26)
- [x] 시드 생성 + 조회 프로토타입 (`tools/seed_dict.py` / `tools/lookup_dict.py` — stdict 표본 5,000개 표본 + opendict 5만 항목 + krdict 5,288 항목, 유의어 데이터 확장) (2026-11-26)
- [x] 형태소 분석기 비용 조사 + Phase 1 규칙 기반 폴백 구현 ([docs/research-morphological-analysis.md](docs/research-morphological-analysis.md)) (2026-11-26)
- [x] UIA PoC — 선택 텍스트 캡처 (Ctrl+Alt+S) + Ctrl+Alt+Q 종료 (src/poc-ui.rs, 2026-11-26). 제품 모니터 결정은 2026-11-27에 포커스 있는 모니터로 변경 (design-popup-card.md §7.4) — PoC는 선택 rect → `MonitorFromRect`를 구현한 상태
- [x] 동의어 없음 상태 레이아웃 — 섹션 전체 생략 ([docs/design-popup-card.md](docs/design-popup-card.md) §5.1) (2026-11-26)
- [x] 긴 선택 정책 — 무시 (2026-11-28) — 트림 후 공백이 남거나 빈 선택이면 조회·팝업 생략 (공백없는 한 단어만 처리). 구현 2026-11-29 (`real-app.rs` capture_text 필터)
- [x] krdict 제어문자(0x08) 전처리 자동화 (2026-11-28) — `tools/seed_dict.py`가 temp 파일에 제어문자 치환 후 파싱 ('krdict/001.xml' 5,288/6,813/2,821 entries/senses/relations 재검증)
- [x] Phase 1 러스트 포팅 — 조사/어미 폴백 + 복합어 분할 후보 목록 (확정 2026-11-28) — 순수 로직 + DB 연동 전체 구현, 23 테스트 통과 (`cargo test --lib`). 복합어 후보 정렬: 글자 수 많은 순 → 같은 길이면 가나다순. MSVC 헤더 복구(→ v14.52 빌드 성공) 후 기본 피처로 정상 통과 (2026-11-28)
- [x] Phase 2 실앱 — UIA 선택 캡처 → 실 데이터 조회 → 공유 렌더러(`popup-card.rs`) + 다기능 팝업 (Ctrl+Alt+S/Q) — 실앱 구현 완료·사용자 확인 (2026-11-28). 샘플(`의미들-샘플`)은 얇은 진입점으로 교체. 이후 구현: 트레이 아이콘 + 설정 창(테마/위치/글자 크기/단축키/자동 시작) — 설정 창이 실앱 팝업 위치·테마·글자 크기를 반영하게 됨 (2026-11-28)
- [x] 트레이 아이콘 + 설정 창 — 좌클릭=설정, 우클릭=메뉴(설정/종료), PeekMessageW 폴링으로 클릭 처리, 멀티 윈도우 자식 프로세스 아키텍처 — 자식 가드 데드락 수정 (2026-11-28, main에 머지됨)
- [x] 안내 메시지 팝업 — 캡처 실패·팝업 spawn 실패 시 "왜 안 뜨는지"를 동일 카드 디자인 + 3초 자동 사라짐으로 안내 (design-popup-card.md §5.3, `--notice` 자식 프로세스) (2026-11-29, 사용자 확인 3초 자동 사라짐)
- [x] 조사: 앱 사전 DB 통합 — ko_core.db 이식 (전 수치 실측: 스키마 매핑·POS·관계 어휘·풍요도·번들 크기) ([docs/research-app-dictionary-integration.md](docs/research-app-dictionary-integration.md)) (2026-12-09) — 미결정 확정됨(아래 결정 줄)
- [x] 결정: ko_core.db 이식 — 번들 = 전체(zip 381 MB, 한영 확장 대비), 동의어 chip = 동의어+syn, ko_dict Phase 1 단일 전환(구 asset 롤백용 보존), krdict 관계 백필(32,791건) 포함 (2026-12-09, 사용자 확인 — [research-app-dictionary-integration.md](research-app-dictionary-integration.md) §7)
- [x] Phase 1 이식 구현 — lookup.rs ko_core 스키마 포팅(def_lang='ko' 필터·POS 정규화 맵·동의어+syn chip·'-N' 접미사 제거·extract 폐지) + real-app.rs DB 경로 + krdict 관계 백필(덤프 32,791건 중 25,235건 삽입) + 스크립트/CI/인스톨러 단일 전환 + lookup_dict.py ko_core 갱신 (2026-12-09, `cargo test --lib` 30건 통과)
- [x] 결정: 스터브 항목(한국어 어의 없음) 빈 카드 정책 → Phase 2 이관 (2026-12-09, 사용자 확인 — [design-popup-card.md §8.5](docs/design-popup-card.md) (ii)+(i) 채택: 폴백 강등 (전체 게이트) + 카드 내 안내, 2026-12-09 확정)
- [x] Phase 2 표시 확장 스펙 작성 — [design-popup-card.md §8](docs/design-popup-card.md) (다중 항목 렌더링·한자·로마자·역사 예문·관계 섹션·스터브 정책·POS 축약 — 전 항목 확정 (2026-12-09, 권장안 전면 채택))
- [x] Phase 2 구현 — §8 확정 항목 전 항목 (8.1 소스 권위 순서 + 어의 캡 / 8.2 한자·로마자 주석 / 8.3 번역 보조 줄 / 8.4 비슷한말 섹션 / 8.5 폴백 강등 + 카드 내 안내 / 8.6 한글 포함 pill 룰) — 커밋 + 사용자 시각 검증 (2026-12-09, `cargo test --lib` 39건 통과, 5모드 데모 스윕 패닉 0)
- [ ] 클립보드 폴백 — UIA 판독 실패 시 Ctrl+C 시뮬레이션 (한 단어 · 텍스트만 복원 · 시퀀스 가드 · 터미널 제외) — 구현 완료, 사용자 검증 대기 (2026-12-10, [research-text-detection.md §3.4](docs/research-text-detection.md))
- [x] 떠 있는 Explain 버튼 — 전역 WH_MOUSE_LL 훅 기반 떠 있는 버튼 (QMF 방식) — **구현 완료 — 수동 검증 통과 (2026-12-11)** — 기본 off (opt-in, 설정 창 토글) — 상세: [research-text-detection.md §4.5](docs/research-text-detection.md) + [design-popup-card.md §9](docs/design-popup-card.md)
- [x] 결정: 자동 시작 기능 제거 (2026-12-10, MS Store 제출 준비 — HKCU Run 키가 MSIX 패키지에서 차단되고 인앱 토글이 무의미해져 설정 행·토글·Run 키 코드·매니페스트 startupTask 확장까지 완전 제거, [design-tray-settings.md](docs/design-tray-settings.md) "노출하지 않는 것" 참조)

## 아키텍처 개요

```
[선택된 텍스트] → [전역 단축키 Ctrl+Alt+S] → UIA TextPattern 선택 읽기 (MTA 워커)
        ↓
SQLite 로컬 조회 (1차, ms 단위) ── 미스 ──▶ 웹 API 폴백 (선택적, 캐싱)
        ↓
설정 위치에 무경계선 항상-최상위 팝업 (네이티브 데스크톱 앱 — 모니터는 포커스 있는 모니터에서 결정, 위치는 설정 창 픽 — 자세한 구현은 명세 문서 참조)
→ 구조화 필드를 자기 레이아웃으로 렌더링
```

웹앱은 불가 (전역 단축키·항상-최상위 팝업·타 앱 선택 텍스트 읽기가 전부 OS 레벨 기능) — 네이티브 데스크톱 + 로컬 우선·웹 옵션.

## 구조

```
Uimideul/
├── README.md
├── Cargo.toml
├── build.rs                  # winresource — exe 아이콘 임베드 (src/assets/app.ico)
├── .cargo/
│   └── config.toml           # MSVC 정적 CRT rustflags (릴리즈 빌드 필수)
├── LICENSE                   # 앱 라이선스
├── LICENSE-DATA.md           # 데이터 라이선스 고지 (CC BY-SA 2.0 KR) — 릴리즈 본문이 인용
├── src/
│   ├── main.rs               # 팝업 카드 디자인 샘플 (얇은 진입점으로 교체됨)
│   ├── real-app.rs           # 실 앱 — 트레이 + 핫키 + 설정/팝업 자식 프로세스 (Multi-process)
│   ├── popup-card.rs         # 팝업 카드 렌더러 (샘플·실앱 공유)
│   ├── settings.rs           # 설정 창 — config.json(포터블) 로드/저장, 테마·위치·단축키
│   ├── lookup.rs             # 사전 조회 라이브러리 (정확/폴백/복합어 분할 + 카드 데이터 변환)
│   ├── tokens.rs             # 디자인 토큰 (밝음/다크)
│   ├── settings-sample.rs    # 설정 창 디자인 샘플
│   ├── assets/app.ico        # exe 아이콘 — build.rs가 winresource로 임베드
│   ├── assets/tray_icon.rs   # 트레이 아이콘 32px RGBA (gen_tray_icon.py 생성 — 직접 패치 금지)
│   └── poc-ui.rs             # UIA PoC — 선택 텍스트 캡처 검증용 (구 PoC, 구 코드)
├── data/                      # gitignore — 실 덤프·DB (커밋 금지)
│   └── ko_core.db            # 통합 사전 DB (1차 조회 소스 — NIKL 4사전 + 다국어 코퍼스)
├── tools/
│   ├── seed_dict.py          # 시드 생성 (stdict/opendict/krdict)
│   ├── distill_krdict.py     # krdict 공식 전체 덤프 → ko_dict.db 정제 (롤백용 구 DB)
│   ├── merge_nikl_dumps.py   # NIKL 공식 덤프 3종 + 다국어 코퍼스 → ko_core.db 병합
│   ├── backfill_krdict_relations.py # krdict 덤프 SenseRelation → ko_core relations 백필
│   ├── lookup_dict.py        # ko_core.db 조회 프로토타입
│   └── check_comments.py     # 주석 금지 게이트 (pre-commit 훅이 자동 실행)
├── scripts/
│   ├── gen_tray_icon.py      # 트레이 아이콘 RGBA 리터럴 생성기
│   ├── fetch-data.ps1        # CI 데이터 수집 — ko_core.db를 data/로 (UIMIDEUL_DATA_URL)
│   ├── package-portable.ps1  # 포터블 ZIP 스테이징 + 압축
│   └── package-msix.ps1      # MSIX 스테이징 + MakeAppx-pack
├── installer/
│   └── 의미들.iss             # Inno Setup 설치 프로그램 (CI는 /DAppVersion으로 버전 override)
├── msix/
│   ├── AppxManifest.xml      # MSIX 매니페스트 — Store 제출용 (Release 미첨부)
│   └── Assets/               # MSIX 로고 PNG
├── .github/
│   └── workflows/
│       ├── ci.yml            # main/PR — 빌드 + 테스트
│       └── release.yml       # 태그 v* — 릴리즈 (포터블 ZIP + Setup exe)
└── docs/
    ├── research-text-detection.md      # 텍스트 선택 감지 조사 문서
    ├── research-dictionary-sources.md  # 사전 데이터 소스 + 데이터 계층 조사 문서
    ├── research-synonym-feasibility.md # 유의어 데이터 실현 가능성 조사 문서
    ├── research-morphological-analysis.md # 형태소 분석기 비용 조사 + Phase 1 폴백 명세
    ├── design-popup-card.md            # 팝업 카드 디자인 명세 (확정 — §8 Phase 2 전 항목 구현 완료)
    ├── design-tray-settings.md         # 트레이·설정 창 디자인 명세 (확정)
    ├── research-bilingual-corpus.md    # 한↔한·한↔영 사전 코퍼스 정제 명세 (완료)
    ├── research-app-dictionary-integration.md # 앱 사전 DB 통합 조사 — ko_core.db 이식 (실측)
    └── assets/                         # 아이콘 컨셉 및 보드
```