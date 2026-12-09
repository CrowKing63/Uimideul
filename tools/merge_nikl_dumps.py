import re, sys, os, json, pickle, time, sqlite3, zipfile, hashlib

DATA = "C:/Users/uitaek/Uimideul/data"
SCRATCH = "C:/Users/uitaek/AppData/Local/hermes/cache/scratch"
DB = DATA + "/ko_core.db"
STAGE = SCRATCH + "/stage_kocore.db"
MAPS = SCRATCH + "/nikl_maps.pkl"

ZIPS = {
    "opendict": DATA + "/전체 내려받기_우리말샘_xml_20261202.zip",
    "stdict": DATA + "/전체내려받기_표준국어대사전_xml_20261205.zip",
    "wordhist": DATA + "/전체내려받기_우리말어휘역사사전_xml_20261201.zip",
}
FETCHED_AT = {"opendict": "2026-12-02", "stdict": "2026-12-05", "wordhist": "2026-12-01"}
SOURCE_KEYS = {"opendict": "opendict", "stdict": "stdict", "wordhist": "word-history"}
PRIORITIES = {"opendict": 6, "stdict": 9, "word-history": 3}

POS_MAP = {
    "명사": "noun", "동사": "verb", "형용사": "adjective", "부사": "adverb",
    "관형사": "determiner", "대명사": "pronoun", "감탄사": "interjection",
    "조사": "particle", "어미": "ending", "접사": "affix",
    "의존 명사": "bound_noun", "수사": "numeral",
    "보조 동사": "aux_verb", "보조 형용사": "aux_adj",
}

ITEM_RE = re.compile(r"<item>(.*?)</item>", re.S)
WORDINFO_RE = re.compile(r"<wordInfo>(.*?)</wordInfo>", re.S)
SENSEINFO_RE = re.compile(r"<senseInfo>(.*?)</senseInfo>", re.S)
SENSE_RE = re.compile(r"<sense_info>(.*?)</sense_info>", re.S)
EXAMPLEINFO_RE = re.compile(r"<example_info>(.*?)</example_info>", re.S)
REL_RE = re.compile(r"<relation_info>(.*?)</relation_info>", re.S)
LEX_RE = re.compile(r"<lexical_info>(.*?)</lexical_info>", re.S)
ORIGIN_RE = re.compile(r"<origin_info>(.*?)</origin_info>", re.S)
HIST_RE = re.compile(r"<historical_info>(.*?)</historical_info>", re.S)
HIST_EX_RE = re.compile(r"<example><!\[CDATA\[(.*?)\]\]></example>", re.S)
TYPE_RE = re.compile(r"<type>([^<]+)</type>")
POS_RE = re.compile(r"<pos>([^<]+)</pos>")
CAT_RE = re.compile(r"<cat>([^<]+)</cat>")
OLINFO_RE = re.compile(r"<original_language_info>(.*?)</original_language_info>", re.S)


def lap(t0, msg):
    print(f"  [{time.time()-t0:7.1f}s] {msg}", flush=True)


def grab(tag, text):
    m = re.search(r"<" + tag + r"><!\[CDATA\[(.*?)\]\]></" + tag + r">", text, re.S)
    if m:
        return m.group(1)
    m = re.search(r"<" + tag + r">([^<]*)</" + tag + r">", text)
    if m:
        return m.group(1)
    return None


def strip_homograph(w):
    m = re.search(r"\d{2,3}$", w)
    if m:
        base = w[:m.start()]
        if base and not base[-1].isdigit():
            return base, True
    return w, False


def norm_headword(w):
    if w is None:
        return None, False
    w = re.sub(r"\s+", " ", w.strip()).replace("^", "")
    return strip_homograph(w)


def norm_target(w):
    if not w:
        return None
    w = w.strip().replace("^", "")
    w = re.sub(r"「[^」]*」", "", w)
    w = re.sub(r"\([^)]*\)", "", w)
    w = re.sub(r"（[^）]*）", "", w)
    w = strip_homograph(w)[0]
    w = re.sub(r"\s+", " ", w).strip()
    return w or None


def map_pos(p):
    if not p or p == "품사 없음":
        return None
    return POS_MAP.get(p, p)


def open_ro():
    return sqlite3.connect(f"file:{DB}?mode=ro", uri=True)


