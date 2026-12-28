# Résout la chaîne « inherits » d'un profil OrcaSlicer (Flashforge + OrcaFilamentLibrary)
# et écrit un profil complet utilisable par --load-settings / --load-filaments.
import json, os, sys
root = sys.argv[1]; kind = sys.argv[2]; name = sys.argv[3]; out = sys.argv[4]
idx = {}
for vendor in ("Flashforge", "OrcaFilamentLibrary"):
    for dp, _, fs in os.walk(os.path.join(root, vendor)):
        for f in fs:
            if f.endswith(".json"):
                try: d = json.load(open(os.path.join(dp, f)))
                except Exception: continue
                if isinstance(d, dict) and "name" in d: idx.setdefault(d["name"], d)
def resolve(n):
    d = idx[n]; base = resolve(d["inherits"]) if d.get("inherits") else {}
    base.update({k: v for k, v in d.items() if k != "inherits"}); return base
r = resolve(name); r["from"] = "system"; r["name"] = name
json.dump(r, open(out, "w"), indent=1)
print(kind, name, len(r), "clés")
