# 사전 데이터 라이선스 안내

의미들에 포함된 사전 데이터(`data/ko_core.db`)는 **코드(MIT)와 분리하여 배포**됩니다.
여러 소스를 병합·정제해 만든 모음으로, 각 소스의 원래 라이선스가 유지되며
소스별 의무(출처 표기, 동일 조건 재배포 등 share-alike)를 따릅니다.

## 소스 인벤토리

기준: `data/ko_core.db`(2026-12 병합) — 합계 2,304,950 entries.
DB 안의 `sources` 테이블에 소스별 기계 가독 기록(source_key·name·url·license·파일 해시 등)이 있고, 아래 표는 같은 내용의 사람이 읽는 인벤토리다.

### NIKL 공식 덤프 — CC BY-SA 2.0 KR

| 소스 | entries | 원본 |
|---|---:|---|
| 표준국어대사전 (stdict) | 436,588 | https://stdict.korean.go.kr |
| 우리말샘 (opendict) | 1,261,177 | https://opendict.korean.go.kr |
| 우리말샘 obscure 강등 (opendict-obscure) | 2,823 | 우리말샘 원본과 동일 |
| 한국어기초사전 (krdict) | 54,828 | https://github.com/spellcheck-ko/korean-dict-nikl-krdict |
| 우리말어휘역사사전 (word-history) | 14,142 | https://kdict.korean.go.kr/history |

- 라이선스: [CC BY-SA 2.0 KR](https://creativecommons.org/licenses/by-sa/2.0/kr/) — 출처 표기 + 동일 조건 재배포 의무.
- 공식 덤프 내려받기 포털: https://www.kodict.or.kr
- obscure는 원본에서 강등된 항목에 붙는 마크로, 별도의 추가 데이터가 아니다.

### Wiktionary 계열 (kaikki.org) — CC BY-SA (위키미디어)

| 소스 | entries | 원본 | 라이선스 |
|---|---:|---|---|
| 중국어 위키낱말사전 (kaikki-zhwikt) | 239,117 | https://kaikki.org/zhwiktionary/ | CC BY-SA 4.0 |
| 한국어 위키낱말사전 (kaikki-kowikt) | 72,292 | https://kaikki.org/kowiktionary/ | CC BY-SA 4.0 |
| 일본어 위키낱말사전 (kaikki-jawikt) | 30,282 | https://kaikki.org/jawiktionary/ | CC BY-SA 4.0 |
| enwiktionary 한국어 추출 (kaikki) | 52,878 | https://kaikki.org/dictionary/rawdata.html | CC BY-SA 3.0 |
| obscure 강등분 (kaikki-obscure·kaikki-kowikt-obscure) | 105 | 각 원본과 동일 | 각 소스와 동일 |

- 위키미디어 프로젝트 텍스트는 CC BY-SA(프로젝트별로 버전 상이) — [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) / [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) — 출처 표기 + 동일 조건 재배포 의무.

### 개별 다국어 코퍼스

| 소스 | entries | 원본 | 라이선스 |
|---|---:|---|---|
| kengdic 한영 사전 | 117,062 | https://github.com/garfieldnate/kengdic | MPL 2.0 또는 LGPL 2.0+ (이중 라이선스, 사용자 선택) |
| kengdic obscure 강등 | 251 | kengdic 원본과 동일 | 위와 동일 |
| cckedict 한영 사전 | 13,661 | https://github.com/cc-kedict/cc-kedict | CC BY-SA 3.0 |
| 한국어 법률 용어 (korean-legal) | 8,209 | https://huggingface.co/datasets/JusWis/korean-legal-terminology | CC BY 4.0 |

- kengdic: ezcorean 출신 커뮤니티 사전. 원본 저장소 README는 [MPL 2.0](https://www.mozilla.org/MPL/2.0/) 또는 [LGPL 2.0+](https://www.gnu.org/licenses/old-licenses/lgpl-2.0.html) 이중 라이선스(사용자 선택)라 표기하지만, 같은 저장소의 datapackage.json은 CC BY-SA 3.0 + LGPL 2.0으로 표기해 원본 저장소 표기가 일관되지 않는다. DB `sources` 테이블은 MPL 2.0으로 기록 중이다.
- cckedict: [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) — 출처 표기 + 동일 조건 재배포 의무.
- korean-legal: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) — 출처 표기 의무(share-alike 없음). 원본 저장소는 각 데이터의 출처 인용을 요구하며, 체인 상위의 원본 데이터셋(paperw8/korean_legal_terminology·gu05087/koran-legal-terms·ducut91/korea-statute-interpretations) 라이선스는 개별 검증하지 않았다.

### 출처 미확인 — Anki 코퍼스

| 소스 | entries | 상태 |
|---|---:|---|
| user:anki_Integrated_Korean | 843 | `sources` 테이블 기록 없음, 원본 덱 라이선스 미확인 |
| user:anki_Korean_어휘 | 692 | 위와 동일 |

- 두 소스는 DB `sources` 테이블에 기록이 없고 원본 덱의 라이선스가 확인되지 않은 상태다 — 배포 포함/제외는 별도로 검토 중이다.

## 기타 고지

- 이 저장소의 코드(MIT)는 이 데이터의 라이선스에 독립적이다.
- 본 배포물은 다중 소스의 모음이다 — 각 소스의 라이선스 의무(출처 표기, share-alike 등)는 해당 데이터에 적용되며, DB 전체가 단일 라이선스로 통일되지 않는다.
- 이 앱은 국립국어원과 무관한 개인 개발자가 제작한 앱이며, 국립국어원의 후원이나 보증을 받지 않았다고 고지한다.

## 허용 및 필수 조치

- **허용**: 본 배포물에 데이터(`data/ko_core.db`)를 포함하여 재배포할 수 있습니다.
- **필수**: 재배포 시 소스별 출처/라이선스 표기와 동일 조건 재배포(share-alike)를 준수해야 합니다.
- `data/`는 gitignored입니다. CI는 `scripts/fetch-data.ps1`(UIMIDEUL_DATA_URL 환경 변수)로 데이터를 받아들이며, 로컬에서는 동일 디렉터리에 데이터를 직접 넣어 빌드할 수 있습니다.

## 예문(출판물·신문 인용)에 대한 고지

예문은 국립국어원 등 사전 출처의 공식 콘텐츠로, 본 앱은 이를 출처가 명시된 상태에서 함께 표시하지만, 출판물·신문 인용으로 추정되는 예문의 저작권 귀속은 각 원저작자에게 있습니다. 본 앱은 해당 인용의 라이선스를 확대하지 않는다고 고지합니다.