def hanja_of(wordinfo_block):
    out = []
    for ol in OLINFO_RE.findall(wordinfo_block):
        if (grab("language_type", ol) or "").strip() == "한자":
            v = grab("original_language", ol)
            if v:
                out.append(v)
    return "".join(out) or None


def parse_examples(block):
    out = []
    for eb in EXAMPLEINFO_RE.findall(block):
        t = grab("example", eb)
        if not t:
            continue
        out.append((t, grab("translation", eb) or None))
    return out


def parse_rels(item):
    out = []
    for rb in REL_RE.findall(item):
        w = grab("word", rb)
        tm = TYPE_RE.search(rb)
        if not w or not tm:
            continue
        tgt = norm_target(w)
        if tgt:
            out.append((tgt, tm.group(1).strip()))
    return out


def parse_lex_rels(item):
    out = []
    for lb in LEX_RE.findall(item):
        w = grab("word", lb)
        tm = TYPE_RE.search(lb)
        if not w or not tm:
            continue
        tgt = norm_target(w)
        if tgt:
            out.append((tgt, tm.group(1).strip()))
    return out


def parse_opendict_item(item):
    wm = WORDINFO_RE.search(item)
    if not wm:
        return None
    wi = wm.group(1)
    hw_raw = grab("word", wi)
    if not hw_raw:
        return None
    senses = []
    for sb in SENSEINFO_RE.findall(item):
        dfn = grab("definition", sb)
        if not dfn:
            continue
        pm = POS_RE.search(sb)
        senses.append({
            "def": dfn,
            "pos": map_pos(pm.group(1) if pm else None),
            "cat": ",".join(CAT_RE.findall(sb)) or None,
            "examples": parse_examples(sb),
        })
    if not senses:
        return None
    return {
        "hw_raw": hw_raw,
        "pos": senses[0]["pos"],
        "hanja": hanja_of(wi),
        "domain": senses[0]["cat"],
        "senses": senses,
        "rels": parse_rels(item),
    }


def parse_stdict_item(item):
    wm = re.search(r"<word_info>(.*?)</word_info>", item, re.S)
    if not wm:
        return None
    wi = wm.group(1)
    hw_raw = grab("word", wi)
    if not hw_raw:
        return None
    pim = re.search(r"<pos_info>(.*?)</pos_info>", wi, re.S)
    pos = None
    if pim:
        pm = POS_RE.search(pim.group(1))
        pos = map_pos(pm.group(1) if pm else None)
    senses = []
    for sb in SENSE_RE.findall(item):
        dfn = grab("definition", sb)
        if not dfn:
            continue
        senses.append({
            "def": dfn,
            "cat": ",".join(CAT_RE.findall(sb)) or None,
            "examples": parse_examples(sb),
        })
    if not senses:
        return None
    domain = next((s["cat"] for s in senses if s["cat"]), None)
    return {
        "hw_raw": hw_raw,
        "pos": pos,
        "hanja": hanja_of(wi),
        "domain": domain,
        "senses": senses,
        "rels": parse_lex_rels(item),
    }


def parse_wordhist_item(item):
    wm = re.search(r"<word_info>(.*?)</word_info>", item, re.S)
    if not wm:
        return None
    wi = wm.group(1)
    hw_raw = grab("form", wi)
    if not hw_raw:
        return None
    notes = None
    om = ORIGIN_RE.search(item)
    if om:
        notes = grab("language_info", om.group(1))
    senses = []
    si = re.search(r"<sense_info>(.*?)</sense_info>", item, re.S)
    if si:
        for dfn in re.findall(r"<definition><!\[CDATA\[(.*?)\]\]></definition>", si.group(1), re.S):
            senses.append({"def": dfn, "examples": []})
    if not senses:
        return None
    hm = HIST_RE.search(item)
    if hm:
        hist = hm.group(1)
        matches = list(HIST_EX_RE.finditer(hist))
        for i, m in enumerate(matches):
            end = matches[i + 1].start() if i + 1 < len(matches) else len(hist)
            seg = hist[m.end():end]
            tm = re.search(r"<translation><!\[CDATA\[(.*?)\]\]></translation>", seg, re.S)
            senses[0]["examples"].append((m.group(1), tm.group(1) if tm else None))
    return {"hw_raw": hw_raw, "pos": None, "hanja": None, "domain": None,
            "notes": notes, "senses": senses, "rels": []}


