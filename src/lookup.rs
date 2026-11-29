//! 의미들 (Uimideul) — Phase 1 러스트 포팅 (조사/어미 폴백 + 복합어 분할 후보)
//!
//! 근거:
//! - 폴백 체인: docs/research-morphological-analysis.md §6 (Phase 1 구현 명세)
//!   — 정확 일치 → 조사 제거 → 어미 복원 (순서 고정), Python 참고 구현: tools/lookup_dict.py
//! - 복합어 분할 후보: docs/design-popup-card.md §5.2 (확정 2026-11-28)
//!   — 정확·조사·어미 폴백이 전부 실패할 때만 작동. 그룹은 최소 2자, 1자 그룹 기각.
//!   후보는 중복 제거(순서 유지) → (글자 수 많은 순, 같은 길이는 가나다순 — 초성→중성→종성 코드포인트 비교) 정렬.
//!   UI 상한 8개는 호출자 책임 — 여기서는 전체 목록을 반환한다.
//!
//! 구조:
//! - 순수 로직(DB 무관)은 항상 컴파일·테스트된다 (`cargo test --lib --no-default-features`).
//! - DB 연동(정확 조회·후보 DB 검증·전체 lookup)은 `db` 피처(기본) 뒤에 있다.

/// 조사 — 긴 것부터 검사 (Python `tools/lookup_dict.py` PARTICLES와 동일)
pub const PARTICLES: &[&str] = &[
    "께서", "처럼", "부터", "까지", "조차", "마저", "에서",
    "에게", "한테", "으로", "지만", "로", "와", "과", "께",
    "은", "는", "의", "이", "가", "을", "를", "에", "만", "도",
];

/// 어미 — 긴 것부터 검사 (Python ENDINGS와 동일)
pub const ENDINGS: &[&str] = &[
    "었다", "았다", "였다", "었어", "았어", "였어",
    "으면", "는다", "ㄴ다", "고",
];

/// 분할 그룹의 최소 자수 (§5.2: 1자 그룹은 거짓 확인 위주라 기각)
pub const MIN_GROUP_SYLLABLES: usize = 2;

/// 조사 제거 → 어미 복원 순차 후보 생성 (Python `candidate_fallbacks`와 동일 순서·규칙)
/// 반환: (후보 단어, 전략 라벨) — 중복 제거(순서 유지)
pub fn candidate_fallbacks(word: &str) -> Vec<(String, &'static str)> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();

    // 1) 조사 제거 — 긴 것부터, 후보 길이 2자 이상
    for p in PARTICLES {
        if word.ends_with(p) {
            let stem: String = word
                .chars()
                .take(word.chars().count() - p.chars().count())
                .collect();
            if stem.chars().count() >= 2 && seen.insert(stem.clone()) {
                out.push((stem, "조사 제거"));
            }
        }
    }

    // 2) 어미 복원 — 어미 제거 + "다" 복원
    for suf in ENDINGS {
        if word.ends_with(suf) {
            let stem: String = word
                .chars()
                .take(word.chars().count() - suf.chars().count())
                .collect();
            if !stem.is_empty() {
                let candidate = format!("{}다", stem);
                if seen.insert(candidate.clone()) {
                    out.push((candidate, "어미 복원"));
                }
            }
        }
    }

    out
}

/// 그룹 ≥ MIN_GROUP_SYLLABLES 인 ≥2 그룹 분할을 전부 열거
fn enumerate_splits(chars: &[char]) -> Vec<Vec<Vec<char>>> {
    let mut out = Vec::new();
    fn rec(
        chars: &[char],
        start: usize,
        groups: &mut Vec<Vec<char>>,
        out: &mut Vec<Vec<Vec<char>>>,
    ) {
        let remaining = chars.len() - start;
        if remaining == 0 {
            if groups.len() >= 2 {
                out.push(groups.clone());
            }
            return;
        }
        for len in MIN_GROUP_SYLLABLES..=remaining {
            groups.push(chars[start..start + len].to_vec());
            rec(chars, start + len, groups, out);
            groups.pop();
        }
    }
    rec(chars, 0, &mut Vec::new(), &mut out);
    out
}

