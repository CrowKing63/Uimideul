#!/usr/bin/env python3
"""의미들 (Uimideul) — 사전 XML 시드 데이터 생성 프로토타입.

stdict / opendict / krdict XML 청크 하나를 SQLite 시드 DB로 변환한다.
스키마: docs/research-dictionary-sources.md §5.1

사용:
    python tools/seed_dict.py <stdict|opendict|krdict> <XML 경로> <출력 DB> [--limit N]

    --limit N: N개 항목만 파싱하는 빠른 표본 실행 (기본: 전체)
"""
import sqlite3
import sys
import argparse
import json
import time
import contextlib
import io
import os
import re
import tempfile
import xml.etree.ElementTree as ET

# XML 1.0 규격 위반 제어문자 (허용: #x9 #xA #xD #x20-#xD7FF …). 원본 덤프에 섞여 있다
# (krdict 001.xml의 0x08 한 줄에서 실측 오류).
BAD_CHARS = re.compile(rb"[\x00-\x08\x0b\x0c\x0e-\x1f]")

@contextlib.contextmanager
def _sanitized_xml(xml_path):
    """XML 1.0 위반 제어문자를 공백으로 치환한 temp 파일을 yield한다.

    문제 없는 파일은 원본 경로를 그대로 yield한다(temp 생성 안 함).
    작업 종료(finally) 시 temp 파일을 삭제한다. 원본 파일은 손대지 않는다.
    """
    with io.open(xml_path, "rb") as f:
        data = f.read()
    bad = len(BAD_CHARS.findall(data))
    if bad == 0:
        yield xml_path
        return
    tempfile_path = None
    try:
        with tempfile.NamedTemporaryFile(prefix="uimideul-seed-", suffix=".xml", delete=False) as tmp:
            tmp.write(BAD_CHARS.sub(b" ", data))
            tmp.flush()
            tempfile_path = tmp.name
        print(f"[전처리] {os.path.basename(xml_path)}: 제어문자 {bad}개를 공백으로 치환", file=sys.stderr)
        yield tempfile_path
    finally:
        if tempfile_path is not None:
            try:
                os.unlink(tempfile_path)
            except OSError:
                pass

SCHEMA = """
CREATE TABLE IF NOT EXISTS entries (
    id INTEGER PRIMARY KEY,
    word TEXT NOT NULL,
    lang TEXT NOT NULL,          -- 'ko' (영어 범위 밖)
    pos TEXT,
    pronunciation TEXT,
    origin TEXT,
    source TEXT                  -- 'stdict' | 'opendict' | 'krdict'
);
CREATE TABLE IF NOT EXISTS senses (
    id INTEGER PRIMARY KEY,
    entry_id INTEGER NOT NULL REFERENCES entries(id),
    sense_no TEXT,
    pos TEXT,
    definition TEXT,
    examples TEXT,               -- JSON 배열
    source TEXT
);
CREATE TABLE IF NOT EXISTS relations (
    id INTEGER PRIMARY KEY,
    source_entry_id INTEGER NOT NULL,
    sense_no TEXT,
    rel_type TEXT NOT NULL,
    target_word TEXT NOT NULL,
    target_code TEXT,
    source TEXT
);
CREATE INDEX IF NOT EXISTS idx_word ON entries(word, lang);
CREATE INDEX IF NOT EXISTS idx_sense_entry ON senses(entry_id);
CREATE INDEX IF NOT EXISTS idx_rel_src ON relations(source_entry_id);
CREATE INDEX IF NOT EXISTS idx_rel_target ON relations(target_word);
"""


def text_of(elem):
    """CDATA 포함 텍스트 추출 (CDATA는 ET에서 plain str로 파싱됨)."""
    if elem is None:
        return None
    return (elem.text or "").strip() or None


def val_of(feat):
    """krdict <feat att='...' val='...'> — 값 추출."""
    if feat is None:
        return None
    return (feat.get("val") or "").strip() or None