PARSERS = {"opendict": parse_opendict_item, "stdict": parse_stdict_item, "wordhist": parse_wordhist_item}


def insert_record(con, rec, source_key, maps, apply_salvage):
    cur = con.cursor()
    hw, _ = norm_headword(rec["hw_raw"])
    if not hw:
        return None
    rom = lvl = freq = None
    demoted = apply_salvage and (hw, rec["senses"][0]["def"]) in maps["obscure"]
    if not demoted:
        e = maps["enrich"].get(hw)
        if e:
            rom, lvl, freq = e
    cur.execute(
        "INSERT INTO entries (headword, lang, romanized, pos, hanja, source, priority, notes, audio_path, domain, level, hidden, freq_rank) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
        (hw, "ko", rom, rec.get("pos"), rec.get("hanja"),
         "opendict-obscure" if demoted else source_key,
         2 if demoted else PRIORITIES[source_key], rec.get("notes"), None,
         rec.get("domain"), lvl, 0, freq))
    eid = cur.lastrowid
    for s in rec["senses"]:
        tg = maps["tags"].get((hw, s["def"])) if apply_salvage else None
        cur.execute("INSERT INTO senses (entry_id, definition, def_lang, register, domain, tags) VALUES (?,?,?,?,?,?)",
                    (eid, s["def"], "ko", None, s.get("cat"), tg))
        sid = cur.lastrowid
        for text, trans in s["examples"]:
            cur.execute("INSERT INTO examples (sense_id, source_lang, source_text, translation, transliteration) VALUES (?,?,?,?,?)",
                        (sid, "ko", text, trans, None))
    for tgt, typ in rec["rels"]:
        cur.execute("INSERT INTO relations (entry_id, related, type) VALUES (?,?,?)", (eid, tgt, typ))
    return eid


def extract():
    t0 = time.time()
    con = open_ro()
    cur = con.cursor()
    enrich = {}
    for hw, rom, lvl, freq in cur.execute("SELECT headword, romanized, level, freq_rank FROM entries WHERE source IN ('opendict','opendict-obscure')"):
        e = enrich.get(hw)
        if e is None:
            enrich[hw] = [rom, lvl, freq]
        else:
            if e[0] is None and rom:
                e[0] = rom
            if e[1] is None and lvl:
                e[1] = lvl
            if e[2] is None and freq:
                e[2] = freq
    n_od = len(enrich)
    for hw, rom, lvl, freq in cur.execute("SELECT headword, romanized, level, freq_rank FROM entries WHERE source='krdict'"):
        e = enrich.get(hw)
        if e is None:
            enrich[hw] = [rom, lvl, freq]
        else:
            if e[0] is None and rom:
                e[0] = rom
            if e[1] is None and lvl:
                e[1] = lvl
            if e[2] is None and freq:
                e[2] = freq
    lap(t0, f"enrich map: {len(enrich)} headwords (opendict+obscure {n_od}, krdict fills)")
    tags = {}
    for hw, dfn, tg in cur.execute("SELECT en.headword, s.definition, s.tags FROM senses s JOIN entries en ON s.entry_id=en.id WHERE en.source='opendict' AND s.tags IS NOT NULL"):
        if (hw, dfn) not in tags:
            tags[(hw, dfn)] = tg
    lap(t0, f"tag map: {len(tags)} pairs")
    obscure = set()
    for hw, dfn in cur.execute("SELECT en.headword, s.definition FROM senses s JOIN entries en ON s.entry_id=en.id WHERE en.source='opendict-obscure'"):
        obscure.add((hw, dfn))
    lap(t0, f"obscure map: {len(obscure)} pairs")
    old_counts = dict(cur.execute("SELECT source, COUNT(*) FROM entries GROUP BY source"))
    sources_rows = [dict(zip([d[0] for d in cur.description], r)) for r in cur.execute("SELECT * FROM sources")]
    pos_vocab = sorted(r[0] for r in cur.execute("SELECT DISTINCT pos FROM entries WHERE source IN ('opendict','krdict') AND pos IS NOT NULL"))
    con.close()
    payload = {
        "enrich": {k: tuple(v) for k, v in enrich.items()},
        "tags": tags,
        "obscure": obscure,
        "old_counts": old_counts,
        "sources_rows": sources_rows,
        "pos_vocab": pos_vocab,
    }
    with open(MAPS, "wb") as f:
        pickle.dump(payload, f, protocol=4)
    print(f"MAPS saved: {MAPS} ({os.path.getsize(MAPS)/1e6:.1f} MB)")
    print("old_counts:", json.dumps(old_counts, ensure_ascii=False))
    print("pos_vocab:", pos_vocab)
    print("sources_rows:")
    for r in sources_rows:
        print("  ", {k: r.get(k) for k in ("source_key", "name", "url", "license", "lang", "format", "fetched_at", "entry_count", "category")})
    lap(t0, "extract done")


