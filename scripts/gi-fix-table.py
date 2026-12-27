"""Takes the hash table of "Fix All Character Mods" (GameBanana tool 16433, SilentNightSound and Gustav0_) into
crates/gacha-core/data/fixes/gi.json, for as long as its author lets us (docs/fixers.md, "Genshin Impact"). Every entry carries
the source id "silentnightsound-gi-fix", so out=1 takes all of it out again. The fixer itself is still offered then: the link to
its page stays, and mods for the seven models with other bones go to it.

  py -3 -I -X utf8 scripts/gi-fix-table.py <GIFixVersionNN.py>            what it holds and how it compares with our own pairs
  py -3 -I -X utf8 scripts/gi-fix-table.py <GIFixVersionNN.py> write=1    puts it in, in place of what was taken from it before
  py -3 -I -X utf8 scripts/gi-fix-table.py out=1                          takes everything of it out

The script is read as text and never run. Only its table is used, not its program. When the program part isn't the one that was
read for this (PROGRAM), it may do something new with the table: read it, change what stands here, then take the new number.

After write=1: work/build/tools/after-install/undo_pairs.py gi write=1 (it holds every pair against the mods of the survey and
writes "uses"), then the tests of fixes.rs. docs/game-updates.md has the whole way.

What the script does (gifixversion72), in this order, with every ini of a folder:
  4.1       old_draw_vb to new_draw_vb, wherever the eight characters stand in the text, comments too
  bones     an old hash of REMAPS anywhere in the text: every *blend*.buf beside the ini gets other bone numbers (weight not 0)
  4.3       old_ib to new_ib
  4.4-4.7   one list: what changed in 3.4, 3.6, 4.0, 4.4, 4.5 and 4.6
  5.4, 7.2  lists by character
A line with the same hash twice says "didn't change" and ends its stage there, so what stands below it in the list isn't done for
that ini. Lines without a new hash do nothing. In the 4.4 list a hash that changed twice stands in the wrong order (Cyno's position),
so it takes two runs. gachamod goes by version and does both at once.
"""
import ast
import functools
import hashlib
import io
import json
import os
import re
import sys
import tokenize

ID = "silentnightsound-gi-fix"
GI = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "gacha-core", "data", "fixes", "gi.json")
TOOL = "https://gamebanana.com/tools/16433"
# the program part of the script this was written for: functions, classes, loops
PROGRAM = "075f2c47"

# the two updates that flipped the same bits in every hash of one kind (docs/fixers.md, "The mod survey")
FLIP = {("4.1", "draw"): 0x89E52F27, ("4.3", "ib"): 0x38D46ADF}

