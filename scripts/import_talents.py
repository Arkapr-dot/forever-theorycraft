"""Turn a saved foreverchanges.pro talent page (.har) into data/hunter/talents.json.

Usage: python3 -I scripts/import_talents.py <page.har> <out.json>
The page embeds its talent records in the Next.js payload; only facts are kept.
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

har = json.load(open(sys.argv[1]))
html = har["log"]["entries"][0]["response"]["content"]["text"]
parts = re.findall(r'self\.__next_f\.push\(\[1,"(.*?)"\]\)</script>', html, re.S)
payload = "".join(json.loads('"' + p + '"') for p in parts)

def short(i):
    return re.sub(r"^calc-[a-z]+-(beast-mastery|marksmanship|survival)-", "", i).replace("-", "_")

old = {}
if os.path.exists(sys.argv[2]):
    old = {x["id"]: x for x in json.load(open(sys.argv[2]))["talents"]}

talents, seen = [], set()
for m in re.finditer(r'\{"id":"(calc-hunter-[a-z0-9-]+)","name"', payload):
    if m.group(1) in seen: continue
    seen.add(m.group(1))
    o = json.loads(balanced(payload, m.start()))
    st = o["structure"]
    talents.append({
        "id": short(o["id"]), "name": o["name"], "tree": o["tree_name"],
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
json.dump({"source": "foreverchanges.pro/talents/hunter", "build": build,
           "note": old and json.load(open(sys.argv[2]))["note"] or "client_data = read from the game client by the site; not yet checked in game",
           "talents": talents}, open(sys.argv[2], "w"), indent=1)
print(len(talents), "talents, build", build)
