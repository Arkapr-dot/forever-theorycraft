"""Turn a foreverchanges.pro talent page (a saved .har, or the plain .html) into data/<class>/talents.json.

Usage: python3 -I scripts/import_talents.py <page.har|page.html> <out.json> [class]
The class defaults to hunter. The page embeds its talent records in the Next.js payload; only facts are kept.
Hand-written `effects` and `sim_note` already in <out.json> are kept, by talent id.
"""
import os
import json, re, sys

def balanced(s, i):
    depth, inside, esc = 0, False, False
    for j in range(i, len(s)):
        c = s[j]
        if inside:
            esc = (not esc) if c == "\\" else False
            if c == '"' and not esc: inside = False
        elif c == '"': inside = True
        elif c == "{": depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0: return s[i:j + 1]

cls = sys.argv[3] if len(sys.argv) > 3 else "hunter"
raw = open(sys.argv[1]).read()
html = json.loads(raw)["log"]["entries"][0]["response"]["content"]["text"] if sys.argv[1].endswith(".har") else raw
parts = re.findall(r'self\.__next_f\.push\(\[1,"(.*?)"\]\)</script>', html, re.S)
payload = "".join(json.loads('"' + p + '"') for p in parts)

def short(o):
    tree = re.sub(r"[^a-z]+", "-", o["tree_name"].lower()).strip("-")
    i = o["id"]
    i = i.removeprefix(f"calc-{cls}-{tree}-") if i.startswith("calc-") else i.removeprefix(f"{cls}-")
    return i.replace("-", "_")

old = {}
if os.path.exists(sys.argv[2]):
    old = {x["id"]: x for x in json.load(open(sys.argv[2]))["talents"]}

talents, seen = [], set()
for m in re.finditer(rf'\{{"id":"((?:calc-)?{cls}-[a-z0-9-]+)","name"', payload):
    if m.group(1) in seen: continue
    seen.add(m.group(1))
    o = json.loads(balanced(payload, m.start()))
    st = o["structure"]
    talents.append({
        "id": short(o), "name": o["name"], "tree": o["tree_name"],
        "tier": st.get("tier"), "col": st.get("col"),
        "requires": st.get("reported_prerequisite"),
        "icon": o.get("icon"),
        "max_rank": o["max_rank"], "rank_texts": o["rank_texts"],
        "status": "sourced" if o["evidence_status"] == "client_data" else "placeholder",
        "evidence": o["evidence_status"],
    })
names = {x["name"]: x["id"] for x in talents}
for x in talents:
    if x["requires"]: x["requires"] = names[x["requires"]]
    for k in ("effects", "sim_note"):
        if k in old.get(x["id"], {}): x[k] = old[x["id"]][k]
build = re.search(r'build=([0-9.]+)', payload).group(1)
json.dump({"source": f"foreverchanges.pro/talents/{cls}", "build": build,
           "note": old and json.load(open(sys.argv[2]))["note"] or "client_data = read from the game client by the site; not yet checked in game",
           "talents": talents}, open(sys.argv[2], "w"), indent=1)
print(len(talents), "talents, build", build)


def update_tables():
    """Split the data files into data/db, so the tables hold this import; then run
    `cargo run -p forever-data -- export` to rewrite the files from the tables."""
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import db_tables
    db_tables.main()


update_tables()
