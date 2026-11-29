#!/usr/bin/env python3
"""의미들 (Uimideul) — 시드 DB 조회 프로토타입.

SQLite 시드 DB에서 단어를 조회해 의미·예문·유의어를 출력한다.
정확 일치 실패 시 조사 제거 → 어미 복원 폴백으로 재조회한다.

사용: python tools/lookup_dict.py <db 경로> <단어>
"""
import sqlite3
import sys
import json

# 조사 — 긴 것부터 검사한다 ("께서" > "은"처럼 앞에 있는 걸 우선)
PARTICLES = [
    "께서", "처럼", "부터", "까지", "조차", "마저", "에서",
    "에게", "한테", "으로", "지만", "로", "와", "과", "께",
    "은", "는", "의", "이", "가", "을", "를", "에", "만", "도",
]

# 어미 — 긴 것부터 검사 ("었어" > "었다" 가 되므로 긴 것 먼저)
ENDINGS = [
    "었다", "았다", "였다", "었어", "았어", "였어",
    "으면", "는다", "ㄴ다", "고",
]


def exact_query(conn, word):
    return conn.execute(
        'SELECT id, word, pos, pronunciation, origin FROM entries WHERE word = ?',
        (word,),
    ).fetchall() or None


def candidate_fallbacks(word):
    """정확 조회 실패 시의 후보 생성기 — 조사 제거 → 어미 복원 (순서 고정)."""
    seen = set()

    def emit(candidate, strategy):
        candidate = candidate.strip()
        if not candidate or len(candidate) < 1 or candidate in seen:
            return
        seen.add(candidate)
        yield candidate, strategy

    # 1) 조사 제거 — 긴 것부터 시도 (후보 길이 2자 이상)
    for p in PARTICLES:
        if word.endswith(p):
            stem = word[:-len(p)]
            if len(stem) >= 2:
                yield from emit(stem, f'조사 제거 ("{p}" 제거)')

    # 2) 어미 복원 — 어미 제거 + "다" 복원
    for suf in ENDINGS:
        if word.endswith(suf):
            stem = word[:-len(suf)]
            if stem:
                yield from emit(stem + "다", f'어미 제거+복원 ("{suf}" 제거 → "다" 복원)')


def fetch(conn, word):
    """정확 일치를 우선하고, 실패 시 조사/어미 폴백으로 재조회한다.

    반환: (strategy, rows, matched_word)
    """
    rows = exact_query(conn, word)
    if rows:
        return "정확 일치", rows, word

    for candidate, strategy in candidate_fallbacks(word):
        rows = exact_query(conn, candidate)
        if rows:
            return strategy, rows, candidate

    return "폴백 실패", None, None


def print_entry(conn, entry_id, word, pos, pron, origin):
    print(f'=== {word} ({source_pos(pos, pron, origin)}) ===')
    senses = conn.execute(
        'SELECT sense_no, pos, definition, examples FROM senses WHERE entry_id = ? ORDER BY sense_no',
        (entry_id,),
    ).fetchall()
    for i, (sense_no, s_pos, definition, examples_json) in enumerate(senses, 1):
        examples = json.loads(examples_json or '[]')
        print(f'  [{i}] sense_no={sense_no} pos={s_pos}')
        print(f'      뜻: {definition}')
        for ex in examples:
            print(f'      용례: {ex}')
        syns = conn.execute(
            "SELECT DISTINCT target_word FROM relations WHERE source_entry_id = ? AND sense_no = ? AND rel_type IN ('동의어', '비슷한말', '유의어')",
            (entry_id, sense_no),
        ).fetchall()
        if syns:
            print(f'      유의어: {", ".join(w for (w,) in syns)}')
        antin = conn.execute(
            "SELECT DISTINCT target_word FROM relations WHERE source_entry_id = ? AND sense_no = ? AND rel_type = '반대말'",
            (entry_id, sense_no),
        ).fetchall()
        if antin:
            print(f'      반대말: {", ".join(w for (w,) in antin)}')


def main():
    db_path, word = sys.argv[1], sys.argv[2]
    conn = sqlite3.connect(db_path)

    strategy, rows, matched = fetch(conn, word)

    if strategy == "폴백 실패":
        print(f'"{word}" — 항목 없음 (정확 조회 + 조사/어미 폴백 전부 실패)')
        return

    if strategy != "정확 일치":
        print(f'"{word}" — 정확 조회 실패, {strategy} → "{matched}"로 재조회')

    for entry_id, w, pos, pron, origin in rows:
        print_entry(conn, entry_id, w, pos, pron, origin)


def source_pos(pos, pron, origin):
    parts = []
    if pos:
        parts.append(f'품사: {pos}')
    if pron:
        parts.append(f'발음: {pron}')
    if origin:
        parts.append(f'원어: {origin}')
    return ' · '.join(parts) if parts else '정보 없음'


if __name__ == '__main__':
    main()
