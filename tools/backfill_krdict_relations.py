#!/usr/bin/env python3
"""한국어기초사전 공식 덤프 SenseRelation → ko_core.db relations 백필 스크립트.

입력: data/전체 내려받기_한국어기초사전_xml_20261119.zip
출력: data/ko_core.db (relations 테이블 — krdict 항목 행 대체 INSERT)

배경: ko_core 시드 때 krdict 덤프의 SenseRelation이 이관되지 않았다
(2026-12-09 실측: krdict 소스 relations 0행, 덤프 쪽 32,792행).
이 스크립트는 덤프를 다시 파싱해 ko_core 관계 어휘로 매핑해 삽입한다.
(docs/research-app-dictionary-integration.md §3.2, §7.7)

타입 매핑:
    유의어 → 동의어        참고어 → 참고 어휘
    작은말 → 하위어        큰말 → 상위어
    반대말·준말·본말·높임말·낮춤말·센말·여린말은 원명 통과
    (센말·여린말은 ko_core 대응 타입 없음 — 원명 보존, 손실 없음)

대상(related) 해석 cascade:
    raw strip → norm_target(merge_nikl_dumps.py 동일 규칙) → 공백 제거
    중 첫 headword 존재 형식을 저장. 미해결이면 norm_target 형식 저장
    (fetch_entry exact 검사가 쿼리 시 걸러냄).

부착: 덤프 항목 headword → krdict 소스 행 중 min(id).
    시드가 버린 headword(krdict 행 없음)의 관계는 폐기 — 실행 시 보고.

멱등성: 기존 krdict 항목 relations를 DELETE 후 재삽입.
"""
import argparse
import os
import re
import sqlite3
import sys
import tempfile
import time
import zipfile
import xml.etree.ElementTree as ET
from pathlib import Path

RE_CONTROL = re.compile(rb"[\x00-\x08\x0b\x0c\x0e-\x1f]")
RE_HOMOGRAPH = re.compile(r"\d{2,3}$")

TYPE_MAP = {
    "유의어": "동의어",
    "참고어": "참고 어휘",
    "작은말": "하위어",
    "큰말": "상위어",
}

SRC_ZIP_DEFAULT = "data/전체 내려받기_한국어기초사전_xml_20261119.zip"
DB_DEFAULT = "data/ko_core.db"


def feat_val(elem, att):
    f = elem.find(f"feat[@att='{att}']")
    return f.get("val") if f is not None else None


def strip_homograph(w):
    m = RE_HOMOGRAPH.search(w)
    if m:
        base = w[:m.start()]
        if base and not base[-1].isdigit():
            return base
    return w


def norm_headword(w):
    w = re.sub(r"\s+", " ", w.strip()).replace("^", "")
    return strip_homograph(w)


def norm_target(w):
    if not w:
        return None
    w = w.strip().replace("^", "")
    w = re.sub(r"「[^」]*」", "", w)
    w = re.sub(r"\([^)]*\)", "", w)
    w = re.sub(r"（[^）]*）", "", w)
    w = strip_homograph(w)
    w = re.sub(r"\s+", " ", w).strip()
    return w or None


def parse_dump(src_zip, scratch):
    relations = []
    headwords = set()
    parse_path = os.path.join(scratch, "krdict_backfill_tmp.xml")
    with zipfile.ZipFile(src_zip) as zf:
        names = sorted(zf.namelist(), key=lambda n: int(n.split("_")[0]))
        for name in names:
            with zf.open(name, "r") as f:
                raw = f.read()
            with open(parse_path, "wb") as f:
                f.write(RE_CONTROL.sub(b" ", raw))
            try:
                root = ET.parse(parse_path).getroot()
                for e in root.iter("LexicalEntry"):
                    lemma = e.find("Lemma")
                    hw = feat_val(lemma, "writtenForm") if lemma is not None else None
                    hw = (hw or "").strip()
                    if not hw:
                        continue
                    headwords.add(hw)
                    for se in e.findall("Sense"):
                        for sr in se.findall("SenseRelation"):
                            typ = feat_val(sr, "type") or ""
                            lem = (feat_val(sr, "lemma") or "").strip()
                            if not lem:
                                continue
                            relations.append((hw, typ, lem))
            finally:
                try:
                    os.unlink(parse_path)
                except OSError:
                    pass
    return relations, headwords


