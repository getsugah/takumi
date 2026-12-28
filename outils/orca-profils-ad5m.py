# Prépare les profils de découpage de l'Adventurer 5M (buse 0,4 mm) pour Takumi, à partir des
# profils JSON sources d'OrcaSlicer (dossier resources/profiles du dépôt, à la version du moteur).
# Résout les chaînes « inherits » et écrit des profils complets, plus un index.json lu par Takumi.
#
# Utilisation : python3 -I outils/orca-profils-ad5m.py <resources/profiles> <version Orca> <sortie>
import json
import os
import re
import sys

racine, version, sortie = sys.argv[1], sys.argv[2], sys.argv[3]
MACHINE = "Flashforge Adventurer 5M 0.4 Nozzle"
QUALITES = {  # nom Orca → nom affiché
    "0.12mm Fine @Flashforge AD5M 0.4 Nozzle": "Fine (0,12 mm)",
    "0.20mm Standard @Flashforge AD5M 0.4 Nozzle": "Standard (0,20 mm)",
    "0.24mm Draft @Flashforge AD5M 0.4 Nozzle": "Rapide (0,24 mm)",
}

index = {}
for vendeur in ("Flashforge", "OrcaFilamentLibrary"):
    for dp, _, fs in os.walk(os.path.join(racine, vendeur)):
        for f in sorted(fs):
            if not f.endswith(".json"):
                continue
            try:
                d = json.load(open(os.path.join(dp, f), encoding="utf-8"))
            except (OSError, ValueError):
                continue
            if isinstance(d, dict) and "name" in d:
                index.setdefault(d["name"], d)


def resoudre(nom, vus=()):
    if nom in vus:
        raise SystemExit(f"héritage circulaire : {nom}")
    d = index[nom]
    base = resoudre(d["inherits"], vus + (nom,)) if d.get("inherits") else {}
    base.update({k: v for k, v in d.items() if k != "inherits"})
    return base


def ecrire(sous_dossier, nom, profil):
    fichier = re.sub(r"[^A-Za-z0-9._-]+", "-", nom).strip("-") + ".json"
    os.makedirs(os.path.join(sortie, sous_dossier), exist_ok=True)
    profil["name"] = nom
    profil["from"] = "system"
    with open(os.path.join(sortie, sous_dossier, fichier), "w", encoding="utf-8") as o:
        json.dump(profil, o, indent=1, ensure_ascii=False, sort_keys=True)
    return f"{sous_dossier}/{fichier}"


def entier(v):
    v = v[0] if isinstance(v, list) and v else v
    try:
        return int(float(v))
    except (TypeError, ValueError):
        return None


resultat = {"orca": version, "machine": {"id": MACHINE, "nom": "Flashforge Adventurer 5M (buse 0,4 mm)", "fichier": ecrire("machine", MACHINE, resoudre(MACHINE))}, "qualites": [], "filaments": []}
for nom, affiche in QUALITES.items():
    p = resoudre(nom)
    if MACHINE not in p.get("compatible_printers", []):
        raise SystemExit(f"qualité incompatible : {nom}")
    resultat["qualites"].append({"id": nom, "nom": affiche, "fichier": ecrire("qualite", nom, p), "hauteur_couche": float(p["layer_height"])})

for nom in sorted(index):
    d = index[nom]
    if d.get("type") != "filament" or d.get("instantiation") != "true":
        continue
    p = resoudre(nom)
    if MACHINE not in p.get("compatible_printers", []):
        continue
    matiere = (p.get("filament_type") or [""])[0]
    resultat["filaments"].append({"id": nom, "nom": nom.replace(" @Flashforge", "").replace(" @FF AD5M", ""), "fichier": ecrire("filament", nom, p), "matiere": matiere, "buse_c": entier(p.get("nozzle_temperature")), "plateau_c": entier(p.get("textured_plate_temp") or p.get("hot_plate_temp"))})

# Flashforge d'abord, puis génériques, puis autres marques ; ordre alphabétique ensuite.
rang = lambda f: (0 if f["id"].startswith("Flashforge") else 1 if f["id"].startswith("Generic") else 2, f["nom"])
resultat["filaments"].sort(key=rang)
with open(os.path.join(sortie, "index.json"), "w", encoding="utf-8") as o:
    json.dump(resultat, o, indent=1, ensure_ascii=False)
print(f"profils Orca {version} : 1 machine, {len(resultat['qualites'])} qualités, {len(resultat['filaments'])} filaments")
