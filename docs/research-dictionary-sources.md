# 사전 데이터 소스 조사 (로컬 소스 + 웹 API)

> **프로젝트**: 의미들 — 로컬 팝업 사전/유의어 앱
> **작성일**: 2026-11-25
> **상태**: 조사 완료 + 소스 선정·데이터 계층 아키텍처 결정 · 2026-11-25 한국어 전용 결정 (영어 범위 밖) · **2026-11-28 갱신**: 이 앱에서 국어사전+한영사전+한 동의어 확장. 시드 생성/조회 프로토타입 완료 (2026-11-26)
> **관련 문서**: [research-text-detection.md](research-text-detection.md) (텍스트 선택 캡처 — 별도 조사)

## 목차

1. [요약](#1-요약)
2. [로컬 사전 소스 — 한국어(국어 해석)](#2-로컬-사전-소스--한국어국어-해석)
3. [로컬 사전 소스 — 영어(한국어 해석)](#3-로컬-사전-소스--영어한국어-해석)
4. [웹 API 대안](#4-웹-api-대안)
5. [결과 재구성: 필드 단위 렌더링](#5-결과-재구성-필드-단위-렌더링)
6. [데이터 계층 아키텍처](#6-데이터-계층-아키텍처)
7. [라이선스·재배포 주의](#7-라이선스재배포-주의)
8. [참고 프로젝트](#8-참고-프로젝트)
9. [리스크](#9-리스크)
10. [다음 단계](#10-다음-단계)

---

## 1. 요약

결론 세 가지:

1. **로컬 사전 소스는 충분히 구할 수 있다** — 한국어(국어 해석)는 국립국어원 사전 + kowiktionary 덤프로 커버. 영어 소스는 2026-11-25 한국어 전용 결정으로 범위 밖 (§3 참고용).
2. **네이티브 데스크톱 앱이 정답이며 웹앱은 안 된다** — 핵심 기능(전역 단축키, 무경계선 항상-최상위 팝업, 다른 앱의 선택 텍스트 읽기)이 전부 OS 레벨 기능이라 웹앱으로 못 한다.
3. **결과 재구성은 가능하다** — 모든 소스가 구조화된 데이터(JSON/XML/JSONL)라 필드를 골라 자기 UI대로 렌더링하는 게 전제 조건이다.
4. **유의어 기능도 기존 소스로 구현 가능** — 국립국어원 3개 사전 전체 덤프에 전부 유의어 계열 어휘 관계(동의어/비슷한말/반대말)가 들어 있음. 신규 리소스 불필요 (2026-11-25 실덤프 검증, [research-synonym-feasibility.md](research-synonym-feasibility.md)).

```
[선택된 텍스트] → [전역 단축키 (Ctrl+Alt+S)] → SQLite 로컬 조회 (1차, ms 단위)
                                      └─ 미스 시 → 웹 API 폴백 (선택적)
→ 커서 좌표에 무경계선 항상-최상위 팝업 (네이티브 데스크톱)
→ 구조화 필드를 자기 레이아웃으로 렌더링
```

> **결정**: 로컬 우선 + 웹 폴백. 웹 연결은 필수 아님·옵션 — 앱은 오프라인에서도 완전 동작해야 한다.

---

## 2. 로컬 사전 소스 — 한국어(국어 해석)

| 소스 | 라이선스 | 접근 | 검증 상태 |
|---|---|---|---|
| 국립국어원 표준국어대사전 / 우리말샘 / 한국어기초사전 | CC-BY-SA 2.0 KR | 회원 가입 후 "전체 내려받기"로 JSON/XML ZIP (무료) | 공식 사이트 확인 (2026-11-25) |
| kowiktionary 덤프 (kaikki.org) | CC BY-SA (위키미디어) | **로그인 없이 무료** — `https://kaikki.org/dictionary/downloads/ko/ko-extract.jsonl.gz` (~27MB) | 2026-11-25 직접 다운로드·검증: 356,341개 항목 중 한국어 ~109,000개 + 뜻풀이 포함 |
| NIA 사전 | 공공 | 로그인 없이 엑셀 바로 다운로드 | 링크 확인 (2026-11-25) |

**재활용 파이프라인**: GitHub `spellcheck-ko/korean-dict-nikl` 저장소가 국어원 3개 사전 데이터를 내려받아 SQLite 등으로 변환하는 스크립트를 관리하고 있다 — 시드 데이터 생성 시 이 파이프라인을 그대로 재활용 가능.

---

## 3. 로컬 사전 소스 — 영어(한국어 해석)

> **범위 밖 (2026-11-25)**: 한국어 전용 결정으로 본 섹션은 참고용만.

**함정**: kowiktionary 덤프에 포함된 **영어 항목은 17,829개**(한국어 뜻풀이 포함 16,658개). "love" 정도는 되지만 실용 범위에는 부족하다.

보강 옵션:

- NIA 사전의 영한 섹션 또는 우리말샘 전체 다운로드(외래어 포함)를 병합 — 현실적 경로
- **시판 SQLite 팩** (앱에 바로 번들 가능):
  - `vocab-dictpacks` (HuggingFace)
  - `OpenLeaf-Dictionary` (~53MB 단일 SQLite)
  - `English-Dictionary-SQLite`

> **미정 (TBD)**: 영어 소스 최종 선택은 시드 데이터 생성 단계에서 — 먼저 시판 팩 커버리지 평가, 부족하면 NIA/우리말샘 병합.

---

## 4. 웹 API 대안

| API | 라이선스/접근 | 필드 | 비고 |
|---|---|---|---|
| 국립국어원 Open API | 공공 (API 키) | `word / pos(품사) / definition(뜻풀이) / origin(원어) / example(용례)` 등 필드 단위 JSON | 한국어 웹 폴백 |
| Free Dictionary API (`api.dictionaryapi.dev/api/v2/entries/en/<단어>`) | 무료 · 키 불필요 | `phonetic(IPA), meanings[].definitions[], synonyms, antonyms` | 2026-11-25 응답 확인 (범위 밖 — 한국어 전용) |
| 네이버 사전 API | **2018년 종료** | — | 구 튜토리얼에 많이 등장하지만 경로로 안 간다 |

---

## 5. 결과 재구성: 필드 단위 렌더링

모든 소스가 구조화된 JSON/XML/JSONL이라, 필드를 골라 자기 UI 레이아웃대로 렌더링하는 게 전제 조건이다:

- **국립국어원 Open API**: `word / pos(품사) / definition(뜻풀이) / origin(원어) / example(용례)` 등 필드 단위 JSON → 원하는 필드만 뽑아 팝업 레이아웃에 배치
- **Free Dictionary API**: `phonetic(IPA), meanings[].definitions[], synonyms, antonyms` — 오늘 응답 확인
- **로컬 덤프**: 원본이 JSONL이라 SQLite 스키마를 자유롭게 정의 가능 → 렌더링 100% 자유

### 5.1 로컬 스키마 — 실측 매핑 (2026-11-26, 확정)

실덤프 샘플로 실측했다: stdict `stdict/005000.xml` 헤드, opendict `opendict/0050000.xml` 헤드, krdict `krdict/001.xml` 헤드.

**표준국어대사전 (stdict)** — XML `<channel><item>`:

| 스키마 필드 | 덤프 위치 |
|---|---|
| `entries.word` | `<item><word_info><word>` (CDATA) |
| `entries.pos` | `<pos_info><pos>` (예: 명사) |
| `entries.pronunciation` | `<pronunciation_info><pronunciation>` |
| `entries.origin` | `<original_language_info><original_language>` (있을 때만) |
| `senses.sense_no` | `<comm_pattern_info><sense_info><sense_code>` |
| `senses.definition` | `<sense_info><definition>`(CDATA) |
| `senses.examples` | `<sense_info><example_info><example>` (CDATA; 비어 있을 수 있음) |
| `senses.cat` | `<sense_info><cat_info><cat>` |
| `relations` | `<sense_info><lexical_info><word>`(대상어) / `<unit>`(의미) / `<type>`(동의어·비슷한말·반대말·참고 어휘) / `<link_target_code>` / `<link>` — 일반적으로 sense 수준 |

**우리말샘 (opendict)** — XML `<channel><item>` (camelCase 노드):

| 스키마 필드 | 덤프 위치 |
|---|---|
| `entries.word` | `<wordInfo><word>` |
| `entries.pronunciation` | `<wordInfo><pronunciation_info><pronunciation>` |
| `senses.sense_no` | `<senseInfo><sense_no>` + `<item><group_code>` (항목과 sense 식별) |
| `senses.pos` | `<senseInfo><pos>` (예: 명사/접사 — 품사가 sense 단위) |
| `senses.definition` | `<senseInfo><definition>` |
| `senses.examples` | `<senseInfo><example_info><example>`(CDATA) + `<source>` + (`<translation>` — 라이선스 주의 §7) |
| `senses.cat` | `<senseInfo><cat_info><cat>` |
| `senses.grammar` | `<senseInfo><grammar_info><grammar>` |
| `relations` | `<senseInfo><relation_info><word>`(대상어) / `<type>`(비슷한말·상위어·하위어·방언·옛말·반대말…) / `<link_target_code>` / `<link>` — sense 수준 |

**한국어기초사전 (krdict)** — LMF XML (`DTD_LMF_REV_16.dtd`):

| 스키마 필드 | 덤프 위치 |
|---|---|
| `entries.word` | `<LexicalEntry id="…"><Lemma><feat att="writtenForm">` |
| `entries.pronunciation` | `<WordForm><feat att="pronunciation">` |
| `senses.sense_no` | `<Sense id="…">` (JSON 배열 아닌 sense 단위) |
| `senses.definition` | `<Sense><feat att="definition">` |
| `senses.examples` | `<SenseExample><feat att="example">` (`<feat att="type">` = 구/문장/대화) |
| `senses.pos/cat` | `<feat att="partOfSpeech">` (표제어), `<feat att="semanticCategory">`, `<feat att="vocabularyLevel">` — sense 단위 품사는 별도 없음 |
| `relations` | `<SenseRelation><feat att="type">`(반대말·…) / `<feat att="lemma">` / `<feat att="id">` — sense 수준 |

**스키마 (확정 2026-11-26)**:

```sql
CREATE TABLE entries (
    id INTEGER PRIMARY KEY,
    word TEXT NOT NULL,
    lang TEXT NOT NULL,          -- 'ko' (영어 범위 밖)
    pos TEXT,                    -- 표제어 품사 (stdict/krdict) — opendict는 sense 단위 pos
    pronunciation TEXT,
    origin TEXT,
    source TEXT                  -- 'stdict' | 'opendict' | 'krdict'
);
CREATE TABLE senses (
    id INTEGER PRIMARY KEY,
    entry_id INTEGER NOT NULL REFERENCES entries(id),
    sense_no TEXT,               -- stdict: sense_code / opendict: sense_no / krdict: Sense id
    pos TEXT,                    -- sense 단위 (opendict/krdict — stdict는 comm_pattern 추정)
    definition TEXT,
    examples TEXT,               -- JSON 배열 (라이선스 §7 주의)
    source TEXT
);
CREATE TABLE relations (
    id INTEGER PRIMARY KEY,
    source_entry_id INTEGER NOT NULL,
    sense_no TEXT,               -- sense 식별 (stdict sense_code / opendict group_code+sense_no / krdict Sense id)
    rel_type TEXT NOT NULL,      -- 동의어 / 비슷한말 / 반대말 / 상위어 / 참고 어휘 …
    target_word TEXT NOT NULL,
    target_code TEXT,            -- 정밀 링크용
    source TEXT
);
CREATE INDEX idx_word ON entries(word, lang);
CREATE INDEX idx_sense_entry ON senses(entry_id);
CREATE INDEX idx_rel_src ON relations(source_entry_id);
CREATE INDEX idx_rel_target ON relations(target_word);
```

### 5.2 opendict/krdict 실측 매핑 (2026-11-26, 확정)

- **opendict** (`opendict/00XXXXX.xml`, 5만 항목): `<item>` 루트. `<wordInfo>` → word/pronunciation(없으면 None). `<senseInfo>` → `<sense_no>`는 group_code 접두 (`"{group_code}:{sense_no}"`), `<pos>`(항목 단위), `<definition>`(CDATA), `<example_info>/<example>`, `<relation_info>` → `<word>`(실제 타깃 표기는 `비슷한말` 등 유형 + 코드 접미 포함, 예: `자음-자001`)/`<type>`/`<link_target_code>`.
- **krdict** (`krdict/00X.xml`, 한국어기초국어사전): `<LexicalEntry>` 루트. `<feat att="writtenForm">` → word, `<feat att="partOfSpeech">` → pos (표제어 단위, sense 단위 품사는 없음), `<feat att="pronunciation">` → 발음. `<Sense val="N">` → sense_no, `<feat att="definition">` → 정의, `<SenseExample>/<feat att="example">` → 용례, `<SenseRelation>` → `<feat att="type">`(유의어/반대말/참고어 …)/`<feat att="lemma">`(타깃 표면)/`<feat att="id">`(타깃 코드).
- **krdict 전처리 — 자동화됨 (2026-11-28)**: 원본 덤프에 XML 1.0 규격 위반 제어문자(`0x08` 등)가 포함되어 있음 (실측: `krdict/001.xml` 756,205 행 중 한 줄에서 오류). 이제 `tools/seed_dict.py`가 자동으로 치환한다 — 원본을 덮어쓰지 않고 XML 위반 제어문자를 공백으로 치환한 temp 파일을 만들어 파싱하며, temp 파일은 종료 시 삭제한다 (문제 없는 파일은 그대로 파싱).

### 5.3 opendict/krdict 시드 생성 결과 (2026-11-26)

- **opendict** (`0050000.xml`): 50,000 entries / 50,000 senses / 51,935 relations (비슷한말 24,000, 상위어 5,716, 방언 13,215, 참고 어휘 4,519, 하위어 2,395 …) — 2.0s
- **krdict** (`001.xml`): 5,288 entries / 6,813 senses / 2,821 relations (유의어 1,373, 참고어 688, 반대말 314 …) — 0.9s
- 두 소스 모두 0 parse errors. 출력 프로토타입은 스크래치 디렉터리에 생성됨 (저장소 미커밋).

라이선스 (§7): stdict/opendict `<example_info>`의 신문·출판물 인용은 재배포 주의. 개인 로컬 사용은 무관.

---

## 6. 데이터 계층 아키텍처

```
SQLite 로컬 (1차)
└── 한국어: 국어원 3사전 + kowiktionary (외래어 등 보강)
        │
        ▼ 미스 / 빈 결과
웹 API 폴백 (선택적 — 결과 캐싱)
└── 한국어 → 국립국어원 Open API
```

- 로컬 조회: ms 단위, 오프라인 동작 보장
- 웹 폴백: 로컬 미스일 때만 호출, 결과를 캐시해 반복 요청 방지
- 웹 연결은 옵션 — 앱은 오프라인에서도 완전 동작

---

## 7. 라이선스·재배포 주의

1. **국립국어원 사전의 출판물·신문 인용 예문은 오픈소스가 아님** (공정 이용 범위만) — 재배포 앱을 만들면 예문을 빼거나 출처 표기를 해야 한다. 개인용이면 문제없음.
2. **CC-BY-SA 라이선스** → 배포 시 출처 표시 + 동일 조건 재배포 의무. 개인 로컬 사용엔 무관.

---

## 8. 참고 프로젝트

### 8.1 OfflineWinDict

- WinUI 3로 만든 **포터블 Windows 오프라인 사전 앱** (SQLite 번들)
- 아키텍처 참고용으로 적합 — 네이티브 데스크톱 + 로컬 SQLite 패턴의 검증된 선례

### 8.2 WordFolio (Obsidian 플러그인)

- **로컬 사전 + 필요할 때만 웹에서 받아 캐싱하는 하이브리드 패턴**
- 본 문서 §6의 "로컬 우선 + 웹 폴백" 구조와 동일한 설계

---

## 9. 리스크

1. **선택된 텍스트를 어떻게 가져오느냐 (최대 리스크)** — Windows에 전역 선택 텍스트 API가 없음.
   - 앱 내 캡처 방식 후보:
     1. 클립보드 기준 (선택 후 Ctrl+C) — 가장 확실, 구현 쉬움
     2. UIAutomation TextPattern으로 포그라운드 윈도우의 선택 범위 읽기 — 복사 없이 되지만 커스텀 렌더링 앱(일부 게임·IDE 등)은 실패
     3. 브라우저는 확장자(MV3)로 100% 정확히 잡을 수 있음
   - **이 프로젝트에서는 조사 완료**: 메인 경로는 ②(UIA TextPattern), 폴백은 ①(클립보드), 트리거는 전용 단축키(`Ctrl+Alt+S`) — [research-text-detection.md](research-text-detection.md) §3·§4.1, 2026-11-25 확정. 브라우저 확장자는 현재 범위 밖 (TBD).
2. **팝업 윈도우 DPI 스케일링** — Win32 리전(`SetWindowRgn`/`CreateRoundRectRgn`)은 로직 포인트가 아니라 **물리 픽셀**. `GetDpiForWindow(hwnd)/96`으로 스케일해야 한다(AltKey/TapKey에서 실증한 함정, 150% DPI에서 400x44 논리 픽셀 필이 ~262px로 잘림). 의미들 팝업에 그대로 이식.
3. ~~**영어 커버리지**~~ — 2026-11-25 한국어 전용 결정으로 범위 밖 (§3 참고용).

---

## 10. 다음 단계

- [x] SQLite 시드 데이터 생성 + 조회 프로토타입 (소스 하나로 시작) — `tools/seed_dict.py` / `lookup_dict.py` (stdict 표본 5,000개) (2026-11-26)
- [x] 선택 텍스트 캡처 PoC: UIA 선택 읽기 + 선택 rect → `MonitorFromRect` (src/poc-ui.rs) (2026-11-26)
- [x] 유의어 데이터: stdict `lexical_info` / opendict `relation_info` / krdict `SenseRelation` → relations 테이블 생성 완료 (2026-11-26). `lookup_dict.py` 유의어 타입 확장 (동의어/비슷한말/유의어). opendict: 50,000 entries / 51,935 relations (비슷한말 24,000). krdict: 5,288 entries / 2,821 relations (유의어 1,373). krdict는 원본에 무효 제어문자(`0x08`)가 포함되어 사전 전처리 필요 (아래 §5.3 참조)