def main():
    ap = argparse.ArgumentParser(description="krdict 덤프 SenseRelation → ko_core relations 백필")
    ap.add_argument("--src", default=SRC_ZIP_DEFAULT, help="source zip path")
    ap.add_argument("--db", default=DB_DEFAULT, help="ko_core.db path")
    ap.add_argument("--scratch", default=None, help="temp dir; default: env TMPDIR or system temp")
    ap.add_argument("--dry-run", action="store_true", help="DB write skip, stats only")
    args = ap.parse_args()

    t0 = time.time()
    src = Path(args.src)
    if not src.exists():
        sys.exit(f"source not found: {src}")
    db = Path(args.db)
    if not db.exists():
        sys.exit(f"db not found: {db}")
    scratch = args.scratch or os.environ.get("TMPDIR") or tempfile.gettempdir()
    if not os.path.isdir(scratch):
        scratch = tempfile.gettempdir()

    relations, dump_headwords = parse_dump(src, scratch)
    print(f"dump parse: {len(dump_headwords)} headwords, {len(relations)} relation rows (non-empty lemma)", flush=True)

    con = sqlite3.connect(str(db))
    cur = con.cursor()

    krdict_ids = {}
    for (eid, hw) in cur.execute("SELECT id, headword FROM entries WHERE source='krdict'"):
        if hw not in krdict_ids or eid < krdict_ids[hw]:
            krdict_ids[hw] = eid
    all_hw = {hw for (hw,) in cur.execute("SELECT DISTINCT headword FROM entries")}
    print(f"ko_core: krdict headwords {len(krdict_ids)}, all headwords {len(all_hw)}", flush=True)

    existing = cur.execute(
        "SELECT COUNT(*) FROM relations WHERE entry_id IN (SELECT id FROM entries WHERE source='krdict')"
    ).fetchone()[0]
    print(f"existing krdict relations: {existing}", flush=True)

    def resolve_target(lem):
        c = lem.strip()
        if c in all_hw:
            return c, "raw"
        n = norm_target(lem)
        if n is None:
            return None, "none"
        if n in all_hw:
            return n, "norm"
        s = n.replace(" ", "")
        if s in all_hw:
            return s, "despace"
        return n, "fallback"

    def attach(hw):
        c = hw.strip()
        if c in krdict_ids:
            return krdict_ids[c]
        n = norm_headword(c)
        if n in krdict_ids:
            return krdict_ids[n]
        return None

    seen = set()
    rows = []
    skipped_no_attach = 0
    unresolved = 0
    type_counts = {}
    attach_counts = {}
    for (hw, typ, lem) in relations:
        eid = attach(hw)
        if eid is None:
            skipped_no_attach += 1
            continue
        target, how = resolve_target(lem)
        if target is None:
            continue
        if how == "fallback":
            unresolved += 1
        mapped = TYPE_MAP.get(typ, typ)
        key = (eid, target, mapped)
        if key in seen:
            continue
        seen.add(key)
        rows.append(key)
        type_counts[mapped] = type_counts.get(mapped, 0) + 1
        attach_counts[how] = attach_counts.get(how, 0) + 1

    print(f"attach: skipped (no krdict row) {skipped_no_attach}, unresolved targets {unresolved}", flush=True)
    print(f"target resolution: {sorted(attach_counts.items(), key=lambda kv: -kv[1])}", flush=True)
    print(f"rows to insert (deduped): {len(rows)}", flush=True)
    print("type distribution:", sorted(type_counts.items(), key=lambda kv: -kv[1]), flush=True)

    if args.dry_run:
        print("dry-run: no write")
        con.close()
        return

    cur.execute(
        "DELETE FROM relations WHERE entry_id IN (SELECT id FROM entries WHERE source='krdict')"
    )
    cur.executemany("INSERT INTO relations (entry_id, related, type) VALUES (?, ?, ?)", rows)
    con.commit()

    total = cur.execute("SELECT COUNT(*) FROM relations").fetchone()[0]
    krd = cur.execute(
        "SELECT COUNT(*) FROM relations WHERE entry_id IN (SELECT id FROM entries WHERE source='krdict')"
    ).fetchone()[0]
    print(f"after: relations total {total}, krdict {krd}  ({time.time() - t0:.1f}s)", flush=True)

    for hw in ("사과", "가감", "각본"):
        eid = krdict_ids.get(hw)
        if eid is None:
            print(f"  {hw}: no krdict row")
            continue
        rs = cur.execute(
            "SELECT related, type FROM relations WHERE entry_id = ? ORDER BY type, related LIMIT 12",
            (eid,),
        ).fetchall()
        print(f"  {hw} (id={eid}): {rs}", flush=True)
    con.close()


if __name__ == "__main__":
    main()