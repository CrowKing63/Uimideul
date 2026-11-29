# 한↔한·한↔영 사전 코퍼스 정제 (distillation) — spec

상태: 정제 완료 (2026-11-28) — entries 56,554 / senses 76,833 / English eq 75,145 / relations 32,791 (유의어 14,375)

## 목적
이 앱(의미들/Uimideul) 확장 — 국어사전 + 한영사전 + 동의어(한↔한) 콘텐츠용 로컬 코퍼스 정제.
영어 동의어는 나중에 별도 단계로 미루기로 결정 (2026-11-28).

## 소스 (정제 기준: 공식 전체 덤프 — 2026-11-19 확보)
- `data/전체 내려받기_한국어기초사전_xml_20261119.zip` — NIKL 한국어기초사전 전체 덤프 (11 chunks, 5,000×10 + 3,671 = 53,671 entries), XML(LMF 16, DTD). 개별 항목 = `LexicalEntry`.
  - Lemma 작성형(`writtenForm`), 발음(`pronunciation`), 품사(`partOfSpeech`), 수준(`vocabularyLevel`), 의미범주(`semanticCategory`)
  - Sense = definition + SenseExample(type=구/문장/대화) + Equivalent(sense-level, `language=영어` ≈ 6,700건 in chunk 1, 97.9% entries 포함) + SenseRelation(sense-level: 유의어/반대말/참고어/높임말/작은말 등)
  - 항목 identity = (writtenForm, homonym_number, LexicalEntry id) — 동음이의어는 homonym_number로 구분

## 데이터 계층 (대상)
- **한↔한**: headword, pos, level, category, senses(definition + examples + 한↔한 relations incl. 유의어)
- **한↔영**: sense_en(lemma, definition) — sense-level English equivalent, 영어 lemma + 영어 definition
- **영어 동의어**: 나중 — 지금은 미구현
- **kotobase / ko-extract.jsonl / ko_core.db**: 별도 파이프라인(영어 정의 포함 병합 코퍼스) — 이 문서에서 재정제하지 않음. 한↔영 원본 = krdict 영어 등가물.
- NIKL 서버 정상화 시 공식 덤프를 다시 뽑아 최신 버전으로 교체.

## 정제 파이프라인 (`tools/distill_krdict.py`)
- zip 전체 chunk을 unzip → 제어문자 치환: krdict 덤프는 0x08 등 제어문자를 포함할 수 있어 바이트 읽기 → 공백 치환 temp 파일로 파싱 (tools/seed_dict.py 규칙 동일). 파싱 후 temp 파일을 삭제한다
- 출력 DB: SQLite(`data/ko_dict.db` — untracked, .gitignore 처리 필요)
- 출력 테이블:
  - `entries` (entry_id, headword, homonym_number, part_of_speech, vocabulary_level, semantic_category)
  - `senses` (id, entry_id, sense_no, definition)
  - `sense_examples` (sense_id, type, text)
  - `sense_en` (sense_id, lemma, definition)
  - `sense_relations` (sense_id, type, lemma, homonym_number)
- relation 중 **유의어**만 동의어 필드로 노출(나머지 타입은 원본에 저장만)

## extract 유의어 병합 (2026-11-28 실측)
- kaikki-kowikt extract: ko 항목 (lang_code='ko')  synonym 15,563건 → 중복 제거(headword, lemma) 15,224 → 잡음 필터(':', '(', ')', '유의어:' 접두) 14,913
- krdict 유의어 + extract 유의어 합계: 21,902 유일 항목 (56,554 항목 중 38.7%)
- extract 유의어는 sense 무연결(headword 레벨, kaikki 덤프 특성) — 팝업에서 sense 단위 칩으로 못 띄움, headword 레벨 표시

## 기대 수치 (실측 전)
- chunk_001(가 구간) 실측값: entries 5,288 / senses 6,813 / relations 2,821 (유의어 1,373)
- 전체 11 chunk: entries 53,671 / English equivalents 평균 ~1.3 per entry(청크 1: 6,700건) → 대략 60k+건

## 미해결 기존 결정
- 한국어 전용 결정(2026-11-25) → 2026-11-28 확장으로 갱신 (README/문서 동기화 완료)
- 영어 동의어는 아직 미구현 — 해당 문서 별도 작성 필요
- NIKL 서버 정상화 시 공식 덤프 재수집 → 소유 코퍼스 교체 필요
