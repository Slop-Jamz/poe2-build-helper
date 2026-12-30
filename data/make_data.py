"""Shrinks Path of Building 2's game data to what the helper needs.

python make_data.py <PathOfBuilding-PoE2 checkout> <tree version, such as 1_0>
"""
import json, re, sys
from pathlib import Path

src, version = Path(sys.argv[1]) / "src", sys.argv[2]
out = Path(__file__).parent
tree = json.loads((src / "TreeData" / version / "tree.json").read_text("utf-8"))
nodes = {}
for key, n in tree["nodes"].items():
    if not key.isdigit():
        continue
    kind = ("start" if n.get("classesStart") or n.get("isAscendancyStart") else
            "keystone" if n.get("isKeystone") else "notable" if n.get("isNotable") else
            "socket" if n.get("isJewelSocket") else "attribute" if n.get("isAttribute") else "small")
    nodes[key] = {"n": n.get("name", ""), "k": kind, "i": n.get("stringId", ""),
                  "a": n.get("ascendancyName", ""), "s": n.get("stats", []),
                  "c": sorted({c["id"] for c in n.get("connections", [])}),
                  "x": any(n.get(f) for f in ("unlockConstraint", "isOnlyImage", "isQuestReward", "isQuestFlagNode"))}
asc = {a["internalId"]: a["name"] for c in tree["classes"] for a in c["ascendancies"] if a.get("internalId")}
(out / "tree.json").write_text(json.dumps({"version": version.replace("_", "."), "ascendancies": asc, "nodes": nodes},
                               separators=(",", ":"), ensure_ascii=False), "utf-8")

gems = {}
for block in re.split(r"\n\t\[", (src / "Data" / "Gems.lua").read_text("utf-8"))[1:]:
    gid = re.search(r'gameId = "([^"]+)"', block)
    name = re.search(r'\n\t\tname = "([^"]+)"', block)
    if gid and name:
        gems.setdefault(gid[1], {"n": name[1], "s": bool(re.search(r"\n\t\t\tsupport = true", block)) or 'gemType = "Support"' in block})
(out / "gems.json").write_text(json.dumps(gems, separators=(",", ":"), ensure_ascii=False), "utf-8")
print(len(nodes), "passives,", len(gems), "gems,", len(asc), "ascendancies")