# who the comments of the 4.4 list mean, as our data and its folders call them, and when it changed if the comment doesn't say.
# From the text of the tool's page: Xianyun and Gaming 4.5, Layla 4.6, Lisa's outfit with the other 3.6 changes (mods have its new
# hashes since 3.7)
WHO = {
    "benny pos": ("Bennett", ""), "cyno posx": ("Cyno", ""), "fischl pos": ("Fischl", ""), "kirara pos": ("Kirara", ""), "mona cn pos": ("MonaCN", ""),
    "nahida all but draw": ("Nahida", ""), "razor pos x": ("Razor", ""), "xinyan pos": ("Xinyan", ""), "cn amber": ("AmberCN", ""), "xianyun": ("Xianyun", "4.5"),
    "gaming": ("Gaming", "4.5"), "layla": ("Layla", "4.6"), "yelan3.4": ("Yelan", "3.4"), "lisa3.6": ("Lisa", "3.6"), "cyno 4.0": ("Cyno", "4.0"),
    "lisa skin": ("LisaStudent", "3.6"), "venti allx": ("Venti", ""), "mona global pos and blendx": ("Mona", ""), "ning base": ("Ningguang", ""),
    "diluc base all": ("Diluc", ""), "xiao all": ("Xiao", ""), "global amber all but draw": ("Amber", ""), "barbaba 3.6": ("Barbara", "3.6"),
}
# characters whose names the lists by character lengthen by a part
LONGER = {"MavuikaHair": ("Mavuika", "Hair"), "MavuikaHelmet": ("Mavuika", "Helmet"), "VesnaWings": ("Vesna", "Wing")}
KIND = {"position": "position", "pos": "position", "posx": "position", "blend": "blend", "texcoord": "texcoord", "textcoord": "texcoord", "ib": "ib", "draw": "draw"}
# what the script doesn't say and our own data doesn't either: or gets wrong: the kind of buffer, from the sections mods have the hash in
SEEN_AS = {
    "5bee95b2": "ib", "834cea18": "position", "02c6dd96": "texcoord", "8b254dde": "blend", "ddeec9b7": "draw",  # Mavuika's helmet: 9 to 13 authors, the last 7
    "469f6119": "position",  # Xianyun: the comment beside it says pose and blend, all 30 mods from 4.4 have it as the position
    "78734e37": "position", "87eb875c": "blend", "bba8cec2": "ib",  # in the list of index buffers, but the dress of a person in town: 1 author each
}
# the bone tables: whose, the blend hash they are for, since when. The script goes by the first hash of its list there (a position or
# a vertex limit), which some mods don't have; the blend is what the numbers are in
REMAPS = {
    "Amber Global": ("Amber", "ca5bd26e", "4.4"), "Mona Global": ("Mona", "52f0e9a0", "4.4"), "Ningguang Base": ("Ningguang", "9f7dc19c", "4.4"),
    "Diluc Base": ("Diluc", "6fd20cc4", "4.4"), "Xiao": ("Xiao", "65a5e725", "4.4"), "Venti": ("Venti", "fd47c861", "4.4"), "Barbara": ("Barbara", "02089582", "3.6"),
}
# models somebody looked at in the game after the fix, with the words for the rule ("Seen right in the game on a real mod (2027-01-02)").
# The others stay possible fixes (docs/fixers.md, "Review")
SEEN = {}
NAMES = {"ib": "IB", "draw": "Draw", "position": "Position", "blend": "Blend", "texcoord": "Texcoord", "texture": "Texture", "other": ""}

SOURCE = {
    "id": ID, "main": True, "credit": True, "name": "Fix All Character Mods (gifixversion{v})", "author": "SilentNightSound, Gustav0_ (who wrote the newest script)",
    "support": "https://ko-fi.com/silentnightsound", "url": TOOL, "license": "used with the author's permission, 2026-12-24, with credit", "checked": "{day}", "used": "data",
    "covers": "{covers}",
    "reviewed": "The fixer's own table, the one its players run. The bone tables were held against the game's own meshes from before and after: all 706 bones match. Pairs that mods or the table itself disprove are left out",
}
# without the table: the page only, and which mods need the fixer for more than new hashes
LINK = {"id": ID, "main": True, "name": SOURCE["name"].replace("{v}", "72"), "author": SOURCE["author"], "support": SOURCE["support"], "url": TOOL, "license": "CC BY-NC-ND 4.0 (no derivatives, non commercial)", "checked": "{day}",
        "used": "NOT used. gachamod downloads the file from its page and runs it as it is, after the player's yes"}
OFFER = "{v} gave this model other bone numbers, so new hashes alone bend the mod. Fix All Character Mods changes the numbers in the blend buffer along with the hashes."
NORMALS = {"kind": "other", "character": "all characters", "detail": "5.4 changed how character normal maps work. SilentNightSound states this cannot be automated: the mod author has to replace the old normal map with the new equivalent. Show a \"needs an update from the author\" state for mods that still use the old normal map hashes of 5.3 or older.", "auto": False, "binary": False, "tool": TOOL}

num = lambda v: tuple(int(x) for x in v.split("."))
flat = lambda x: json.dumps(x, ensure_ascii=False, separators=(",", ":"))


def stop(why):
    sys.exit("Stopped, nothing written: " + why)