def load_maps():
    with open(MAPS, "rb") as f:
        return pickle.load(f)


def make_stage_schema(con):
    src = open_ro()
    for (_, sql) in src.execute("SELECT name, sql FROM sqlite_master WHERE type='table' AND name IN ('entries','senses','examples','relations') AND sql IS NOT NULL"):
        con.execute(sql)
    for (_, sql) in src.execute("SELECT name, sql FROM sqlite_master WHERE type='index' AND sql IS NOT NULL AND tbl_name IN ('entries','senses','examples','relations')"):
        con.execute(sql)
    src.close()
    con.commit()


def dry():
    t0 = time.time()
    maps = load_maps()
    if os.path.exists(STAGE):
        os.remove(STAGE)
    con = sqlite3.connect(STAGE)
    make_stage_schema(con)
    for key in ("opendict", "stdict", "wordhist"):
        t1 = time.time()
        zp = ZIPS[key]
        with zipfile.ZipFile(zp) as zf:
            names = sorted(n for n in zf.namelist() if n.endswith(".xml"))
            chunks = names if key == "wordhist" else names[:1]
            print(f"\n=== DRY {key}: chunks={len(chunks)} ===")
            n_items = n_parse_fail = n_numstrip = n_caret = n_hits = n_miss = 0
            n_multi_cat = 0
            n_ex_in_sense = n_ex_total = 0
            rel_targets = []
            kept = []
            for cname in chunks:
                with zf.open(cname) as f:
                    data = f.read().decode("utf-8", "replace")
                items = ITEM_RE.findall(data)
                n_items += len(items)
                if key == "opendict":
                    n_ex_total += len(EXAMPLEINFO_RE.findall(data))
                    for sb in SENSEINFO_RE.findall(data):
                        n_ex_in_sense += len(EXAMPLEINFO_RE.findall(sb))
                for it in items:
                    rec = PARSERS[key](it)
                    if rec is None:
                        n_parse_fail += 1
                        continue
                    hw, stripped = norm_headword(rec["hw_raw"])
                    if stripped:
                        n_numstrip += 1
                    if hw and "^" in hw:
                        n_caret += 1
                    if len([1 for s in rec["senses"] if s.get("cat")]) > 1:
                        n_multi_cat += 1
                    e = maps["enrich"].get(hw)
                    if e and (e[0] or e[1] or e[2]):
                        n_hits += 1
                    else:
                        n_miss += 1
                    if len(kept) < 3:
                        kept.append((rec, hw, stripped))
                    if len(rel_targets) < 12 and rec["rels"]:
                        rel_targets.extend(rec["rels"][:2])
            lap(t1, f"{key}: items={n_items} parse_fail={n_parse_fail} numstrip={n_numstrip} caret={n_caret} enrich_hits={n_hits} miss={n_miss} multi_cat={n_multi_cat}")
            if key == "opendict":
                print(f"  example_info: total={n_ex_total} inside_senseInfo={n_ex_in_sense}")
            for rec, hw, stripped in kept[:2]:
                print(f"  sample hw={hw!r} (stripped={stripped}) pos={rec.get('pos')!r} hanja={rec.get('hanja')!r} domain={rec.get('domain')!r} notes={(rec.get('notes') or '')[:50]!r}")
                for s in rec["senses"][:2]:
                    print(f"    sense: {s['def'][:60]!r} cat={s.get('cat')!r} ex={len(s['examples'])}")
                print(f"    rels: {rec['rels'][:4]}")
                if rec["senses"][0]["examples"]:
                    e0 = rec["senses"][0]["examples"][0]
                    print(f"    ex0: {e0[0][:50]!r} -> {(e0[1] or '')[:30]!r}")
            print(f"  rel_targets sample: {rel_targets[:10]}")
            for rec, hw, stripped in kept:
                insert_record(con, rec, SOURCE_KEYS[key], maps, apply_salvage=(key == "opendict"))
            con.commit()
            for r in con.execute("SELECT id, headword, romanized, pos, hanja, source, priority, domain, level, freq_rank FROM entries WHERE source=? LIMIT 3", (SOURCE_KEYS[key],)):
                print("  staged entry:", r)
            for r in con.execute("SELECT en.headword, s.definition, s.tags FROM senses s JOIN entries en ON s.entry_id=en.id WHERE en.source=? LIMIT 3", (SOURCE_KEYS[key],)):
                print("  staged sense:", (r[0], r[1][:50], r[2]))
            for r in con.execute("SELECT en.headword, r.related, r.type FROM relations r JOIN entries en ON r.entry_id=en.id WHERE en.source=? LIMIT 3", (SOURCE_KEYS[key],)):
                print("  staged rel:", r)
            for r in con.execute("SELECT en.headword, ex.source_text, ex.translation FROM examples ex JOIN senses s ON ex.sense_id=s.id JOIN entries en ON s.entry_id=en.id WHERE en.source=? LIMIT 3", (SOURCE_KEYS[key],)):
                print("  staged ex:", (r[0], r[1][:40], (r[2] or '')[:20]))
        lap(t0, f"{key} dry block done")
    con.close()
    os.remove(STAGE)
    lap(t0, "dry done")


