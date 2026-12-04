"""Build a patch overlay from two HearthSim/hsdata CardDefs.Bacon.xml files.

The resource bundle behind tools/gen_carddb.py is frozen at client 253216 / 36.6.1, so later
patches are recorded as overlays. This tool writes one from the client data diff:

- "cards":     field changes of cards already in the table, for every tag that changed
               between the two XML files (stats, tier, cost, races, keywords, names, texts).
               Fields whose tags did not change keep the table's value, so earlier server
               hotfixes (which the client data does not carry) survive.
- "pools":     pool membership deltas from the pool tags (IS_BACON_POOL_MINION,
               BACON_HERO_CAN_BE_DRAFTED, IS_BACON_POOL_SPELL, BACON_TRINKET, BACON_TIMEWARPED)
               turning on or off. Membership itself still comes from the bundle's rules.
- "new_cards": full entries for card IDs the table does not have, appended after the existing
               entries so every existing CardId keeps its index.

A changed card whose effect text or behaviour keywords changed gets "reworked": true: its
script (written for the earlier patch) no longer matches the card, so callers can refuse to
simulate it until the script is updated and the flag removed.

Server-only data (Timewarp weights, lobby requirements, trinket offer races, hotfix values) is
not in the client data and has to be added by hand to the overlay afterwards.

Usage:
    python tools/hsdata_overlay.py OLD.xml NEW.xml RaceTagMap.xml --version 37.2 \
        --client 37.2.0.258741 --hsdata-commit SHA [--zhtw names_zhTW_new.json]
"""

import argparse
import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gen_carddb import OUT, RACES, clean, text_keywords  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]

CARDRACE = {"20": "BEAST", "43": "QUILBOAR", "11": "UNDEAD", "15": "DEMON", "14": "MURLOC",
            "24": "DRAGON", "23": "PIRATE", "18": "ELEMENTAL", "17": "MECHANICAL", "92": "NAGA",
            "126": "ABERRATION", "26": "ALL"}
STAT_TAGS = {"TECH_LEVEL": "tier", "ATK": "atk", "HEALTH": "hp", "COST": "cost", "ARMOR": "armor"}
POOL_TAGS = {"minion": "IS_BACON_POOL_MINION", "hero": "BACON_HERO_CAN_BE_DRAFTED",
             "spell": "IS_BACON_POOL_SPELL", "trinket": "BACON_TRINKET",
             "timewarp": "BACON_TIMEWARPED"}
PLACEHOLDER = re.compile(r"\{\d+\}")
SCRIPT_NUM = re.compile(r"\{(\d+)\}")
ACTIVATE_COST = re.compile(r"Activate\s*\(\{\d+\}\)")
PLURAL = re.compile(r"(\d+)(\s*)\|4\(([^,()]*),\s*([^()]*)\)")


def load(path):
    """CardID -> {"dbf": int, "tags": {name or enumID: value}, "loc": {tag: {loc: text}}}."""
    out = {}
    for ent in ET.parse(path).getroot().iter("Entity"):
        tags, loc = {}, {}
        for t in ent.findall("Tag"):
            if t.get("type") == "LocString":
                loc[t.get("name")] = {x: (t.findtext(x) or "") for x in ("enUS", "zhCN", "zhTW")}
            else:
                # Race tags have no name in the XML: key them by enumID.
                key = t.get("enumID") if (t.get("name") or "").isdigit() else t.get("name")
                tags[key] = t.get("value")
        out[ent.get("CardID")] = {"dbf": int(ent.get("ID")), "tags": tags, "loc": loc}
    return out


def kind_of(e):
    t = e["tags"]
    ct = t.get("CARDTYPE")
    if ct == "4":
        return "minion"
    if ct == "3":
        return "hero"
    if ct == "10":
        return "hero_power"
    if ct == "42":
        return "tavern_spell"
    if ct == "40":
        return "quest_reward"
    if ct == "44":
        return "trinket_greater" if t.get("SPELL_SCHOOL") == "12" else "trinket_lesser"
    if ct == "5":
        return "quest" if t.get("QUEST") == "1" else "spell"
    return None  # enchantments, hero skins, game modes...


def races_of(e, race_tags):
    t = e["tags"]
    out = []
    if t.get("CARDRACE") in CARDRACE:
        out.append(CARDRACE[t["CARDRACE"]])
    for race, tag in race_tags.items():
        if t.get(tag) == "1" and race in RACES and race not in out:
            out.append(race)
    return out