/// 복합어 분할 후보 열거 — 정확·조사·어미 폴백이 전부 실패할 때 호출됨.
/// `exists`는 그룹 존재 여부 판정 함수(DB 또는 bool 클로저).
/// 가나다순 비교용 랭크 벡터 — (초성, 중성, 종성)을 바로 순서대로 비교한다.
/// 유니코드 음절 코드포인트 디컴포지션:
///   initial = code / (21*28), medial = (code % (21*28)) / 28, final = code % 28
///   (21 = 중성 수, 28 = 종성 수)
/// 한글이 아닌 문자는(통상 불가하지만 방어) 최상위 랭크(99, *, 0)로 분류한다.
fn hangul_rank(word: &str) -> Vec<(u8, u8, u8)> {
    word.chars()
        .map(|c| {
            if '\u{ac00}' <= c && c <= '\u{d7a3}' {
                let code = c as u32 - 0xAC00;
                ((code / 588) as u8, ((code % 588) / 28) as u8, (code % 28) as u8)
            } else {
                (99, c as u8, 0)
            }
        })
        .collect()
}

/// 발견된 그룹을 중복 제거(순서 유지) → (글자 수 *많은 순*, 같은 길이면 가나다순) 정렬.
/// UI 상한 적용(8개) 전 단계에서 정렬한다.
pub fn compound_candidates_with(word: &str, exists: &dyn Fn(&str) -> bool) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    if chars.len() < 2 * MIN_GROUP_SYLLABLES {
        return Vec::new();
    }

    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut ordered: Vec<String> = Vec::new();

    for split in enumerate_splits(&chars) {
        for group in split {
            let group_str: String = group.into_iter().collect();
            if seen.contains(&group_str) {
                continue;
            }
            if exists(&group_str) {
                seen.insert(group_str.clone());
                ordered.push(group_str);
            }
        }
    }

    ordered.sort_by(|a, b| {
        let ca = a.chars().count();
        let cb = b.chars().count();
        cb.cmp(&ca) // 글자 수 많은 순
            .then_with(|| hangul_rank(a).cmp(&hangul_rank(b))) // 같으면 가나다순
    });

    ordered
}

/// 조회 결과 — 승리 경로를 식별할 수 있다. UI 정책은 호출자 책임.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookupOutcome {
    /// 정확 일치 히트 (단어 = 선택된 단어)
    Exact(String),
    /// 폴백 스택에 의해 매칭된 단어 + 전략
    Fallback(String, &'static str),
    /// 분할 후보 — 0개는 NotFound로 호출자가 처리
    Compound(Vec<String>),
    /// 정확·조사·어미·분할 전부 실패
    NotFound,
}

impl LookupOutcome {
    /// 후보 단어(또는 매칭 단어) 목록 반환
    pub fn matched_words(&self) -> Vec<String> {
        match self {
            LookupOutcome::Exact(w) => vec![w.clone()],
            LookupOutcome::Fallback(w, _) => vec![w.clone()],
            LookupOutcome::Compound(ws) => ws.clone(),
            LookupOutcome::NotFound => Vec::new(),
        }
    }
}

/// 순수 조회 결과 생성 — DB 무관 판정만 수행한다.
/// `exact_hit`: 정확 조회 결과; `fallback_exists`: 폴백 후보 판정;
/// `group_exists`: 복합어 그룹 판정.
pub fn lookup_pure(
    word: &str,
    exact_hit: bool,
    fallback_exists: &dyn Fn(&str) -> bool,
    group_exists: &dyn Fn(&str) -> bool,
) -> LookupOutcome {
    // 1) 정확 일치
    if exact_hit {
        return LookupOutcome::Exact(word.to_string());
    }

    // 2) 조사/어미 폴백 — 순서 고정
    for (candidate, strategy) in candidate_fallbacks(word) {
        if fallback_exists(&candidate) {
            return LookupOutcome::Fallback(candidate, strategy);
        }
    }

    // 3) 복합어 분할 — 후보 2개 이상이면 목록으로 반환 (UI가 1개면 자동 전환)
    let candidates = compound_candidates_with(word, group_exists);
    if candidates.is_empty() {
        LookupOutcome::NotFound
    } else {
        LookupOutcome::Compound(candidates)
    }
}

// ── db 피처 — SQLite 연동 (Toolchain 복구 후 활성화) ──────────────
#[cfg(feature = "db")]
use rusqlite::{Connection, OptionalExtension};

/// 정확 일치 조회 — `entries.headword = ?` (krdict 정제본 스키마: entries.headword)
#[cfg(feature = "db")]
pub fn exact_query(conn: &Connection, word: &str) -> bool {
    conn.query_row(
        "SELECT 1 FROM entries WHERE headword = ? LIMIT 1",
        [word],
        |_| Ok(1),
    )
    .optional()
    .unwrap_or(None)
    .is_some()
}

