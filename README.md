# 의미들

Windows에서 어떤 앱에서든 텍스트를 선택하면 의미·정의·유의어를 팝업으로 보여주는 로컬 사전 앱.
국어사전 + 한↔한 동의어 + 한↔영 정의.

<p align="center">
  <img src="docs/assets/store-icon-300x300.png" alt="의미들 앱 아이콘" width="120">
</p>

<p align="center">
  <img src="docs/assets/popup-card-light-1.png" alt="밝은 모드 팝업 카드" width="49%">
  <img src="docs/assets/popup-card-dark-1.png" alt="어두운 모드 팝업 카드" width="49%">
</p>

## 다운로드

- [Microsoft Store](https://apps.microsoft.com/detail/9PM60VV8HRN3?hl=ko-kr&gl=KR&ocid=pdpshare) — 권장
- [GitHub Releases](https://github.com/CrowKing63/Uimideul/releases) — 포터블 ZIP + 설치 프로그램 (per-user)

기본 동작: 텍스트 선택 → `Ctrl+Alt+S` → 커서 위치에 의미 팝업 (트레이 좌클릭으로 설정 창). 긴 선택(공백 포함·다중 단어)은 무시된다 — 공백 없는 한 단어만 처리.

소스에서 빌드하려면 Windows 10/11 + Rust (MSVC 툴체인) 환경에서 `cargo build --release --bin 의미들` — exe 옆 `data/ko_core.db`가 필요하다(gitignored, `scripts/fetch-data.ps1`로 받음).

## 라이선스

[MIT](LICENSE). 사전 데이터(NIKL CC BY-SA 2.0 KR 포함 다중 소스)는 출처·라이선스 고지(`LICENSE-DATA.md`)를 함께 배포한다 — [안내](LICENSE-DATA.md).

## 아키텍처

```
[선택된 텍스트] → Ctrl+Alt+S → UIA TextPattern 선택 읽기 (MTA 워커)
    ↓
SQLite 로컬 조회 (ms 단위)
    ↓
설정 위치에 무경계선 항상-최상위 팝업 → 구조화 필드 렌더링
```

## 구조

```
├── src/
│   ├── real-app.rs      # 실 앱 — 트레이 + 핫키 + 설정/팝업/플로트버튼 자식 프로세스
│   ├── popup-card.rs    # 팝업 카드 렌더러 (샘플·실앱 공유)
│   ├── settings.rs      # 설정 창 — config.json(포터블) 로드/저장
│   ├── lookup.rs        # 사전 조회 라이브러리 (정확/폴백/복합어 분할)
│   ├── tokens.rs        # 디자인 토큰 (밝음/다크)
│   ├── float-button.rs  # 떠 있는 Explain 버튼 (--float-button 자식)
│   ├── mouse-hook.rs    # 전역 WH_MOUSE_LL 훅 (떠 있는 버튼 감지)
│   ├── clipboard-fallback.rs  # UIA 판독 실패 시 클립보드 읽기 폴백
│   ├── main.rs / settings-sample.rs  # 디자인 샘플
│   └── poc-ui.rs        # UIA PoC (구)
├── tools/               # 데이터 파이프라인 (병합·백필·조회 프로토타입·게이트)
├── scripts/             # fetch-data / package-portable / package-msix / 아이콘 생성
├── installer/           # Inno Setup 설치 프로그램
├── msix/                # MSIX 매니페스트 (Store 제출용)
├── docs/                # 조사·디자인 명세 문서
└── data/                # gitignore — ko_core.db (커밋 금지)
```
