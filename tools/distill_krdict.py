#!/usr/bin/env python3
"""한국어기초사전 공식 전체 덤프 (XML) → 정제 코퍼스 SQLite 변환 스크립트.

입력: data/전체 내려받기_한국어기초사전_xml_20261119.zip
출력: data/ko_dict.db (untracked — 저장소에 커밋하지 말 것)

원본은 건드리지 않는다. zip 청크는 scratch temp dir로 풀고 파싱 후 삭제.
krdict 덤프는 제어문자(0x08 등)를 포함할 수 있어 같은 전처리 규칙 적용
(tools/seed_dict.py와 동일): 바이트 읽기 → 제어문자 공백 치환 temp 파일 → ET.iterparse.
"""
import argparse
import io
import os
import re
import shutil
import sqlite3
import sys
import tempfile
import zipfile
import xml.etree.ElementTree as ET
from pathlib import Path

RE_CONTROL = re.compile(rb"[\x00-\x08\x0b\x0c\x0e-\x1f]")

SRC_ZIP_DEFAULT = "data/전체 내려받기_한국어기초사전_xml_20261119.zip"
OUT_DB_DEFAULT = "data/ko_dict.db"


def ensure_scratch_dir(parent):
    tmp = Path(tempfile.mkdtemp(prefix="krdict_distill_", dir=parent))
    return tmp


def feat_val(elem, att):
    f = elem.find(f"feat[@att='{att}']")
    return f.get("val") if f is not None else None


def preprocess_xml_bytes(path):
    """제어문자 치환이 필요하면 temp 파일을 만들고 그 경로를 반환, 아니면 원본 경로."""
    with open(path, "rb") as f:
        raw = f.read()
    if not RE_CONTROL.search(raw):
        return str(path), None
    tmp = tempfile.NamedTemporaryFile(suffix=".xml", delete=False, prefix="krdict_clean_")
    cleaned = RE_CONTROL.sub(b" ", raw)
    tmp.write(cleaned)
    tmp.close()
    print(f"[전처리] {Path(path).name}: 제어문자 {len(RE_CONTROL.findall(raw))}개를 공백으로 치환", file=sys.stderr)
    return tmp.name, tmp.name