def read(path):
    """The script's tables by name, the comment above and beside each line of the 4.4 list, and the mark of its program part."""
    with open(path, encoding="utf-8") as f:
        text = f.read()
    tables, program = {}, []
    for n in ast.parse(text).body:
        if isinstance(n, ast.Assign) and len(n.targets) == 1 and isinstance(n.targets[0], ast.Name):
            name = n.targets[0].id
            if name == "old_vs_new":
                here = range(n.lineno, n.end_lineno + 1)
            if name == "remaps":
                # {"hash": RemapData("name", [numbers])}
                tables[name] = {ast.literal_eval(k): tuple(ast.literal_eval(a) for a in v.args) for k, v in zip(n.value.keys, n.value.values)}
            else:
                tables[name] = ast.literal_eval(n.value)
        elif not isinstance(n, (ast.Import, ast.ImportFrom)):
            program.append(ast.dump(n))
    beside, above, now, line = {}, {}, "", -1
    for t in tokenize.generate_tokens(io.StringIO(text).readline):
        if t.start[0] not in here:
            continue
        if t.type == tokenize.COMMENT:
            said = t.string.strip("# ").strip()
            if t.line.strip().startswith("#"):
                now = said
            elif line == t.start[0]:
                beside[key] = said.split("#")[-1].strip()
        elif t.type == tokenize.STRING and re.fullmatch(r'"[0-9a-f]{8}"', t.string) and line != t.start[0]:
            key, line = ast.literal_eval(t.string), t.start[0]
            above[key] = now
    return tables, above, beside, hashlib.sha256("".join(program).encode()).hexdigest()[:8]


def entries(tables, above, beside):
    """[{version, old, new, character, part, kind, note}] for every line that changes a hash, those that say "didn't change", and
    what each hash is by the script's own lists."""
    out, same, role = [], [], {}
    for x in tables["alljson_41"]:
        if x["position_vb"]:
            role.setdefault(x["position_vb"], set()).add("position")
        if x["new_draw_vb"]:
            role.setdefault(x["new_draw_vb"], set()).add("draw")
    for x in tables["alljson_43"]:
        for k in ("old_ib", "new_ib"):
            if x[k]:
                role.setdefault(x[k], set()).add("ib")

    def add(version, old, new, character, part, kind, note):
        (out.append if old != new else same.append)({"version": version, "old": old, "new": new, "character": character, "part": part, "kind": kind, "note": note})

    for name, o, n, version, kind in (("alljson_41", "old_draw_vb", "new_draw_vb", "4.1", "draw"), ("alljson_43", "old_ib", "new_ib", "4.3", "ib")):
        # the script puts them in a dict: of two lines with one old hash the last counts
        last = {x[o]: x for x in tables[name] if x[o] and x[n]}
        for old, x in last.items():
            folder = x.get("path", "").removeprefix("./").removesuffix("/hash.json")
            top, _, rest = folder.partition("/")
            thing = rest.split("/")[-1]
            k = SEEN_AS.get(old, kind)
            if top == "PlayerCharacterData":
                add(version, old, x[n], thing, NAMES[k], k, folder)
            else:
                # a weapon, an enemy, an object: no character, so it holds for every mod
                add(version, old, x[n], "", f"{thing} {NAMES[k]}".strip(), k, folder or "no folder")
    for old, new in tables["old_vs_new"].items():
        group = above[old].lower()
        if group not in WHO:
            stop(f'the 4.4 list has a comment nobody here knows: "{above[old]}" above {old}. Say in WHO who that is')
        character, version = WHO[group]
        known = {KIND[w] for w in beside.get(old, "").lower().split() if w in KIND} or role.get(old, set()) | role.get(new, set())
        add(version or "4.4", old, new, character, None, next(iter(known)) if len(known) == 1 else None, above[old])
    for name, t in tables.items():
        m = re.fullmatch(r"old_vs_new_(\d)(\d)", name)
        if m:
            for who, lines in ((w, l) for c in t.values() for w, l in c.items()):
                character, part = LONGER.get(who, (who, ""))
                for old, new in lines.items():
                    add(f"{m[1]}.{m[2]}", old, new, character, part, SEEN_AS.get(old), who)
    unread = [n for n, t in tables.items() if t and n not in ("alljson_41", "alljson_43", "old_vs_new", "remaps") and not re.fullmatch(r"old_vs_new_\d\d", n)]
    if unread:
        stop(f"the script has tables nobody here reads: {', '.join(unread)}")
    return out, same, role