def delete_old():
    t0 = time.time()
    con = sqlite3.connect(DB)
    cur = con.cursor()
    before = dict(cur.execute("SELECT source, COUNT(*) FROM entries GROUP BY source"))
    print("before:", {k: before.get(k) for k in ("opendict", "opendict-obscure")})
    cur.execute("CREATE TEMP TABLE od_ids AS SELECT id FROM entries WHERE source IN ('opendict','opendict-obscure')")
    n_ids = cur.execute("SELECT COUNT(*) FROM od_ids").fetchone()[0]
    cur.execute("CREATE TEMP TABLE od_sids AS SELECT s.id FROM senses s JOIN od_ids o ON s.entry_id=o.id")
    n_sids = cur.execute("SELECT COUNT(*) FROM od_sids").fetchone()[0]
    print(f"od_ids={n_ids} od_sids={n_sids}")
    cur.execute("DELETE FROM examples WHERE sense_id IN (SELECT id FROM od_sids)")
    lap(t0, f"examples deleted: {cur.rowcount}")
    cur.execute("DELETE FROM senses WHERE id IN (SELECT id FROM od_sids)")
    lap(t0, f"senses deleted: {cur.rowcount}")
    cur.execute("DELETE FROM relations WHERE entry_id IN (SELECT id FROM od_ids)")
    lap(t0, f"relations deleted: {cur.rowcount}")
    cur.execute("DELETE FROM entries WHERE id IN (SELECT id FROM od_ids)")
    lap(t0, f"entries deleted: {cur.rowcount}")
    con.commit()
    after = dict(cur.execute("SELECT source, COUNT(*) FROM entries GROUP BY source"))
    print("after:", {k: after.get(k) for k in ("opendict", "opendict-obscure", "krdict")})
    con.close()
    lap(t0, "delete done")