def feat_val(elem, att):
    """elem 하위 첫번째 feat (att=...) 의 val 반환."""
    if elem is None:
        return None
    for feat in elem.iter("feat"):
        if feat.get("att") == att:
            v = val_of(feat)
            if v:
                return v
    return None


def feat_vals(elem, att):
    """elem 하위 모든 feat (att=...) 의 val 목록."""
    out = []
    if elem is None:
        return out
    for feat in elem.iter("feat"):
        if feat.get("att") == att:
            v = val_of(feat)
            if v:
                out.append(v)
    return out


# ─── stdict (표준국어대사전) ────────────────────────────────────────────────

def parse_stdict_item(item):
    """-> (entry, senses[]) ; senses = {sense_no, pos, definition, examples, relations[]}"""
    word_info = item.find("word_info")
    word = text_of(word_info.find("word")) if word_info is not None else None
    if not word:
        return None

    orig = None
    if word_info is not None:
        orig_info = word_info.find("original_language_info")
        if orig_info is not None:
            orig = text_of(orig_info.find("original_language"))

    pron = None
    if word_info is not None:
        pron = text_of(word_info.find("pronunciation_info/pronunciation"))

    pos = None
    senses = []
    if word_info is not None:
        pos_elem = word_info.find("pos_info/pos")
        if pos_elem is not None:
            pos = text_of(pos_elem)
        for comm in word_info.iter("comm_pattern_info"):
            for sense in comm.findall("sense_info"):
                s_data = {
                    "sense_no": text_of(sense.find("sense_code")),
                    "definition": text_of(sense.find("definition")),
                    "examples": [],
                    "relations": [],
                }
                ex_info = sense.find("example_info")
                if ex_info is not None:
                    for ex in ex_info.iter("example"):
                        t = (ex.text or "").strip()
                        if t:
                            s_data["examples"].append(t)
                for li in sense.iter("lexical_info"):
                    target = text_of(li.find("word"))
                    rtype = text_of(li.find("type"))
                    if not target or not rtype:
                        continue
                    s_data["relations"].append({
                        "rel_type": rtype,
                        "target_word": target,
                        "target_code": text_of(li.find("link_target_code")),
                    })
                senses.append(s_data)

    return (
        {"word": word, "pos": pos, "pronunciation": pron, "origin": orig},
        senses,
    )


# ─── opendict (우리말샘) ─────────────────────────────────────────────────────

def parse_opendict_item(item):
    word_info = item.find("wordInfo")
    word = text_of(word_info.find("word")) if word_info is not None else None
    if not word:
        return None

    pron = None
    if word_info is not None:
        pron = text_of(word_info.find("pronunciation_info/pronunciation"))

    group_code = text_of(item.find("group_code")) or ""
    senses = []
    for sense_info in item.iter("senseInfo"):
        sense_no = text_of(sense_info.find("sense_no"))
        s_data = {
            "sense_no": f"{group_code}:{sense_no}" if group_code and sense_no else sense_no,
            "pos": text_of(sense_info.find("pos")),
            "definition": text_of(sense_info.find("definition")),
            "examples": [],
            "relations": [],
        }
        ex_info = sense_info.find("example_info")
        if ex_info is not None:
            for ex in ex_info.iter("example"):
                t = (ex.text or "").strip()
                if t:
                    s_data["examples"].append(t)
        for r_info in sense_info.iter("relation_info"):
            target = text_of(r_info.find("word"))
            rtype = text_of(r_info.find("type"))
            if not target or not rtype:
                continue
            s_data["relations"].append({
                "rel_type": rtype,
                "target_word": target,
                "target_code": text_of(r_info.find("link_target_code")),
            })
        senses.append(s_data)

    return (
        {"word": word, "pos": None, "pronunciation": pron, "origin": None},
        senses,
    )


# ─── krdict (한국어기초사전) ─────────────────────────────────────────────────