def without(j):
    """Our data with everything of this source taken out."""
    j["sources"] = [s for s in j["sources"] if s["id"] != ID]
    j["versions"] = [b for b in j["versions"] if b["source"] != ID]
    j["conflicts"] = [c for c in j["conflicts"] if c.get("source") != ID]
    return j


def end(steps, old, character):
    """Where our own pairs lead from a hash, for the character it is of."""
    seen, at = [old], (0,)
    while True:
        to = sorted((num(v), new) for h in seen for new, v, c in steps.get(h, ()) if num(v) > at and (not c or not character or c == character))
        if not to or len(seen) > 9:
            return seen[-1]
        at = to[0][0]
        seen.append(to[0][1])


def judge(pairs, role, j):
    """Fill in what our own data knows better (the kind, the part, the version), and mark what can't be right. Prints both."""
    ours, steps = {}, {}
    for b in j["versions"]:
        for h in b["hashes"]:
            ours.setdefault(h["old"], []).append((h, b["version"], b["source"]))
            if not h.get("unconfirmed"):
                steps.setdefault(h["old"], []).append((h["new"], b["version"], h["character"]))
    count, conflicts = {}, []
    becomes = {}
    for p in pairs:
        becomes.setdefault(p["new"], set()).add(SEEN_AS.get(p["old"]) or p["kind"])
    for p in pairs:
        have = ours.get(p["old"], [])
        same = next(((h, v) for h, v, _ in have if h["new"] == p["new"] and not h.get("unconfirmed")), None)
        if same:
            # one change is one version, or a chain would go back to it. The commits of the assets repo came late sometimes
            if p["version"] != same[1]:
                print(f"  {p['character'] or '-'} {p['old']} > {p['new']}: {p['version']} here, {same[1]} in our own data")
            p["version"] = min(p["version"], same[1], key=num)
            p["kind"] = p["kind"] or same[0]["kind"]
            p["character"] = same[0]["character"] if p["character"] else p["character"]
        p["kind"] = SEEN_AS.get(p["old"]) or p["kind"]
        if not p["kind"]:
            stop(f"nothing says what {p['old']} ({p['note']}) is a hash of. See in which sections mods have it, and say so in SEEN_AS")
        p["part"] = f"{p['part'] or ''} {NAMES[p['kind']]}".strip() if not (p["part"] or "").endswith(NAMES[p["kind"]] or "?") else p["part"]
        bits, flip = int(p["old"], 16) ^ int(p["new"], 16), FLIP.get((p["version"], p["kind"]))
        others = role.get(p["old"], set()) - {p["kind"]}
        against = [(h, s) for h, _, s in have if h["new"] != p["new"] and not h.get("unconfirmed") and h["character"] in ("", p["character"]) + ((h["character"],) if not p["character"] else ())]
        why = None
        if p["old"] not in SEEN_AS and p["version"] == "4.1" and others:
            why = f"the table itself names the old one as {'an index buffer' if 'ib' in others else 'a ' + '/'.join(sorted(others))} too, and that isn't what a vertex limit becomes"
        elif p["kind"] == "draw" and becomes[p["new"]] & {"blend", "position", "ib"}:
            why = "the table makes the same hash of a blend, and a vertex limit isn't one"
        elif not same and against and end(steps, p["old"], p["character"]) == end(steps, p["new"], p["character"]):
            count["ours in two steps"] = count.get("ours in two steps", 0) + 1
        elif flip and bits != flip and p["kind"] == "draw" and not p["character"]:
            # any model with as many vertices has this hash, and 4.1 turned it into another one for all of them
            why = "every buffer of this size had the old one, and 4.1 made another hash of it than this"
        elif same:
            count["the same as ours"] = count.get("the same as ours", 0) + 1
        elif not against:
            count["new"] = count.get("new", 0) + 1
        else:
            h, s = against[0]
            theirs = flip and bits == flip and int(h["old"], 16) ^ int(h["new"], 16) != flip
            conflicts.append({"source": ID, "old": p["old"], "options": [{"new": p["new"], "sources": [ID]}, {"new": h["new"], "sources": [s]}], "chosen": p["new"] if theirs else h["new"],
                              "resolved": f"{p['version']} changed the same bits in every hash of this kind, and only this one follows that"})
            if theirs:
                print(f"  OURS IS WRONG: {h['character']} {h['part']} {h['old']} > {h['new']} ({s}), theirs {p['new']}. Mark ours unconfirmed and wrong")
                count["ours is wrong"] = count.get("ours is wrong", 0) + 1
            else:
                why = f"{p['version']} made {h['new']} of it, like of every hash of this kind"
        if why:
            p["unconfirmed"], p["note"] = True, f"{why}. {p['note']}"
            count["left out"] = count.get("left out", 0) + 1
            print(f"  left out: {p['version']} {p['character'] or '-'} {p['part']} {p['old']} > {p['new']}: {p['note']}")
        elif p["version"] in ("4.1", "4.3") and flip and bits != flip:
            print(f"  on their word: {p['version']} {p['character'] or '-'} {p['part']} {p['old']} > {p['new']} changed more than the update's bits ({p['note']})")
    return count, conflicts


