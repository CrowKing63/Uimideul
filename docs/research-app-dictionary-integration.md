# 앱 사전 DB 통합 조사 — ko_core.db 이식

> **프로젝트**: 의미들 — 로컬 팝업 사전/유의어 앱
> **작성일**: 2026-12-09
> **상태**: 조사 완료 + 미결정 확정 (2026-12-09, 사용자 확인) — Phase 1 구현 착수 가능
> **관련 문서**: [research-dictionary-sources.md](research-dictionary-sources.md) §5 (스키마·시드), [research-bilingual-corpus.md](research-bilingual-corpus.md) (ko_dict 정제·코퍼스), [design-popup-card.md](design-popup-card.md) (팝업 렌더링)

## 목차

1. [요약](#1-요약)
2. [현황 — 두 DB와 배포 파이프라인](#2-현황--두-db와-배포-파이프라인)
3. [스키마 매핑 — lookup.rs 쿼리 7개](#3-스키마-매핑--lookuprs-쿼리-7개)
4. [데이터 풍요도·동작 비교 (실측)](#4-데이터-풍요도동작-비교-실측)
5. [번들 크기 (실측)](#5-번들-크기-실측)
6. [이식 범위 (Phase 1)](#6-이식-범위-phase-1)
7. [미결정 (확정 2026-12-09)](#7-미결정-확정-2026-12-09)
8. [검증 계획](#8-검증-계획)
9. [다음 단계](#9-다음-단계)

## 1. 요약

- 앱은 현재 `ko_dict.db`(73 MB, krdict 56,554 항목)만 조회한다 (`src/lookup.rs`). 통합 사전 DB `ko_core.db`(1,020 MB, 2,304,950 항목)는 어떤 코드도 참조하지 않는다.
- 이식 = lookup.rs의 DB 쿼리를 ko_core 스키마로 포팅 + 스크립트/CI/데이터 리포 전환. 순수 로직(조사·어미 폴백, 복합어 분할)은 변경 없다.
- 실측 결과: NIKL 5소스 prune 834 MB (zip 292 MB), 코어 prune 289 MB (zip 103 MB), 전체 1,020 MB (zip 381 MB).
- 단계 제안: Phase 1 쿼리 이식(동작 동일 + 소스 확장) → Phase 2 표시 확장(한자·로마자·역사 예문) → Phase 3 번들 전략 반영.

## 2. 현황 — 두 DB와 배포 파이프라인

### 2.1 두 DB 비교 (전 수치 실측, 2026-12-09)

| | ko_dict.db | ko_core.db |
|---|---|---|
| 크기 | 73 MB | 1,020 MB |
| 항목 | 56,554 (krdict 단일) | 2,304,950 |
| 어의 | 76,833 (+sense_en 영어 등가물 ~60k 추정 — bilingual-corpus 문서 기준, 재실측 전) | 2,513,928 (ko 1,948,385 · en 278,964 · zh 247,798 · ja 38,781) |
| 예문 | 659,863 | 1,694,695 (번역 포함 793,519) |
| 관계 | 32,791 (sense 레벨) + extract 14,913 (headword 레벨) | 1,469,497 (entry 레벨) |
| 품사 컬럼 | entries.part_of_speech (한글 라벨) | entries.pos (이종 어휘 혼재 — §3.1) |
| 배포 | Uimideul-data 릴리즈 asset `ko_dict.db` | — (미배포) |

ko_core 소스 구성 (항목 수 실측):

- **NIKL 한국어 (1,769,558)**: 우리말샘 1,261,177 · 표준국어대사전 436,588 · 한국어기초사전 54,828 · 우리말어휘역사 14,142 · obscure 2,823
- **다국어· bilingual (535,392)**: Wiktionary 계열 394,674 (zhwikt 239,117 · kowikt 72,292 · jawikt 30,282 · kaikki 52,878 중 중첩은 소스 키로 구분, obscure 105) · kengdic 한영 117,313 · cckedict 13,661 · korean-legal 8,209 · anki 1,535

주: ko_core는 NIKL 병합(`tools/merge_nikl_dumps.py`, 2026-12-09)으로 우리말샘 공식 덤프·표준국어대사전·어휘역사사전을 흡수하고, 기존 다국어 코퍼스(bilingual-corpus 문서의 "별도 파이프라인" 코퍼스) 위에 올라간 통합 DB다.

### 2.2 배포 파이프라인 (현행)

```
Uimideul-data 릴리즈 asset (ko_dict.db, data-v1.0.0)
  → scripts/fetch-data.ps1 (UIMIDEUL_DATA_URL — release.yml에 하드코딩)
  → data/ko_dict.db
  → package-portable.ps1 / package-msix.ps1이 exe 옆 data/로 번들
  → 릴리즈 ZIP / MSIX (+ LICENSE-DATA.md)
```

이식 시 전환 지점은 4곳: asset 이름·URL, fetch-data.ps1, package 스크립트 2개, release.yml 본문.

## 3. 스키마 매핑 — lookup.rs 쿼리 7개

| # | 쿼리 (현행) | ko_dict | ko_core | 이식 처리 |
|---|---|---|---|---|
| 1 | exact_query | `entries.headword = ?` | 동일 | 없음 |
| 2 | 항목 id 목록 | `entries.id, headword` | 동일 | 없음 |
| 3 | 품사 | `entries.part_of_speech` (한글 라벨) | `entries.pos` (§3.1) | 어휘 정규화 맵 |
| 4 | 어의 | `senses.definition … ORDER BY s.id` | 동일 + **`def_lang='ko'` 필터** | 필터 추가 (의무 — §7.4) |
| 5 | 예문 | `sense_examples.text` (type 필터) | `examples.source_text` (sense_id 동일, type 컬럼 없음) | 컬럼명 |
| 6 | 동의어 | `sense_relations` (sense 레벨, `type='유의어'`, `lemma`) | `relations` (entry 레벨, `related`, `type`) | 연관 단위 변경 (sense → entry) + 타입 매핑 (§3.2) |
| 7 | extract 동의어 | `extract_relations` 테이블 | 대응 테이블 없음 | 폐지 (§3.2, §7.5) |

### 3.1 POS 어휘 (실측)

소스별로 어휘가 이종이다:

- **NIKL·krdict**: 영어 완전 단어 (noun, verb, adjective, adverb, determiner, pronoun, interjection, numeral, particle, ending, affix, bound_noun, aux_verb, aux_adj) + 한글 복합 축약 (감·명, 관·명, 수·관, 명·부, 동·형, 대·관, 대·감, 대·부, 부·감, 수·관·명, 의명·조, 구)
- **Wiktionary·CEDICT**: 영어 약어 (n, v, a, adv, det, intj, num, pron, part, pref, suf, propn, character, name, symbol 등)
- **kengdic·korean-legal·word-history**: NULL

제안: Rust const 맵 (영어 완전 단어 → 한글 라벨, merge 스크립트 POS_MAP의 역방향), 한글 축약은 그대로 통과, 미지 토큰은 raw 표시.

### 3.2 관계 타입 어휘 (실측)

ko_core 분포 (entry 레벨, 소스 매트릭스 실측):

| 타입 | 수 | 주요 소스 |
|---|---|---|
| 비슷한말 | 645,567 | opendict 617,647 · stdict 27,620 · obscure 300 |
| 방언 | 183,231 | opendict |
| 참고 어휘 | 174,867 | opendict 128,903 · stdict 45,963 |
| 동의어 | 162,129 | stdict |
| 상위어 | 139,808 | opendict |
| 하위어 | 88,340 | opendict |
| 반대말 | 21,549 | opendict 14,772 · stdict 6,777 |
| syn | 20,299 | Wiktionary 계열 (kowikt 14,528 포함) |
| 옛말 | 17,069 | opendict |
| 준말 | 7,268 | opendict 5,117 · stdict 2,151 |
| 본말 | 5,270 | opendict 4,925 · stdict 345 |
| ant | 2,776 | Wiktionary 계열 |
| 높임말 | 1,072 | opendict 885 · stdict 187 |
| 낮춤말 | 252 | opendict 189 · stdict 63 |

ko_dict 라벨 → ko_core 대응: 유의어→동의어(+syn), 큰말→상위어, 작은말→하위어, 참고어→참고 어휘, 반대말·준말·본말·높임말·낮춤말→동일명. **센말·여린말은 ko_core에 대응 타입이 없다** (실측 — 아래 krdict 공백 참조).

**krdict 관계 공백 (실측 발견)**: ko_core에서 krdict 소스의 relations는 **0행**이다. ko_dict의 32,791건 (krdict 덤프 SenseRelation — 유의어·반대말·센말·여린말·높임말 등)은 ko_core 시드 때 이관되지 않았다. 이식 시 회귀 방지하려면 krdict 덤프(`data/전체 내려받기_한국어기초사전_xml_20261119.zip`)에서 관계를 재파싱해 백필해야 한다 (`tools/distill_krdict.py` 파싱 로직 재사용). → §7.7

**extract Relations 폐지 근거**: ko_dict extract 14,913건은 모두 kaikki-kowikt 유래 (실측). ko_core에서는 그것이 kowikt 항목의 `syn` relations (14,528건)로 존재하고, NIKL 동의어·비슷한말 커버리지(779,696건)가 훨씬 크다. 단, 번들 옵션 B는 kowikt 항목을 제외하므로 syn 관계도 함께 사라진다 — NIKL 관계가 대체하므로 무손실은 아니나 순증가. → §7.5

### 3.3 동음이의·복합어 처리 차이

- ko_dict는 `homonym_number` 컬럼으로 동음이의어를 구분하지만 ko_core는 병합 시 headword에서 동음이의어 번호를 제거했다 (`strip_homograph`) → 동일 headword의 다중 항목이 공존. 실측: '사과' 35 항목 (한자 이형 司果·四果·四科…, domain 차이), ko 어의 25, 예문 131.
- `fetch_entry`의 "headword 전체 어의 수집" 동작 자체는 유지되나 팝업 렌더링 용량 정책이 필요하다 (Phase 2 스펙). → §7.9
- `relations.related`에 '-N' 접미사가 남을 수 있다 (예: '고려-2' — merge의 `norm_target`은 2~3자리 번호만 제거). exact 검사 시 실패하므로 접미사 제거 후 검사 제안. → §7.8

## 4. 데이터 풍요도·동작 비교 (실측)

### 4.1 소스별 필드 커버리지 (entries)

| 소스 | 항목 | 한자 | 로마자 | freq | level | domain | notes | 예문 (번역 포함) |
|---|---|---|---|---|---|---|---|---|
| opendict | 1,261,177 | 860,566 (68%) | 1,204,966 (96%) | 38,393 | 39,588 | 0 | 0 | 581,252 (26,747) |
| stdict | 436,588 | 324,279 (74%) | 436,463 (100%) | 19,276 | 19,310 | 201,554 (46%) | 0 | 257,952 (0) |
| krdict | 54,828 | 0 | 54,828 (100%) | 7,724 | 12,815 | 6,842 | 0 | 576,075 (573,225) |
| word-history | 14,142 | 0 | 14,140 | 2,088 | 3,147 | 0 | 14,142 (100% 어원) | 134,241 (88,632 역사어→현대어) |
| opendict-obscure | 2,823 | 107 | 0 | 0 | 0 | 0 | 0 | 761 (616) |

(다국어 소스 생략 — 한국어 팝업에 미표시. 예문 translation 컬럼 = 영어 등가물 또는 현대어 번역.)

### 4.2 팝업 동작 비교 (실측 샘플)

| 단어 | ko_dict (현행 앱) | ko_core (이식 후) |
|---|---|---|
| 사과 | 2 항목 · 어의 2 · 유의어 0 (+extract 1) · 품사 명사 · 수준 초급 | 35 항목 · ko 어의 25 · 예문 131 · 관계 25 · 한자 20 · freq·level 34 · domain 7 |
| 각본 | 1 · 2 · 유의어 1 · 명사 · 고급 | 13 · 12 · 43 · 17 · 한자 8 |
| 가감 | 1 · 1 · 유의어 0 (+extract 1) · 명사 · 고급 | 14 · 10 · 24 · 7 · 한자 6 · 어원 notes |

조회 순서 (priority 실측): stdict 9 > krdict 8 > opendict 6 > word-history 3 > obscure 2, 다국어 소스는 1·5 (낮음). 티어 분포: 9:436,588 / 8:54,828 / 6:1,261,177 / 5:132,258 / 3:22,351 / 2:3,179 / 1:394,569.

## 5. 번들 크기 (실측)

prune 빌드 = 동일 스키마 + 소스 필터 행만 복사 + VACUUM (`build_prunes.py` 방식으로 재현 가능).

| 옵션 | 포함 | 항목 | DB | ZIP (deflate) |
|---|---|---|---|---|
| A 전체 | 전 소스 | 2,304,950 | 1,020 MB | 381 MB |
| B NIKL prune | NIKL 5소스 | 1,769,558 | 834 MB | 292 MB |
| C 코어 prune | krdict+stdict+wordhist+obscure | 508,381 | 289 MB | 103 MB |
| D 온디맨드 | C 번들 + 첫 실행 시 NIKL/전체 다운로드 | — | — | 초기 다운로드 103 MB |

- **B 제외분**: Wiktionary 계열 394,674 (zh·ja 정의가 대부분, kowikt ko 어의 77,422 포함) · kengdic 한영 117,313 · cckedict 13,661 · korean-legal 8,209 · anki 1,535.
  - korean-legal(한국어 법률용어)과 kowikt syn 관계(14,528)가 B에서 사라진다 — 필요 시 별도 포함 가능 (크기는 별도 실측 전).
- **C는 우리말샘 1,261,177을 추가로 제외** — 한국어 최대 소스. 크기 절박하지 않으면 비권장.
- 현행 ko_dict.db(73 MB) 대비 B는 약 11배, A는 약 14배.
- **결정 (2026-12-09): A 전체 채택** — 전체 ko_core.db를 번들한다. B/C/D는 향후 용량 경감 대안으로 보존 (동일 스키마 + 소스 필터 + VACUUM 방식으로 재현 가능).

## 6. 이식 범위 (Phase 1)

**코드**:

- `src/lookup.rs` — fetch_entry SQL 4곳 (§3 매핑), POS 정규화 맵, `def_lang='ko'` 필터, rel 타입 매핑. EntryData 구조는 Phase 1 유지 (word/pos/meanings/synonyms).
- `src/real-app.rs` — resolve_db: `data/ko_dict.db` → `data/ko_core.db`.
- `src/lookup.rs` db_tests — test_conn 스키마를 ko_core 4테이블 형식으로 재작성. 순수 로직 테스트 (폴백·복합어 13건)는 변경 없음.

**스크립트·CI**:

- `scripts/fetch-data.ps1` — asset 이름 `ko_core.db`.
- `scripts/package-portable.ps1` / `scripts/package-msix.ps1` — 번들 경로·이름.
- `.github/workflows/release.yml` — `UIMIDEUL_DATA_URL` (신규 asset URL) + 릴리즈 본문 데이터 설명 (소스 목록 갱신).

**데이터 리포 (Uimideul-data)**:

- `ko_core.db` asset 신규 태그로 업로드 (예: `data-v2.0.0`).
- README·LICENSE-DATA.md 소스 목록 갱신 (NIKL 4사전 + 코퍼스, CC BY-SA 2.0 KR 유지).

**문서**:

- README — 상태 체크리스트, 구조 트리, 실행 방법 (data 파일명).
- design-popup-card.md — Phase 2 표시 확장 리비전.

**Phase 1 포함 확정 (2026-12-09 결정)**:

- krdict 관계 백필 — §3.2 공백 (32,791건 복원, krdict 덤프 `data/전체 내려받기_한국어기초사전_xml_20261119.zip` 재파싱).

## 7. 미결정 (확정 2026-12-09)

관문 4건은 사용자 확인 폼으로 결정, 저위험 제안은 이의 없이 제안대로 진행.

1. **번들 전략** — **결정: A 전체 (zip 381 MB)**. 다국어 코퍼스 포함, 한영 확장 대비. B/C prune은 향후 용량 경감 대안으로 보존 (§5).
2. **동의어 chip 타입** — **결정: 동의어 + syn** (합 182,428건 실측). 비슷한말(645,567건)은 Phase 2 별도 섹션.
3. **POS 표시** — 제안대로 진행: 영어 완전 단어 → 한글 라벨 const 맵, 한글 복합 축약 통과, 미지 토큰 raw (§3.1).
4. **def_lang 필터** — 제안대로 진행 (사실상 의무): 한국어 팝업은 ko 어의만 (en·zh·ja 565,543건 숨김 — 한영 확장 전까지).
5. **extract_relations 폐지** — 제안대로 진행: 폐지. kowikt 유래 14,913건은 syn + NIKL 관계로 커버 (§3.2).
6. **ko_dict.db 폐지 시점** — **결정: Phase 1 단일 전환** (스크립트·CI·README 한 번에 ko_core.db로), 데이터 리포에 구 asset은 롤백용 보존.
7. **krdict 관계 백필** — **결정: Phase 1 포함** (32,791건, krdict 덤프 재파싱 — 유의어 chip 회귀 방지).
8. **related '-N' 접미사** — 제안대로 진행: exact 검사 전 접미사 제거, 표시는 원본 유지 (§3.3).
9. **다중 항목 headword 렌더링 정책** — Phase 2 스펙 항목으로 연기 ('사과' 35 항목·ko 어의 25·예문 131 — 팝업 용량·접기 정책).

## 8. 검증 계획

- `cargo test --lib` — db_tests 재작성분 + 순수 로직 회귀.
- `tools/lookup_dict.py` 샘플 비교 (§4.2 표 기준 단어 + 폴백·복합어 케이스) — ko_dict 대비 출력 diff 검토.
- prune 빌드 산출물: `PRAGMA foreign_key_check` + `integrity_check`.
- 번들 크기: CI packaging 단계에서 zip 크기 로그.

## 9. 다음 단계

- [x] §7 미결정 확정 (2026-12-09 — A 전체 / 동의어+syn / 단일 전환 / 백필 포함)
- [ ] Uimideul-data: ko_core.db (전체) asset 업로드 (신규 태그) + README/LICENSE-DATA 갱신
- [ ] Phase 1 이식 (lookup.rs + real-app.rs + krdict 관계 백필 + 스크립트/CI + README)
- [ ] Phase 2 표시 확장 스펙 (design-popup-card.md 리비전 — 한자·로마자·역사 예문·관계 섹션·다중 항목 렌더링)
- [ ] Phase 3 릴리즈 반영 (전체 DB 번들 — prune 도구는 현행 불요, 용량 경감 대안으로 보존)