def ingest(sources, limit_chunks=0):
    t0 = time.time()
    maps = load_maps()
    con = sqlite3.connect(DB)
    cur = con.cursor()
    for key in sources:
        sk = SOURCE_KEYS[key]
        exist = cur.execute("SELECT COUNT(*) FROM entries WHERE source=?", (sk,)).fetchone()[0]
        if exist:
            print(f"ABORT: source '{sk}' already has {exist} rows. Restore backup or delete first.")
            sys.exit(1)
    for key in sources:
        sk = SOURCE_KEYS[key]
        zp = ZIPS[key]
        with zipfile.ZipFile(zp) as zf:
            names = sorted(n for n in zf.namelist() if n.endswith(".xml"))
            if limit_chunks:
                names = names[:limit_chunks]
            total = dict(items=0, ent=0, sen=0, ex=0, rel=0, demote=0, numstrip=0, skip=0)
            for ci, cname in enumerate(names):
                t1 = time.time()
                with zf.open(cname) as f:
                    data = f.read().decode("utf-8", "replace")
                items = ITEM_RE.findall(data)
                c = dict(items=len(items), ent=0, sen=0, ex=0, rel=0, demote=0, numstrip=0, skip=0)
                for it in items:
                    rec = PARSERS[key](it)
                    if rec is None:
                        c["skip"] += 1
                        continue
                    hw, stripped = norm_headword(rec["hw_raw"])
                    if stripped:
                        c["numstrip"] += 1
                    if not hw:
                        c["skip"] += 1
                        continue
                    if key == "opendict" and (hw, rec["senses"][0]["def"]) in maps["obscure"]:
                        c["demote"] += 1
                    eid = insert_record(con, rec, sk, maps, apply_salvage=(key == "opendict"))
                    if eid is None:
                        c["skip"] += 1
                        continue
                    c["ent"] += 1
                    c["sen"] += len(rec["senses"])
                    c["ex"] += sum(len(s["examples"]) for s in rec["senses"])
                    c["rel"] += len(rec["rels"])
                con.commit()
                for k in total:
                    total[k] += c[k]
                print(f"  [{key} {ci+1}/{len(names)}] {cname}: items={c['items']} ent={c['ent']} sen={c['sen']} ex={c['ex']} rel={c['rel']} demote={c['demote']} numstrip={c['numstrip']} skip={c['skip']} ({time.time()-t1:.1f}s)", flush=True)
        lap(t0, f"{key} complete: {json.dumps(total, ensure_ascii=False)}")
    con.close()
    lap(t0, "ingest done")