def resolve(text, tags):
    """Fill {n} from the card's TAG_SCRIPT_DATA_NUM_(n+1), as the client does, and pick the
    plural form of "N |4(time, times)". Placeholders without a number tag stay."""
    def num(m):
        return tags.get(f"TAG_SCRIPT_DATA_NUM_{int(m.group(1)) + 1}") or m.group(0)
    # "Activate ({n})" is the button's Gold cost: INTERACTABLE_OBJECT_COST, 0 when absent.
    text = ACTIVATE_COST.sub(
        lambda m: f"Activate ({tags.get('INTERACTABLE_OBJECT_COST') or '0'})", text)
    text = SCRIPT_NUM.sub(num, text)
    # "@/@" is a live stat line, TAG_SCRIPT_DATA_NUM_1 at the start (37.2 Tentacular: "summon a
    # @/@ Tentacle"). A lone "@" separates alternate texts and stays.
    if tags.get("TAG_SCRIPT_DATA_NUM_1"):
        n = tags["TAG_SCRIPT_DATA_NUM_1"]
        text = text.replace("@/@", f"{n}/{n}")
    return PLURAL.sub(lambda m: m.group(1) + m.group(2)
                      + (m.group(3) if m.group(1) == "1" else m.group(4)), text)


def text_of(e, loc):
    return clean(resolve(e["loc"].get("CARDTEXT", {}).get(loc, ""), e["tags"]))


# Keyword tags the 37.0.3 table had no card with (its vocabulary comes from the table).
NEW_KEYWORDS = {"KEYWORD_RESILIENT": "RESILIENT"}


