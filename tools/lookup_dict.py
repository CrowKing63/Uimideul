#!/usr/bin/env python3
"""의미들 (Uimideul) — ko_core.db 조회 프로토타입.

src/lookup.rs의 ko_core 쿼리를 미러링한다: 정확 일치 → 조사 제거 → 어미 복원 폴백,
어의는 def_lang='ko'만 수집, 유의어 chip은 동의어+syn (미등록 target 제외).

사용: python tools/lookup_dict.py <db 경로> <단어>
"""
import sqlite3
import sys

PARTICLES = [
    "께서", "처럼", "부터", "까지", "조차", "마저", "에서",
    "에게", "한테", "으로", "지만", "로", "와", "과", "께",
    "은", "는", "의", "이", "가", "을", "를", "에", "만", "도",
]

ENDINGS = [
    "었다", "았다", "였다", "었어", "았어", "였어",
    "으면", "는다", "ㄴ다", "고",
]

POS_LABELS = {
    "noun": "명사", "verb": "동사", "adjective": "형용사", "adverb": "부사",
    "determiner": "관형사", "pronoun": "대명사", "interjection": "감탄사",
    "particle": "조사", "ending": "어미", "affix": "접사",
    "bound_noun": "의존 명사", "numeral": "수사", "aux_verb": "보조 동사",
    "aux_adj": "보조 형용사",
}


def exact_query(conn, word):
    return conn.execute(
        "SELECT 1 FROM entries WHERE headword = ? LIMIT 1", (word,)
    ).fetchone() is not None


def candidate_fallbacks(word):
    """정확 조회 실패 시의 후보 생성기 — 조사 제거 → 어미 복원 (순서 고정)."""
    seen = set()

    def emit(candidate, strategy):
        candidate = candidate.strip()
        if not candidate or candidate in seen:
            return
        seen.add(candidate)
        yield candidate, strategy

    for p in PARTICLES:
        if word.endswith(p):
            stem = word[:-len(p)]
            if len(stem) >= 2:
                yield from emit(stem, f'조사 제거 ("{p}" 제거)')

    for suf in ENDINGS:
        if word.endswith(suf):
            stem = word[:-len(suf)]
            if stem:
                yield from emit(stem + "다", f'어미 제거+복원 ("{suf}" 제거 → "다" 복원)')


def strip_relation_suffix(related):
    end = len(related)
    digit_start = end
    while digit_start > 0 and related[digit_start - 1].isdigit():
        digit_start -= 1
    if digit_start == end or digit_start == 0 or related[digit_start - 1] != "-":
        return related
    return related[:digit_start - 1].rstrip()


def fetch(conn, word):
    """정확 일치를 우선하고, 실패 시 조사/어미 폴백으로 재조회한다.

    반환: (strategy, matched_word)
    """
    if exact_query(conn, word):
        return "정확 일치", word

    for candidate, strategy in candidate_fallbacks(word):
        if exact_query(conn, candidate):
            return strategy, candidate

    return "폴백 실패", None


def pos_labels(conn, word):
    labels = []
    for (p,) in conn.execute(
        "SELECT DISTINCT pos FROM entries WHERE headword = ? "
        "AND pos IS NOT NULL AND pos != ''",
        (word,),
    ):
        label = POS_LABELS.get(p, p)
        if label not in labels:
            labels.append(label)
    return labels


def print_entry(conn, word):
    pos = " · ".join(pos_labels(conn, word)) or "품사 정보 없음"
    print(f"=== {word} ({pos}) ===")
    senses = conn.execute(
        "SELECT s.id, s.definition FROM senses s JOIN entries e ON s.entry_id = e.id "
        "WHERE e.headword = ? AND s.def_lang = 'ko' ORDER BY s.id",
        (word,),
    ).fetchall()
    for i, (sense_id, definition) in enumerate(senses, 1):
        print(f"  [{i}] 뜻: {definition}")
        ex = conn.execute(
            "SELECT source_text FROM examples WHERE sense_id = ? "
            "AND source_text IS NOT NULL AND source_text != '' LIMIT 1",
            (sense_id,),
        ).fetchone()
        if ex:
            print(f"      용례: {ex[0]}")
    syns = []
    for (related,) in conn.execute(
        "SELECT DISTINCT r.related FROM relations r JOIN entries e ON r.entry_id = e.id "
        "WHERE e.headword = ? AND r.type IN ('동의어', 'syn') ORDER BY r.related",
        (word,),
    ):
        check = strip_relation_suffix(related)
        if not check or check == word or related in syns:
            continue
        if exact_query(conn, check):
            syns.append(related)
    if syns:
        print(f"  유의어: {', '.join(syns)}")


def main():
    db_path, word = sys.argv[1], sys.argv[2]
    conn = sqlite3.connect(db_path)

    strategy, matched = fetch(conn, word)

    if strategy == "폴백 실패":
        print(f'"{word}" — 항목 없음 (정확 조회 + 조사/어미 폴백 전부 실패)')
        return

    if strategy != "정확 일치":
        print(f'"{word}" — 정확 조회 실패, {strategy} → "{matched}"로 재조회')

    print_entry(conn, matched)


if __name__ == "__main__":
    main()