def bones(tables, pairs):
    """The rules for the models that got other bone numbers, for fixes/split.rs."""
    new_of = {p["old"]: p["new"] for p in pairs}
    left = {name for name, _ in tables["remaps"].values()} - set(REMAPS)
    if left:
        stop(f"new bone tables: {', '.join(sorted(left))}. Say in REMAPS whose they are, hold them against the game's mesh (docs/fixers.md), then go on")
    out = []
    for trigger, (name, table) in tables["remaps"].items():
        who, blend, version = REMAPS[name]
        if sorted(table) != list(range(len(table))):
            stop(f"{name}: two old bones end as one, or a number is missing")
        end = "Bones" + version.replace(".", "")
        out.append((version, {
            "kind": "bones", **({"reviewed": SEEN[who]} if who in SEEN else {"unseen": True}), "character": who, "auto": True, "binary": True, "tool": TOOL,
            "detail": f"{version} gave this model other bone numbers, so new hashes alone bend the mod. The blend buffer gets the new number for each of its {len(table)} bones, in a file of its own beside the author's. The table is the one of Fix All Character Mods (there by {trigger}), and every bone of it was found right by comparing the game's mesh from before and after: same vertices, same weights.",
            "split": {"what": "The model's bones have other numbers since then", "slot": "vb1", "parts": [{"name": end, "hashes": {"blend": new_of[blend]}}],
                      "from": [{"old": {blend: "blend"}, "home": end, "to": [{"part": end, "bones": {"*": [[a, b] for a, b in enumerate(table)]}}], "source": f"gifixversion, remaps[{trigger}]"}]},
        }))
    return out


def dump(j):
    """The file as it is laid out: one entry a line."""
    row = lambda xs, pad: "[\n" + ",\n".join(pad + flat(x) for x in xs) + ("\n" if xs else "") + pad[2:] + "]"
    head = [f'  {flat(k)}: {row(v, "    ") if k in ("sources", "upstream", "conflicts") else flat(v)}' for k, v in j.items() if k != "versions"]
    at = list(j).index("versions")
    blocks = ",\n".join('    {\n' + f'      "version": {flat(b["version"])},\n      "source": {flat(b["source"])},\n'
                        f'      "hashes": {row(b["hashes"], "        ")},\n      "rules": {row(b["rules"], "        ")}\n    }}' for b in j["versions"])
    head.insert(at, '  "versions": [\n' + blocks + "\n  ]")
    return "{\n" + ",\n".join(head) + "\n}\n"