def finalize():
    t0 = time.time()
    con = sqlite3.connect(DB)
    cur = con.cursor()
    for key in ("opendict", "stdict", "wordhist"):
        h = hashlib.sha256()
        with open(ZIPS[key], "rb") as f:
            for blk in iter(lambda: f.read(1 << 20), b""):
                h.update(blk)
        sha = h.hexdigest()
        cnt = cur.execute("SELECT COUNT(*) FROM entries WHERE source=?", (SOURCE_KEYS[key],)).fetchone()[0]
        fp = "data/" + os.path.basename(ZIPS[key])
        if key == "opendict":
            cur.execute(
                "UPDATE sources SET entry_count=?, fetched_at=?, file_path=?, file_sha256=?, url=?, notes=? WHERE source_key='opendict'",
                (cnt, FETCHED_AT[key], fp, sha, "https://opendict.korean.go.kr",
                 "우리말샘 전체 덤프 재병합 (2026-12-02 공식 xml). enrichment(romanized/level/freq_rank)·xref 태그·obscure 강등은 (headword,definition) salvage로 재적용."))
        elif key == "stdict":
            cur.execute(
                "INSERT INTO sources (source_key, name, url, license, lang, format, fetched_at, file_path, file_sha256, entry_count, notes, category) VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
                ("stdict", "표준국어대사전 (NIKL)", "https://stdict.korean.go.kr", "CC BY-SA 2.0 KR", "ko", "xml",
                 FETCHED_AT[key], fp, sha, cnt, "표준국어대사전 전체 덤프 (xml 88청크). lookup priority 9.", None))
        else:
            cur.execute(
                "INSERT INTO sources (source_key, name, url, license, lang, format, fetched_at, file_path, file_sha256, entry_count, notes, category) VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
                ("word-history", "우리말어휘역사사전 (NIKL)", "https://kdict.korean.go.kr/history", "CC BY-SA 2.0 KR", "ko", "xml",
                 FETCHED_AT[key], fp, sha, cnt, "우리말어휘역사사전 전체 덤프 (xml 1청크). lookup priority 3. 어원은 notes에, 역사 예문(한글→현대어)은 examples에 보존.", None))
    dem_cnt = cur.execute("SELECT COUNT(*) FROM entries WHERE source='opendict-obscure'").fetchone()[0]
    cur.execute("UPDATE sources SET entry_count=?, notes=? WHERE source_key='opendict-obscure'",
                (dem_cnt, "U589 sense-triage demotions — re-applied from 2026-12-02 dump via (headword,definition) salvage."))
    con.commit()
    cur.execute("ANALYZE")
    lap(t0, "sources updated + ANALYZE")
    print("\n=== VERIFY ===")
    for r in cur.execute("SELECT source, COUNT(*) FROM entries GROUP BY source ORDER BY COUNT(*) DESC"):
        print("  ", r)
    print("  senses:", cur.execute("SELECT COUNT(*) FROM senses").fetchone()[0])
    print("  examples:", cur.execute("SELECT COUNT(*) FROM examples").fetchone()[0])
    print("  relations:", cur.execute("SELECT COUNT(*) FROM relations").fetchone()[0])
    print("\n  사과 (opendict):")
    for r in cur.execute("SELECT id, headword, hanja, pos, domain, level, freq_rank, romanized FROM entries WHERE source='opendict' AND headword='사과' LIMIT 12"):
        print("   ", r)
    print("  검사-료 (opendict hyphen):")
    for r in cur.execute("SELECT id, headword, hanja, pos, domain FROM entries WHERE source='opendict' AND headword='검사-료' LIMIT 2"):
        print("   ", r)
    print("  각본 (stdict):")
    for r in cur.execute("SELECT id, headword, hanja, pos, domain, priority, romanized FROM entries WHERE source='stdict' AND headword='각본' LIMIT 6"):
        print("   ", r)
    for r in cur.execute("SELECT s.definition FROM senses s JOIN entries en ON s.entry_id=en.id WHERE en.source='stdict' AND en.headword='각본' LIMIT 5"):
        print("    sense:", r[0][:70])
    for r in cur.execute("SELECT r.related, r.type FROM relations r JOIN entries en ON r.entry_id=en.id WHERE en.source='stdict' AND en.headword='각본' LIMIT 5"):
        print("    rel:", r)
    for r in cur.execute("SELECT ex.source_text FROM examples ex JOIN senses s ON ex.sense_id=s.id JOIN entries en ON s.entry_id=en.id WHERE en.source='stdict' AND en.headword='각본' LIMIT 3"):
        print("    ex:", r[0][:60])
    print("  가감 (word-history):")
    for r in cur.execute("SELECT id, headword, priority, notes IS NOT NULL, romanized, freq_rank FROM entries WHERE source='word-history' AND headword='가감'"):
        print("   ", r)
    for r in cur.execute("SELECT s.definition FROM senses s JOIN entries en ON s.entry_id=en.id WHERE en.source='word-history' AND en.headword='가감' LIMIT 3"):
        print("    sense:", r[0][:70])
    for r in cur.execute("SELECT ex.source_text, ex.translation FROM examples ex JOIN senses s ON ex.sense_id=s.id JOIN entries en ON s.entry_id=en.id WHERE en.source='word-history' AND en.headword='가감' LIMIT 3"):
        print("    ex:", (r[0][:40], (r[1] or '')[:30]))
    rom_cov = cur.execute("SELECT COUNT(*), SUM(romanized IS NOT NULL), SUM(level IS NOT NULL), SUM(freq_rank IS NOT NULL) FROM entries WHERE source='opendict'").fetchone()
    print(f"\n  opendict enrichment: total={rom_cov[0]} rom={rom_cov[1]} lvl={rom_cov[2]} freq={rom_cov[3]}")
    print(f"  demoted re-applied: {dem_cnt} (was 2768)")
    tag_cov = cur.execute("SELECT COUNT(*) FROM senses s JOIN entries en ON s.entry_id=en.id WHERE en.source='opendict' AND s.tags IS NOT NULL").fetchone()[0]
    print(f"  xref tags re-applied: {tag_cov} senses (was 132718)")
    fk = cur.execute("PRAGMA foreign_key_check").fetchall()
    print(f"  foreign_key_check violations: {len(fk)}")
    if fk[:5]:
        print("   ", fk[:5])
    lap(t0, "verify")
    print(f"\nDB size: {os.path.getsize(DB)/1e6:.1f} MB")
    con.close()


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "dry"
    if cmd == "extract":
        extract()
    elif cmd == "dry":
        dry()
    elif cmd == "delete":
        delete_old()
    elif cmd == "ingest":
        srcs = sys.argv[2].split(",") if len(sys.argv) > 2 else ["opendict", "stdict", "wordhist"]
        lim = int(sys.argv[3]) if len(sys.argv) > 3 else 0
        ingest(srcs, lim)
    elif cmd == "finalize":
        finalize()
    else:
        print(f"unknown cmd: {cmd}")
        sys.exit(1)