def main():
    ap = argparse.ArgumentParser(description="krdict 공식 전체 XML 덤프 → 정제 SQLite")
    ap.add_argument("--src", default=SRC_ZIP_DEFAULT, help="source zip path")
    ap.add_argument("--out", default=OUT_DB_DEFAULT, help="output SQLite path")
    ap.add_argument("--scratch", default=None, help="scratch dir for temp XML; default: env or system temp")
    args = ap.parse_args()

    src = Path(args.src)
    if not src.exists():
        print(f"source not found: {src}", file=sys.stderr)
        sys.exit(1)

    scratch = args.scratch or os.environ.get("TMPDIR") or tempfile.gettempdir()
    if not os.path.isdir(scratch):
        scratch = tempfile.gettempdir()
    out_db = Path(args.out)

    # 새 DB로 시작(기존 삭제 안 함 — 확인 후 덮어쓰기)
    out_db.parent.mkdir(parents=True, exist_ok=True)
    if out_db.exists():
        print(f"output exists: {out_db} — pass --force to overwrite", file=sys.stderr)
        sys.exit(2)

    con = sqlite3.connect(str(out_db))
    cur = con.cursor()
    cur.executescript("""
        CREATE TABLE entries (
            id              INTEGER PRIMARY KEY,
            entry_id        TEXT,
            headword        TEXT NOT NULL,
            homonym_number  TEXT,
            part_of_speech  TEXT,
            vocabulary_level TEXT,
            semantic_category TEXT
        );
        CREATE UNIQUE INDEX idx_entries_hw ON entries(headword, homonym_number);
        CREATE TABLE senses (
            id        INTEGER PRIMARY KEY,
            entry_id  INTEGER NOT NULL REFERENCES entries(id),
            sense_no  TEXT,
            definition TEXT NOT NULL
        );
        CREATE TABLE sense_examples (
            sense_id INTEGER NOT NULL REFERENCES senses(id),
            type     TEXT,
            text     TEXT NOT NULL
        );
        CREATE INDEX idx_examples_sense ON sense_examples(sense_id);
        CREATE TABLE sense_en (
            sense_id  INTEGER NOT NULL REFERENCES senses(id),
            lemma     TEXT,
            definition TEXT
        );
        CREATE INDEX idx_sense_en_sense ON sense_en(sense_id);
        CREATE TABLE sense_relations (
            sense_id         INTEGER NOT NULL REFERENCES senses(id),
            type             TEXT NOT NULL,
            lemma            TEXT NOT NULL,
            homonym_number   TEXT
        );
        CREATE INDEX idx_relations_sense ON sense_relations(sense_id);
    """)

    total = {"entries": 0, "senses": 0, "examples": 0, "en": 0, "relations": 0}

    with zipfile.ZipFile(src) as zf:
        for name in zf.namelist():
            print(f"== chunk {name} ==")
            with zf.open(name, "r") as f:
                raw = f.read()
            if RE_CONTROL.search(raw):
                tmp = tempfile.NamedTemporaryFile(suffix=".xml", delete=False, prefix="krdict_clean_", dir=scratch)
                tmp.write(RE_CONTROL.sub(b" ", raw))
                tmp.close()
                parse_path = tmp.name
                if len(RE_CONTROL.findall(raw)) > 0:
                    print(f"[전처리] {name}: 제어문자 {len(RE_CONTROL.findall(raw))}개", file=sys.stderr)
            else:
                tmp = tempfile.NamedTemporaryFile(suffix=".xml", delete=False, dir=scratch)
                tmp.write(raw)
                tmp.close()
                parse_path = tmp.name
            tmp_path_used = parse_path
            try:
                tree = ET.parse(parse_path)
                root = tree.getroot()
                for e in root.iter("LexicalEntry"):
                    lemma = e.find("Lemma")
                    hw = feat_val(lemma, "writtenForm") if lemma is not None else None
                    if not hw:
                        continue
                    hn = feat_val(e, "homonym_number")
                    pos = feat_val(e, "partOfSpeech")
                    lvl = feat_val(e, "vocabularyLevel")
                    cat = feat_val(e, "semanticCategory")
                    entry_id = e.get("val") if e.get("att") == "id" else None
                    cur.execute(
                        "INSERT OR REPLACE INTO entries (id, entry_id, headword, homonym_number, part_of_speech, vocabulary_level, semantic_category) VALUES (NULL, ?, ?, ?, ?, ?, ?)",
                        (entry_id, hw, hn, pos, lvl, cat),
                    )
                    entry_row_id = cur.lastrowid
                    total["entries"] += 1
                    for se in e.findall("Sense"):
                        sense_no = se.get("id")
                        definition = feat_val(se, "definition")
                        cur.execute(
                            "INSERT INTO senses (entry_id, sense_no, definition) VALUES (?, ?, ?)",
                            (entry_row_id, sense_no, definition),
                        )
                        sense_id = cur.lastrowid
                        total["senses"] += 1
                        for ex in se.findall("SenseExample"):
                            typ = feat_val(ex, "type")
                            # example feat may repeat (type=대화 has 2 example feats)
                            for f in ex.findall("feat[@att='example']"):
                                val = f.get("val")
                                if not val:
                                    continue
                                cur.execute(
                                    "INSERT INTO sense_examples (sense_id, type, text) VALUES (?, ?, ?)",
                                    (sense_id, typ, val),
                                )
                                total["examples"] += 1
                        for eq in se.findall("Equivalent"):
                            lang = feat_val(eq, "language")
                            if lang == "영어":
                                lemma_en = feat_val(eq, "lemma")
                                def_en = feat_val(eq, "definition")
                                cur.execute(
                                    "INSERT INTO sense_en (sense_id, lemma, definition) VALUES (?, ?, ?)",
                                    (sense_id, lemma_en, def_en),
                                )
                                total["en"] += 1
                        for sr in se.findall("SenseRelation"):
                            typ = feat_val(sr, "type")
                            lem = feat_val(sr, "lemma")
                            hn2 = feat_val(sr, "homonymNumber")
                            if lem:
                                cur.execute(
                                    "INSERT INTO sense_relations (sense_id, type, lemma, homonym_number) VALUES (?, ?, ?, ?)",
                                    (sense_id, typ, lem, hn2),
                                )
                                total["relations"] += 1
            finally:
                try:
                    os.unlink(tmp_path_used)
                except OSError:
                    pass
            con.commit()

    con.execute("CREATE INDEX IF NOT EXISTS idx_entries_hw ON entries(headword)")
    con.commit()
    con.close()
    print(f"done: {out_db}")
    print(f"entries={total['entries']} senses={total['senses']} examples={total['examples']} en={total['en']} relations={total['relations']}")


if __name__ == "__main__":
    main()