def parse_krdict_entry(item):
    word = feat_val(item, "writtenForm")
    if not word:
        return None

    pos = feat_val(item, "partOfSpeech")
    pron = feat_val(item, "pronunciation")

    senses = []
    for sense in item.iter("Sense"):
        sense_no = (sense.get("val") or "").strip() or None
        s_data = {
            "sense_no": sense_no,
            "pos": None,  # sense 단위 품사는 없음 (표제어 단위 partOfSpeech)
            "definition": feat_val(sense, "definition"),
            "examples": [],
            "relations": [],
        }
        for se in sense.iter("SenseExample"):
            for ex in feat_vals(se, "example"):
                s_data["examples"].append(ex)
        for sr in sense.iter("SenseRelation"):
            rtype = feat_val(sr, "type")
            target = feat_val(sr, "lemma")
            if not target or not rtype:
                continue
            s_data["relations"].append({
                "rel_type": rtype,
                "target_word": target,
                "target_code": feat_val(sr, "id"),
            })
        senses.append(s_data)

    return (
        {"word": word, "pos": pos, "pronunciation": pron, "origin": None},
        senses,
    )


# ─── 공통 파이프라인 ─────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(description="사전 XML 시드 데이터 생성 (stdict/opendict/krdict)")
    parser.add_argument("source", choices=["stdict", "opendict", "krdict"])
    parser.add_argument("xml_path")
    parser.add_argument("db_path")
    parser.add_argument("--limit", type=int, default=None,
                        help="N개 항목만 파싱 (표본용)")
    args = parser.parse_args()

    source = args.source
    parse_fn = {"stdict": parse_stdict_item, "opendict": parse_opendict_item, "krdict": parse_krdict_entry}[source]
    target_tag = "LexicalEntry" if source == "krdict" else "item"

    t0 = time.time()
    conn = sqlite3.connect(args.db_path)
    conn.executescript(SCHEMA)
    for tbl in ("relations", "senses", "entries"):
        conn.execute(f"DELETE FROM {tbl}")

    n_entries = n_senses = n_relations = 0
    rel_types = {}

    with _sanitized_xml(args.xml_path) as xml_path:
        for event, elem in ET.iterparse(xml_path, events=("end",)):
            if elem.tag != target_tag:
                continue
            if args.limit and n_entries >= args.limit:
                break
            try:
                parsed = parse_fn(elem)
                if parsed is None:
                    continue
                entry, senses = parsed

                cur = conn.execute(
                    "INSERT INTO entries(word, lang, pos, pronunciation, origin, source) VALUES (?, 'ko', ?, ?, ?, ?)",
                    (entry["word"], entry["pos"], entry["pronunciation"], entry["origin"], source),
                )
                entry_id = cur.lastrowid
                n_entries += 1

                for s in senses:
                    cur = conn.execute(
                        "INSERT INTO senses(entry_id, sense_no, pos, definition, examples, source) VALUES (?, ?, ?, ?, ?, ?)",
                        (entry_id, s["sense_no"], s.get("pos"), s["definition"],
                         json.dumps(s["examples"], ensure_ascii=False), source),
                    )
                    n_senses += 1
                    for r in s["relations"]:
                        conn.execute(
                            "INSERT INTO relations(source_entry_id, sense_no, rel_type, target_word, target_code, source) VALUES (?, ?, ?, ?, ?, ?)",
                            (entry_id, s["sense_no"], r["rel_type"], r["target_word"], r["target_code"], source),
                        )
                        n_relations += 1
                        rel_types[r["rel_type"]] = rel_types.get(r["rel_type"], 0) + 1
            except Exception as e:
                print(f"[warn] item parse failed: {e}", file=sys.stderr)
            finally:
                elem.clear()

    conn.commit()
    conn.close()
    limited = f" (limit={args.limit}, 부분)" if args.limit else ""
    print(f"source: {source}")
    print(f"entries: {n_entries}{limited}")
    print(f"senses: {n_senses}")
    print(f"relations: {n_relations}")
    print("rel_types:", rel_types)
    print(f"elapsed: {time.time() - t0:.1f}s")


if __name__ == "__main__":
    main()