/// 복합어 분할 후보 — DB 판정 래퍼
#[cfg(feature = "db")]
pub fn compound_candidates(conn: &Connection, word: &str) -> Vec<String> {
    compound_candidates_with(word, &|w| exact_query(conn, w))
}

/// 전체 조회 — 정확 → 조사/어미 폴백 → 복합어 분할 (§6 + §5.2)
#[cfg(feature = "db")]
pub fn lookup(conn: &Connection, word: &str) -> LookupOutcome {
    let exactly = exact_query(conn, word);
    let fallback_ok = |w: &str| exact_query(conn, w);
    let group_ok = |w: &str| exact_query(conn, w);
    lookup_pure(word, exactly, &fallback_ok, &group_ok)
}

/// ── 카드 데이터 조회 — 엔트리 → UI 데이터 변환 ──────────────

/// 하나의 뜻 (의미) — 뜻풀이 + 대표 예문 (있으면)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeaningData {
    pub definition: String,
    pub example: Option<String>,
}

/// 사전 항목 — UI 카드 렌더링에 필요한 전체 데이터
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryData {
    pub word: String,
    /// 품사 목록 (DISTINCT, entries.part_of_speech)
    pub pos: Vec<String>,
    /// 뜻 목록 (뜻풀이 + 대표 예문)
    pub meanings: Vec<MeaningData>,
    /// 동의어 목록 (중복 제거, 순서 유지)
    pub synonyms: Vec<String>,
}

/// `word`에 대한 카드 데이터를 조회한다.
/// 분할/폴백 매칭된 표제어(headword) 기준으로 조회한다 (정확 일치와 동일).
/// 항목이 하나도 없으면 `None`.
#[cfg(feature = "db")]
pub fn fetch_entry(conn: &Connection, word: &str) -> Option<EntryData> {
    // 1) headword가 정확히 매칭되는 entries
    let entry_ids: Vec<i64> = {
        let mut stmt = conn
            .prepare("SELECT id FROM entries WHERE headword = ?")
            .ok()?;
        let rows = stmt.query_map([word], |r| r.get::<_, i64>(0)).ok()?;
        rows.collect::<Result<Vec<i64>, _>>().ok()?
    };
    if entry_ids.is_empty() {
        return None;
    }

    // 2) 품사 (DISTINCT)
    let mut pos: Vec<String> = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT DISTINCT part_of_speech FROM entries WHERE headword = ? AND part_of_speech IS NOT NULL AND part_of_speech != ''")
            .ok()?;
        let rows = stmt.query_map([word], |r| r.get::<_, String>(0)).ok()?;
        for row in rows {
            if let Ok(p) = row {
                if !pos.contains(&p) {
                    pos.push(p);
                }
            }
        }
    }

    // 3) 뜻 (senses) — entry_id로 연결, id 순 정렬
    let mut meanings: Vec<MeaningData> = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT s.id, s.definition FROM senses s JOIN entries e ON s.entry_id = e.id WHERE e.headword = ? ORDER BY s.id")
            .ok()?;
        let rows = stmt.query_map([word], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        }).ok()?;
        for row in rows {
            if let Ok((sense_id, definition)) = row {
                let example: Option<String> = conn
                    .query_row(
                        "SELECT text FROM sense_examples WHERE sense_id = ? AND text IS NOT NULL AND text != '' LIMIT 1",
                        [sense_id],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()
                    .unwrap_or(None);
                meanings.push(MeaningData { definition, example });
            }
        }
    }

    // 4) 동의어 (중복 제거, 순서 유지) — sense_relations(유의어) + extract_relations
    let mut synonyms: Vec<String> = Vec::new();
    {
        // sense_relations 유의어 + extract_relations 유의어 — headword의 모든 sense의 관계
        let mut stmt = conn
            .prepare("SELECT DISTINCT r.lemma FROM sense_relations r WHERE r.type = '유의어' AND r.sense_id IN (SELECT s.id FROM senses s JOIN entries e ON s.entry_id = e.id WHERE e.headword = ?)")
            .ok()?;
        let rows = stmt.query_map([word], |r| r.get::<_, String>(0)).ok()?;
        for row in rows {
            if let Ok(lemma) = row {
                if lemma != word && !synonyms.contains(&lemma) {
                    synonyms.push(lemma);
                }
            }
        }
    }
    {
        let mut stmt = conn
            .prepare("SELECT lemma FROM extract_relations WHERE headword = ?")
            .ok()?;
        let rows = stmt.query_map([word], |r| r.get::<_, String>(0)).ok()?;
        for row in rows {
            if let Ok(lemma) = row {
                if lemma != word && !synonyms.contains(&lemma) {
                    synonyms.push(lemma);
                }
            }
        }
    }
    // 관계는 존재하지만 headword로 등록된 엔트리가 없는 동의어는 칩을 띄우지 않는다
    synonyms.retain(|lemma| exact_query(conn, lemma));

    Some(EntryData { word: word.to_string(), pos, meanings, synonyms })
}