def main():
    args = dict(a.split("=", 1) for a in sys.argv[1:] if re.match(r"\w+=", a))
    path = next((a for a in sys.argv[1:] if a.endswith(".py")), None)
    with open(GI, encoding="utf-8") as f:
        was = f.read()
    j = json.loads(was)
    before = json.dumps(without(json.loads(was)))
    j = without(j)

    def put(ver, hashes, rules):
        # behind the other blocks of that version, so what the player reads about a part stays as our own data has it
        at = sum(num(b["version"]) <= num(ver) for b in j["versions"])
        j["versions"].insert(at, {"version": ver, "source": ID, "hashes": hashes, "rules": rules})

    if args.get("out") == "1":
        j["sources"].insert(1, {k: x.replace("{day}", args.get("day", "2026-12-24")) if isinstance(x, str) else x for k, x in LINK.items()})
        for ver in sorted({v for *_, v in REMAPS.values()}, key=num):
            put(ver, [], [{"kind": "remap_vertex_groups", "character": who, "detail": OFFER.replace("{v}", ver), "auto": False, "binary": True, "trigger_hash": [blend], "tool": TOOL} for who, blend, v in REMAPS.values() if v == ver])
        put("5.4", [], [NORMALS])
    else:
        if not path:
            sys.exit(__doc__)
        tables, above, beside, program = read(path)
        v = (re.search(r"(\d+)\.py$", path) or [0, "?"])[1]
        print(f"{os.path.basename(path)}, program {program}")
        if program != PROGRAM and args.get("read") != "1":
            stop("its program part isn't the one read for this tool. Read it, then say read=1 or put the new number in PROGRAM")
        pairs, same, role = entries(tables, above, beside)
        lines = sum(len(t) if isinstance(t, (list, dict)) else 0 for n, t in tables.items() if n.startswith("alljson"))
        count, conflicts = judge(pairs, role, j)
        kept = {p["old"]: p["version"] for p in same}
        broken = [(b["version"], h["old"]) for b in j["versions"] for h in b["hashes"] if not h.get("unconfirmed") and kept.get(h["old"]) == b["version"]]
        print(f"{len(pairs)} pairs ({count}), {len(same)} hashes it says didn't change, {lines - sum(p['version'] in ('4.1', '4.3') for p in pairs + same)} lines of the 4.1 and 4.3 lists that say nothing new")
        for ver, h in broken:
            print(f"  ours changes {h} in {ver}, where the table says it stayed")
        blocks = {}
        for p in pairs:
            e = {k: p[k] for k in ("old", "new", "character", "part", "kind")}
            if p.get("unconfirmed"):
                e["unconfirmed"] = True
            e["note"] = p["note"]
            blocks.setdefault(p["version"], ([], []))[0].append(e)
        for ver, r in bones(tables, pairs):
            blocks.setdefault(ver, ([], []))[1].append(r)
        blocks.setdefault("5.4", ([], []))[1].append(NORMALS)
        for ver, (hashes, rules) in blocks.items():
            put(ver, sorted(hashes, key=lambda h: (h["character"] == "", h["character"], h["part"], h["old"])), rules)
        fill = {"{v}": v, "{day}": args.get("day", "2026-12-24"), "{covers}": "changes of " + ", ".join(sorted(blocks, key=num)) + "; nothing for the versions between"}
        source = {k: functools.reduce(lambda t, f: t.replace(*f), fill.items(), x) if isinstance(x, str) else x for k, x in SOURCE.items()}
        j["sources"].insert(1, source)
        j["conflicts"] += conflicts
        print("by version:", ", ".join(f"{ver} {len(h)}" for ver, (h, _) in sorted(blocks.items(), key=lambda x: num(x[0])) if h), "| bone tables:", sum(len(r) for _, r in blocks.values()) - 1)
    if json.dumps(without(json.loads(json.dumps(j)))) != before:
        stop("something that isn't of this source would change")
    # curated/fixes.json counts only when it is newer than this
    j["generated"] = max(j["generated"], args.get("day", "2026-12-24"))
    if args.get("write") == "1" or args.get("out") == "1":
        with open(GI, "w", encoding="utf-8", newline="\n") as f:
            f.write(dump(j))
        print("written")


if __name__ == "__main__":
    main()
