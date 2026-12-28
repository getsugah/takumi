//! Profils de découpage de l'Adventurer 5M (buse 0,4 mm), préparés à partir des profils
//! officiels Flashforge d'OrcaSlicer (`outils/orca-profils-ad5m.py`), et réglages du mode Simple.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ErreurProfils {
    #[error("profils de découpage introuvables dans {0} (paquet takumi-orca installé ?)")]
    Absents(PathBuf),
    #[error("profils de découpage illisibles ({0}) : {1}")]
    Illisibles(PathBuf, String),
    #[error("profil inconnu : « {0} »")]
    Inconnu(String),
    #[error("écriture des profils impossible : {0}")]
    Ecriture(#[from] std::io::Error),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Entree {
    pub id: String,
    pub nom: String,
    pub fichier: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Qualite {
    pub id: String,
    pub nom: String,
    pub fichier: String,
    pub hauteur_couche: f32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Filament {
    pub id: String,
    pub nom: String,
    pub fichier: String,
    /// Matière (PLA, PETG, ABS…).
    pub matiere: String,
    pub buse_c: Option<u32>,
    pub plateau_c: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Index {
    /// Version d'OrcaSlicer dont viennent les profils.
    pub orca: String,
    pub machine: Entree,
    pub qualites: Vec<Qualite>,
    pub filaments: Vec<Filament>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Supports {
    #[default]
    Aucun,
    /// Supports classiques, placés automatiquement sous les surplombs.
    Auto,
    /// Supports arborescents, plus faciles à retirer.
    Arbre,
}

/// Réglages du mode Simple.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Reglages {
    pub qualite: String,
    pub filament: String,
    /// Remplissage en pourcentage (0 à 100).
    pub remplissage: u8,
    pub supports: Supports,
    /// Bordure autour de la première couche (meilleure adhérence).
    pub bordure: bool,
    /// Première couche plus lente et retour progressif à la vitesse normale (meilleure adhérence
    /// des petites pièces). Activé par défaut, y compris pour les réglages enregistrés avant.
    #[serde(default = "vrai")]
    pub premiere_couche_lente: bool,
}

fn vrai() -> bool {
    true
}

/// Première couche lente : vitesses (mm/s) et nombre de couches pour revenir à la normale.
pub const PREMIERE_COUCHE_CONTOURS: u32 = 30;
pub const PREMIERE_COUCHE_REMPLISSAGE: u32 = 40;
pub const COUCHES_ACCELERATION: u32 = 3;

pub const QUALITE_DEFAUT: &str = "0.20mm Standard @Flashforge AD5M 0.4 Nozzle";
pub const FILAMENT_DEFAUT: &str = "Flashforge PLA Basic";

impl Default for Reglages {
    fn default() -> Self {
        Reglages { qualite: QUALITE_DEFAUT.into(), filament: FILAMENT_DEFAUT.into(), remplissage: 15, supports: Supports::Aucun, bordure: false, premiere_couche_lente: true }
    }
}

#[derive(Debug, Clone)]
pub struct Profils {
    pub dossier: PathBuf,
    pub index: Index,
}

/// Fichiers de profils complets prêts pour le moteur.
#[derive(Debug, Clone)]
pub struct JeuDeProfils {
    pub machine: PathBuf,
    pub processus: PathBuf,
    pub filament: PathBuf,
}

impl Profils {
    pub fn charger(dossier: &Path) -> Result<Profils, ErreurProfils> {
        let chemin = dossier.join("index.json");
        if !chemin.is_file() {
            return Err(ErreurProfils::Absents(dossier.to_path_buf()));
        }
        let texte = std::fs::read_to_string(&chemin).map_err(|e| ErreurProfils::Illisibles(chemin.clone(), e.to_string()))?;
        let index: Index = serde_json::from_str(&texte).map_err(|e| ErreurProfils::Illisibles(chemin.clone(), e.to_string()))?;
        let mut p = Profils { dossier: dossier.to_path_buf(), index };
        // Température affichée : celle du plateau réellement utilisé (les index de takumi-orca
        // 2.5.4-1 donnent celle du plateau « High Temp »).
        for i in 0..p.index.filaments.len() {
            if let Some(t) = p.lire(&p.index.filaments[i].fichier).ok().and_then(|f| temperature(&f, CLE_PLATEAU))
                && let Ok(t) = u32::try_from(t)
            {
                p.index.filaments[i].plateau_c = Some(t);
            }
        }
        Ok(p)
    }

    pub fn qualite(&self, id: &str) -> Option<&Qualite> {
        self.index.qualites.iter().find(|q| q.id == id)
    }

    pub fn filament(&self, id: &str) -> Option<&Filament> {
        self.index.filaments.iter().find(|f| f.id == id)
    }

    /// Réglages corrigés : profils inconnus remplacés par les valeurs par défaut.
    pub fn valider(&self, r: &Reglages) -> Reglages {
        let mut r = r.clone();
        if self.qualite(&r.qualite).is_none() {
            r.qualite = self.qualite(QUALITE_DEFAUT).or(self.index.qualites.first()).map(|q| q.id.clone()).unwrap_or_default();
        }
        if self.filament(&r.filament).is_none() {
            r.filament = self.filament(FILAMENT_DEFAUT).or(self.index.filaments.first()).map(|f| f.id.clone()).unwrap_or_default();
        }
        r.remplissage = r.remplissage.min(100);
        r
    }

    fn lire(&self, fichier: &str) -> Result<Map<String, Value>, ErreurProfils> {
        let c = self.dossier.join(fichier);
        let t = std::fs::read_to_string(&c).map_err(|e| ErreurProfils::Illisibles(c.clone(), e.to_string()))?;
        match serde_json::from_str(&t) {
            Ok(Value::Object(m)) => Ok(m),
            Ok(_) => Err(ErreurProfils::Illisibles(c, "objet JSON attendu".into())),
            Err(e) => Err(ErreurProfils::Illisibles(c, e.to_string())),
        }
    }

    /// Écrit dans `dossier` les trois profils, le processus étant ajusté par les réglages.
    pub fn ecrire_jeu(&self, r: &Reglages, dossier: &Path) -> Result<JeuDeProfils, ErreurProfils> {
        self.ecrire_jeu_avec(r, &SurchargeFilament::default(), dossier)
    }

    /// Comme [`Profils::ecrire_jeu`], avec les températures propres à une bobine.
    pub fn ecrire_jeu_avec(&self, r: &Reglages, s: &SurchargeFilament, dossier: &Path) -> Result<JeuDeProfils, ErreurProfils> {
        let q = self.qualite(&r.qualite).ok_or_else(|| ErreurProfils::Inconnu(r.qualite.clone()))?;
        let f = self.filament(&r.filament).ok_or_else(|| ErreurProfils::Inconnu(r.filament.clone()))?;
        let machine = self.lire(&self.index.machine.fichier)?;
        let mut processus = self.lire(&q.fichier)?;
        let mut filament = self.lire(&f.fichier)?;
        appliquer_reglages(&mut processus, r);
        // Sans type de plateau, le moteur en ligne de commande prend « Cool Plate » et ses
        // températures, pas celui de l'Adventurer 5M (`default_bed_type` du profil machine).
        processus.insert("curr_bed_type".into(), Value::String(TYPE_PLATEAU.into()));
        appliquer_temperatures(&mut filament, s);
        let jeu = JeuDeProfils { machine: dossier.join("machine.json"), processus: dossier.join("processus.json"), filament: dossier.join("filament.json") };
        std::fs::write(&jeu.machine, serde_json::to_vec_pretty(&machine).unwrap_or_default())?;
        std::fs::write(&jeu.processus, serde_json::to_vec_pretty(&processus).unwrap_or_default())?;
        std::fs::write(&jeu.filament, serde_json::to_vec_pretty(&filament).unwrap_or_default())?;
        Ok(jeu)
    }
}

/// Plateau de l'Adventurer 5M (PEI texturé), comme le profil machine d'Orca.
pub const TYPE_PLATEAU: &str = "Textured PEI Plate";
/// Clé de température du filament correspondant à `TYPE_PLATEAU`.
const CLE_PLATEAU: &str = "textured_plate_temp";

/// Températures d'une bobine (étiquette), à la place de celles du profil de base.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurchargeFilament {
    pub buse_c: Option<u32>,
    pub plateau_c: Option<u32>,
}

fn temperature(f: &Map<String, Value>, cle: &str) -> Option<i64> {
    match f.get(cle)? {
        Value::Array(a) => a.first()?.as_str()?.trim().parse().ok(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Applique les températures d'une bobine à un profil filament Orca (valeurs textuelles en
/// tableau). Buse : décalage, l'écart de première couche du profil est conservé. Plateau : la
/// valeur de l'étiquette partout (toutes couches, tous types de plateau).
pub fn appliquer_temperatures(f: &mut Map<String, Value>, s: &SurchargeFilament) {
    let mut decaler = |reference: &str, cles: &[String], cible: Option<u32>| {
        let (Some(cible), Some(origine)) = (cible, temperature(f, reference)) else { return };
        let delta = cible as i64 - origine;
        for c in cles {
            if let Some(v) = temperature(f, c) {
                f.insert(c.clone(), Value::Array(vec![Value::String((v + delta).max(0).to_string())]));
            }
        }
    };
    let buse: Vec<String> = ["nozzle_temperature", "nozzle_temperature_initial_layer"].map(String::from).to_vec();
    decaler("nozzle_temperature", &buse, s.buse_c);
    let plateaux: Vec<String> = ["hot_plate", "cool_plate", "eng_plate", "textured_plate"].iter().flat_map(|p| [format!("{p}_temp"), format!("{p}_temp_initial_layer")]).collect();
    if let Some(p) = s.plateau_c {
        for c in plateaux {
            f.insert(c, Value::Array(vec![Value::String(p.to_string())]));
        }
    }
    // Plage admise par le moteur élargie à la température choisie.
    if let Some(b) = s.buse_c.map(|b| b as i64) {
        if temperature(f, "nozzle_temperature_range_low").is_some_and(|v| v > b) {
            f.insert("nozzle_temperature_range_low".into(), Value::Array(vec![Value::String(b.to_string())]));
        }
        if temperature(f, "nozzle_temperature_range_high").is_some_and(|v| v < b) {
            f.insert("nozzle_temperature_range_high".into(), Value::Array(vec![Value::String(b.to_string())]));
        }
    }
}

/// Ajuste un profil de processus Orca (valeurs textuelles) selon les réglages du mode Simple.
pub fn appliquer_reglages(p: &mut Map<String, Value>, r: &Reglages) {
    let mut fixer = |k: &str, v: String| {
        p.insert(k.to_string(), Value::String(v));
    };
    fixer("sparse_infill_density", format!("{}%", r.remplissage.min(100)));
    match r.supports {
        Supports::Aucun => fixer("enable_support", "0".into()),
        Supports::Auto => {
            fixer("enable_support", "1".into());
            fixer("support_type", "normal(auto)".into());
        }
        Supports::Arbre => {
            fixer("enable_support", "1".into());
            fixer("support_type", "tree(auto)".into());
        }
    }
    if r.premiere_couche_lente {
        // Profil AD5M : 50 et 80 mm/s, puis 200 à 300 mm/s dès la deuxième couche.
        fixer("initial_layer_speed", PREMIERE_COUCHE_CONTOURS.to_string());
        fixer("initial_layer_infill_speed", PREMIERE_COUCHE_REMPLISSAGE.to_string());
        fixer("slow_down_layers", COUCHES_ACCELERATION.to_string());
    }
    if r.bordure {
        fixer("brim_type", "outer_only".into());
        fixer("brim_width", "5".into());
    } else {
        fixer("brim_type", "no_brim".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profils_essai() -> (PathBuf, Profils) {
        let d = std::env::temp_dir().join(format!("takumi-profils-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("m.json"), r#"{"name":"M","printable_height":"220"}"#).unwrap();
        std::fs::write(d.join("q.json"), r#"{"name":"Q","sparse_infill_density":"15%","enable_support":"0","support_type":"normal(auto)","brim_type":"auto_brim"}"#).unwrap();
        std::fs::write(d.join("f.json"), r#"{"name":"F","filament_type":["PLA"]}"#).unwrap();
        let index = format!(
            r#"{{"orca":"2.5.4","machine":{{"id":"M","nom":"M","fichier":"m.json"}},
            "qualites":[{{"id":"{QUALITE_DEFAUT}","nom":"Standard","fichier":"q.json","hauteur_couche":0.2}}],
            "filaments":[{{"id":"{FILAMENT_DEFAUT}","nom":"PLA","fichier":"f.json","matiere":"PLA","buse_c":220,"plateau_c":50}}]}}"#
        );
        std::fs::write(d.join("index.json"), index).unwrap();
        let p = Profils::charger(&d).unwrap();
        (d, p)
    }

    #[test]
    fn reglages_appliques_au_processus() {
        let (d, p) = profils_essai();
        let r = Reglages { remplissage: 40, supports: Supports::Arbre, bordure: true, ..Reglages::default() };
        let jeu = p.ecrire_jeu(&r, &d).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(&jeu.processus).unwrap()).unwrap();
        assert_eq!(v["sparse_infill_density"], "40%");
        assert_eq!(v["enable_support"], "1");
        assert_eq!(v["support_type"], "tree(auto)");
        assert_eq!(v["brim_type"], "outer_only");
        assert_eq!((v["initial_layer_speed"].as_str(), v["slow_down_layers"].as_str()), (Some("30"), Some("3")));
        // Réglages enregistrés avant ce réglage : première couche lente par défaut.
        let ancien: Reglages = serde_json::from_str(r#"{"qualite":"q","filament":"f","remplissage":15,"supports":"aucun","bordure":false}"#).unwrap();
        assert!(ancien.premiere_couche_lente);
        let m: Value = serde_json::from_slice(&std::fs::read(&jeu.machine).unwrap()).unwrap();
        assert_eq!(m["name"], "M");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn temperatures_de_la_bobine() {
        let mut f: Map<String, Value> = serde_json::from_str(r#"{"nozzle_temperature":["220"],"nozzle_temperature_initial_layer":["225"],"nozzle_temperature_range_low":["190"],"nozzle_temperature_range_high":["230"],"hot_plate_temp":["50"],"hot_plate_temp_initial_layer":["55"],"cool_plate_temp":["60"]}"#).unwrap();
        appliquer_temperatures(&mut f, &SurchargeFilament { buse_c: Some(235), plateau_c: Some(60) });
        let t = |k: &str| temperature(&f, k).unwrap();
        assert_eq!((t("nozzle_temperature"), t("nozzle_temperature_initial_layer"), t("nozzle_temperature_range_high")), (235, 240, 235));
        assert_eq!((t("hot_plate_temp"), t("hot_plate_temp_initial_layer"), t("cool_plate_temp")), (60, 60, 60));
        assert_eq!((t("textured_plate_temp"), t("textured_plate_temp_initial_layer")), (60, 60));
        let avant = f.clone();
        appliquer_temperatures(&mut f, &SurchargeFilament::default());
        assert_eq!(f, avant);
    }

    #[test]
    fn profils_inconnus_remplaces_et_dossier_absent() {
        let (d, p) = profils_essai();
        let r = p.valider(&Reglages { qualite: "?".into(), filament: "?".into(), remplissage: 250, ..Reglages::default() });
        assert_eq!((r.qualite.as_str(), r.filament.as_str(), r.remplissage), (QUALITE_DEFAUT, FILAMENT_DEFAUT, 100));
        assert!(matches!(Profils::charger(&d.join("rien")), Err(ErreurProfils::Absents(_))));
        std::fs::remove_dir_all(&d).ok();
    }
}