/// 텍스트 → 카드 데이터 (or 분할 후보) 전체 조회
#[cfg(feature = "db")]
pub fn lookup_entry(conn: &Connection, word: &str) -> LookupResult {
    match lookup(conn, word) {
        LookupOutcome::Exact(w) | LookupOutcome::Fallback(w, _) => {
            let entry = fetch_entry(conn, &w);
            LookupResult {
                entry,
                candidates: None,
                matched_word: Some(w),
            }
        }
        LookupOutcome::Compound(cands) => {
            if cands.len() == 1 {
                let matched = cands[0].clone();
                let entry = fetch_entry(conn, &matched);
                return LookupResult {
                    entry,
                    candidates: None,
                    matched_word: Some(matched),
                };
            }
            LookupResult {
                entry: None,
                candidates: Some(cands),
                matched_word: None,
            }
        }
        LookupOutcome::NotFound => LookupResult {
            entry: None,
            candidates: None,
            matched_word: None,
        },
    }
}

/// 조회 결과(카드 데이터 또는 분할 후보 또는 없음) — 실 UI 상태
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupResult {
    pub entry: Option<EntryData>,
    /// 분할 후보 (후보가 2개 이상일 때 — 카드가 후보 목록 모드로 전환)
    pub candidates: Option<Vec<String>>,
    /// 정확/폴백 매칭된 표제어 (복합어 후보가 아닐 때만 Some)
    pub matched_word: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── candidate_fallbacks: 조사/어미 체인 ──

    #[test]
    fn particle_strip() {
        let cands = candidate_fallbacks("사과를");
        let words: Vec<&str> = cands.iter().map(|(w, _)| w.as_str()).collect();
        assert!(words.contains(&"사과"), "사과를 → 사과: {:?}", words);
    }

    #[test]
    fn ending_restore() {
        let cands = candidate_fallbacks("먹었다");
        let words: Vec<&str> = cands.iter().map(|(w, _)| w.as_str()).collect();
        assert!(words.contains(&"먹다"), "먹었다 → 먹다: {:?}", words);
    }

    #[test]
    fn ending_restore_고() {
        let cands = candidate_fallbacks("먹고");
        let words: Vec<&str> = cands.iter().map(|(w, _)| w.as_str()).collect();
        assert!(words.contains(&"먹다"), "먹고 → 먹다: {:?}", words);
    }

    #[test]
    fn dedupe_single_candidate() {
        let cands = candidate_fallbacks("사과를");
        assert_eq!(cands.len(), 1);
    }

    #[test]
    fn particle_min_2_chars() {
        // "사이" → "이"를 조사로 떼면 "사"(1자) → 제외
        let cands = candidate_fallbacks("사이");
        let words: Vec<&str> = cands.iter().map(|(w, _)| w.as_str()).collect();
        assert!(!words.contains(&"사"), "1자 stem 폐기: {:?}", words);
    }

    // ── compound_candidates_with: 순수 판정 ──

    #[test]
    fn compound_split_2_groups() {
        // "국제도시" — 국제·도시만 존재
        let cands = compound_candidates_with("국제도시", &|w| w == "국제" || w == "도시");
        assert_eq!(
            cands,
            vec!["국제", "도시"],
            "글자 수 동률 → 가나다순: {:?}",
            cands
        );
    }

    #[test]
    fn compound_split_min_2_char_groups() {
        // "사과상자" — 최소 2자 그룹이라 [사과,상자]만 가능
        let cands = compound_candidates_with("사과상자", &|w| w == "사과" || w == "상자");
        assert_eq!(cands, vec!["사과", "상자"]);
    }

    #[test]
    fn compound_split_dedupe_across_splits() {
        // "사과상자먹고" (6자) — [사과,상자,먹고]/[사과상자,먹고]/[사과,상자먹고]
        // 존재: 사과, 상자 — 같은 그룹은 한 번만
        let cands = compound_candidates_with("사과상자먹고", &|w| w == "사과" || w == "상자");
        assert_eq!(cands, vec!["사과", "상자"], "중복 제거: {:?}", cands);
    }

    #[test]
    fn compound_split_word_order_tie() {
        // 국제사과도시 (6자) — 존재: 국제, 사과, 도시 — 같은 길이(2자) 가나다순
        let cands = compound_candidates_with("국제사과도시", &|w| {
            w == "국제" || w == "사과" || w == "도시"
        });
        assert_eq!(
            cands,
            vec!["국제", "도시", "사과"],
            "글자 수 동률 → 가나다순: {:?}",
            cands
        );
    }

    #[test]
    fn sort_by_count_desc_then_hangul_order() {
        // "국제사과도시" (6자) — 존재: 4자 후보 3개 + 2자 후보 3개
        // 규칙: 글자 수 *많은* 순 (4자 → 2자), 같은 길이는 가나다순
        let cands = compound_candidates_with("국제사과도시", &|w| {
            w == "국제" || w == "도시" || w == "사과"
                || w == "국제사과" || w == "국제도시" || w == "사과도시"
        });
        assert_eq!(
            cands,
            vec!["국제사과", "사과도시", "국제", "도시", "사과"],
            "count desc → 2자 가나다순: {:?}",
            cands
        );
    }

    #[test]
    fn compound_single_char_excluded() {
        let cands = compound_candidates_with("사과상자", &|w| {
            w == "상" || w == "사과상자" || w == "사과" || w == "상자"
        });
        assert!(!cands.contains(&"상".to_string()), "1자 그룹 기각: {:?}", cands);
        assert!(cands.contains(&"사과".to_string()));
        assert!(cands.contains(&"상자".to_string()));
    }

    #[test]
    fn no_split_for_short_words() {
        let cands = compound_candidates_with("외사", &|_| true);
        assert!(cands.is_empty());
        let cands = compound_candidates_with("외사과", &|_| true);
        assert!(cands.is_empty());
    }

    // ── lookup_pure: 계약 검증 ──

    #[test]
    fn exact_wins() {
        let outcome = lookup_pure("사과", true, &|_| true, &|_| true);
        assert_eq!(outcome, LookupOutcome::Exact("사과".to_string()));
    }

    #[test]
    fn fallback_via_particle_wins() {
        let outcome = lookup_pure("사과를", false, &|w| w == "사과", &|_| false);
        assert_eq!(outcome, LookupOutcome::Fallback("사과".to_string(), "조사 제거"));
    }

    #[test]
    fn fallback_via_ending_wins() {
        let outcome = lookup_pure("먹었다", false, &|w| w == "먹다", &|_| false);
        assert_eq!(outcome, LookupOutcome::Fallback("먹다".to_string(), "어미 복원"));
    }

    #[test]
    fn compound_after_all_failures() {
        let outcome = lookup_pure("국제도시", false, &|_| false, &|w| w == "국제" || w == "도시");
        match outcome {
            LookupOutcome::Compound(ws) => {
                assert!(!ws.is_empty());
                assert!(ws.contains(&"국제".to_string()));
                assert!(ws.contains(&"도시".to_string()));
            }
            other => panic!("compound expected, got {:?}", other),
        }
    }

    #[test]
    fn not_found_when_everything_fails() {
        let outcome = lookup_pure("없는단어", false, &|_| false, &|_| false);
        assert_eq!(outcome, LookupOutcome::NotFound);
    }

    // ── matched_words 헬퍼 ──

    #[test]
    fn matched_words_mapping() {
        let outcome = LookupOutcome::Fallback("먹다".to_string(), "어미 복원");
        assert_eq!(outcome.matched_words(), vec!["먹다".to_string()]);
        assert_eq!(LookupOutcome::NotFound.matched_words(), Vec::<String>::new());
    }
}