def keywords_of(e, vocab, kind):
    kws = [k for k, v in e["tags"].items() if k in vocab and v not in (None, "0")]
    kws += [name for tag, name in NEW_KEYWORDS.items() if e["tags"].get(tag) == "1"]
    return text_keywords(kind, kws, text_of(e, "enUS"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("old")
    ap.add_argument("new")
    ap.add_argument("racemap")
    ap.add_argument("--version", required=True)
    ap.add_argument("--client", required=True)
    ap.add_argument("--hsdata-commit", required=True)
    ap.add_argument("--table", default=str(OUT))
    ap.add_argument("--zhtw", help="also write Traditional Chinese names of new/renamed cards")
    a = ap.parse_args()
    dst = ROOT / "tools" / "overlays" / f"{a.version}.json"
    # Cards whose script was updated for this patch: listed in the overlay's meta.rescripted
    # (kept across runs) and not flagged "reworked" again.
    rescripted = set()
    if dst.exists():
        rescripted = set(json.loads(dst.read_text(encoding="utf-8"))["meta"].get("rescripted", []))

    old, new = load(a.old), load(a.new)
    race_tags = {r.get("race"): r.get("tag") for r in ET.parse(a.racemap).getroot().iter("Race")}
    table_db = json.loads(Path(a.table).read_text(encoding="utf-8"))
    if table_db["meta"].get("server_patch") == a.version:
        # Diffing against a table that already holds this overlay finds no new cards.
        sys.exit(f"{a.table} already has {a.version}; pass --table with the table from before "
                 f"it (e.g. git show HEAD:crates/taverngym/data/cards.json > old.json)")
    table = table_db["cards"]
    by_id = {c["id"]: c for c in table}
    vocab = {k for c in table for k in c["keywords"]}
    dbf_new = {e["dbf"]: cid for cid, e in new.items()}

    def golden_of(cid):
        return dbf_new.get(int(new[cid]["tags"].get("BACON_TRIPLE_UPGRADE_MINION_ID") or 0), "")

    # ---- changes to cards the table already has
    changes, pools, unresolved = {}, {}, []
    for cid, c in by_id.items():
        if cid not in old or cid not in new:
            continue
        o, n = old[cid], new[cid]
        ch = {}
        for tag, field in STAT_TAGS.items():
            if o["tags"].get(tag) != n["tags"].get(tag):
                ch[field] = int(n["tags"].get(tag) or 0)
        if races_of(o, race_tags) != races_of(n, race_tags):
            ch["races"] = races_of(n, race_tags)
        ko, kn = set(keywords_of(o, vocab, c["kind"])), set(keywords_of(n, vocab, c["kind"]))
        if kn - ko:
            ch["keywords_add"] = sorted(kn - ko)
        if ko - kn:
            ch["keywords_remove"] = sorted(ko - kn)
        for loc, field in (("enUS", "name"), ("zhCN", "name_zh")):
            a_, b_ = (x["loc"].get("CARDNAME", {}).get(loc, "") for x in (o, n))
            if a_ != b_ and b_:
                ch[field] = b_
        for loc, field in (("enUS", "text"), ("zhCN", "text_zh")):
            a_, b_ = text_of(o, loc), text_of(n, loc)
            if a_ != b_:
                if PLACEHOLDER.search(b_):
                    # The table holds resolved numbers the client XML leaves as {0}: the new
                    # value has to come from the patch notes.
                    if loc == "enUS":
                        unresolved.append(cid)
                else:
                    ch[field] = b_
        # Effect changed: its script plays the old card. (TRIGGER_VISUAL is only the client's
        # icon.)
        behaviour = (kn ^ ko) - {"TRIGGER_VISUAL"}
        # A changed text whose new wording the table already has (a 37.0.3 server hotfix
        # such as Felboar's) is no rework.
        new_text = text_of(n, "enUS")
        text_changed = text_of(o, "enUS") != new_text and c["text"] != new_text
        if (text_changed or behaviour) and cid not in rescripted:
            ch["reworked"] = True
        if ch:
            changes[cid] = ch
        for pool, tag in POOL_TAGS.items():
            was, now = o["tags"].get(tag) == "1", n["tags"].get(tag) == "1"
            if pool == "minion" and c["normal"]:
                continue  # golden copies are never in the shop pool
            if was != now:
                pools.setdefault(pool, {}).setdefault("add" if now else "remove", []).append(cid)

    # ---- new cards
    new_ids = sorted(cid for cid in set(new) - set(by_id) - set(old) if kind_of(new[cid]))
    normal_of = {}
    for cid in new_ids:
        g = golden_of(cid)
        if g and g != cid:
            normal_of[g] = cid
    new_cards = []
    for cid in new_ids:
        e, kind = new[cid], kind_of(new[cid])
        t = e["tags"]
        normal = normal_of.get(cid, "")
        in_pools = [p for p, tag in POOL_TAGS.items() if t.get(tag) == "1"
                    and not (p == "minion" and normal)]
        if "minion" in in_pools and t.get("TECH_LEVEL") == "7":
            in_pools[in_pools.index("minion")] = "tier7"
        entry = {
            "id": cid,
            "dbf": e["dbf"],
            "kind": kind,
            "name": e["loc"].get("CARDNAME", {}).get("enUS") or cid,
            "name_zh": e["loc"].get("CARDNAME", {}).get("zhCN") or "",
            "tier": int(t.get("TECH_LEVEL") or 0),
            "atk": int(t.get("ATK") or 0),
            "hp": int(t.get("HEALTH") or 0),
            "armor": int(t.get("ARMOR") or 0),
            "cost": int(t.get("COST") or 0),
            "races": races_of(e, race_tags),
            "assoc": [],
            "keywords": keywords_of(e, vocab, kind),
            "golden": golden_of(cid) if golden_of(cid) != cid else "",
            "normal": normal,
            "pools": in_pools,
            "text": text_of(e, "enUS"),
            "text_zh": text_of(e, "zhCN"),
            "pool_tag": int(t.get("IS_BACON_POOL_MINION") or 0),
            # New Battlegrounds content is reachable: in a pool, a golden copy, or a token
            # or card some new effect makes.
            "reachable": cid.startswith("BG"),
        }
        if kind == "hero":
            entry["hero_power"] = dbf_new.get(int(t.get("HERO_POWER") or 0), "")
            entry["buddy"] = dbf_new.get(int(t.get("BACON_COMPANION_ID") or 0), "")
        new_cards.append(entry)
    # Golden copies of new pool minions are reachable through triples.
    for c in new_cards:
        if c["pools"] and c["golden"]:
            g = next((x for x in new_cards if x["id"] == c["golden"]), None)
            if g:
                g["reachable"] = True

    for p in pools.values():
        for k in p:
            p[k].sort()
    overlay = {
        "meta": {
            "client_version": a.client,
            "server_patch": a.version,
            "hsdata_commit": a.hsdata_commit,
            "unresolved_texts": sorted(unresolved),
            "rescripted": sorted(rescripted),
        },
        "cards": dict(sorted(changes.items())),
        "pools": dict(sorted(pools.items())),
        "new_cards": new_cards,
    }
    # Bytes, so the file has LF line ends on Windows too.
    dst.write_bytes((json.dumps(overlay, ensure_ascii=False, indent=1) + "\n").encode("utf-8"))
    kinds = {}
    for c in new_cards:
        kinds[c["kind"]] = kinds.get(c["kind"], 0) + 1
    pool_summary = ", ".join(
        f"{p} +{len(v.get('add', []))}/-{len(v.get('remove', []))}" for p, v in pools.items()
    )
    reworked = sum(1 for c in changes.values() if c.get("reworked"))
    print(f"wrote {dst}: {len(changes)} changed ({reworked} reworked), {len(new_cards)} new {kinds}, "
          f"pools [{pool_summary}], {len(unresolved)} texts need patch-note numbers")

    if a.zhtw:
        names = {}
        for cid in [c["id"] for c in new_cards] + list(changes):
            tw = new[cid]["loc"].get("CARDNAME", {}).get("zhTW")
            if tw:
                names[cid] = tw
        Path(a.zhtw).write_bytes(
            (json.dumps(names, ensure_ascii=False, indent=1) + "\n").encode("utf-8"))
        print(f"wrote {a.zhtw} ({len(names)} names)")


if __name__ == "__main__":
    main()