// ── db 피처 테스트 (Toolchain 복구 후 — bundled sqlite3 빌드 필요) ──
#[cfg(all(feature = "db", test))]
mod db_tests {
    use super::*;
    use rusqlite::Connection;

    fn test_conn(words: &[&str]) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE entries (id INTEGER PRIMARY KEY, headword TEXT, part_of_speech TEXT);
             CREATE TABLE senses (id INTEGER PRIMARY KEY, entry_id INTEGER, sense_no TEXT, definition TEXT);
             CREATE TABLE sense_examples (sense_id INTEGER, type TEXT, text TEXT);
             CREATE TABLE sense_relations (sense_id INTEGER, type TEXT, lemma TEXT, homonym_number TEXT);
             CREATE TABLE extract_relations (headword TEXT, lemma TEXT, sense TEXT, source TEXT);",
        )
        .unwrap();
        for (i, w) in words.iter().enumerate() {
            conn.execute(
                "INSERT INTO entries (id, headword, part_of_speech) VALUES (?, ?, '명사')",
                rusqlite::params![i as i64 + 1, w],
            )
            .unwrap();
        }
        conn
    }

    #[test]
    fn exact_query_hit() {
        let conn = test_conn(&["사과", "먹다"]);
        assert!(exact_query(&conn, "사과"));
        assert!(!exact_query(&conn, "바나나"));
    }

    #[test]
    fn lookup_fallback_via_particle() {
        let conn = test_conn(&["사과"]);
        match lookup(&conn, "사과를") {
            LookupOutcome::Fallback(w, _) => assert_eq!(w, "사과"),
            other => panic!("fallback expected, got {:?}", other),
        }
    }

    #[test]
    fn compound_against_db() {
        let conn = test_conn(&["국제", "도시", "사과상자"]);
        let cands = compound_candidates(&conn, "국제도시");
        assert!(cands.contains(&"국제".to_string()));
        assert!(cands.contains(&"도시".to_string()));
    }

    #[test]
    fn fetch_entry_collects_meanings_and_synonyms() {
        let conn = test_conn(&["사과", "배"]);
        conn.execute(
            "INSERT INTO senses (id, entry_id, sense_no, definition) VALUES (1, 1, '1', '과일의 하나.')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO sense_examples (sense_id, type, text) VALUES (1, '대화', '사과를 먹었다.')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO sense_relations (sense_id, type, lemma, homonym_number) VALUES (1, '유의어', '배', '0')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO extract_relations (headword, lemma, sense, source) VALUES ('사과', '배', NULL, 'kaikki-kowikt')",
            [],
        )
        .unwrap();

        let entry = fetch_entry(&conn, "사과").expect("entry should exist");
        assert_eq!(entry.word, "사과");
        assert_eq!(entry.pos, vec!["명사".to_string()]);
        assert_eq!(entry.meanings.len(), 1);
        assert_eq!(entry.meanings[0].definition, "과일의 하나.");
        assert_eq!(entry.meanings[0].example.as_deref(), Some("사과를 먹었다."));
        assert_eq!(entry.synonyms, vec!["배".to_string()], "dedupe across sources: {:?}", entry.synonyms);

        // 유의어가 자기 자신인 건 제외
        let conn2 = test_conn(&["사과"]);
        conn2.execute(
            "INSERT INTO senses (id, entry_id, sense_no, definition) VALUES (1, 1, '1', '과일의 하나.')",
            [],
        )
        .unwrap();
        conn2.execute(
            "INSERT INTO sense_relations (sense_id, type, lemma, homonym_number) VALUES (1, '유의어', '사과', '0')",
            [],
        )
        .unwrap();
        let entry2 = fetch_entry(&conn2, "사과").expect("entry should exist");
        assert!(entry2.synonyms.is_empty(), "self-synonyms excluded: {:?}", entry2.synonyms);
    }

    #[test]
    fn unregistered_synonym_lemma_is_excluded() {
        let conn = test_conn(&["사과"]);
        conn.execute("INSERT INTO senses (id, entry_id, sense_no, definition) VALUES (1, 1, '1', '과일의 하나.')", []).unwrap();
        conn.execute("INSERT INTO sense_relations (sense_id, type, lemma, homonym_number) VALUES (1, '유의어', '미등록어', '0')", []).unwrap();
        conn.execute("INSERT INTO extract_relations (headword, lemma, sense, source) VALUES ('사과', '미등록어', NULL, 'kaikki-kowikt')", []).unwrap();
        let entry = fetch_entry(&conn, "사과").expect("entry should exist");
        assert!(entry.synonyms.is_empty(), "unregistered synonym lemma must be filtered out: {:?}", entry.synonyms);
    }

    #[test]
    fn fetch_entry_returns_none_for_missing_word() {
        let conn = test_conn(&["사과"]);
        assert!(fetch_entry(&conn, "없는단어").is_none());
    }
}
