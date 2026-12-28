//! Préparation d'une impression (page « Préparer ») : plateau, réglages du mode Simple, état du
//! découpage et aperçu des couches. Le découpage lui-même tourne hors du fil de l'interface
//! (voir [`Preparation::lancer`] et [`Preparation::terminer`]).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde::Serialize;
use serde_json::{Value, json};
use takumi_slicer::maillage::ObjetImporte;
use takumi_slicer::orca::{ErreurDecoupe, Moteur, Resultat};
use takumi_slicer::plateau::{Axe, Plateau};
use takumi_slicer::profils::{Profils, Reglages, SurchargeFilament};

use crate::filaments::{Bobine, PREFIXE_BOBINE};

/// Aperçu des couches d'un fichier découpé.
#[derive(Debug, Clone)]
pub struct Apercu {
    pub maillage: Arc<takumi_gcode::Maillage>,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Apercu {
    pub fn depuis_octets(octets: &[u8]) -> Result<Apercu, String> {
        let t = takumi_gcode::lire(octets).map_err(|e| e.to_string())?;
        if t.couches.is_empty() {
            return Err("aucune couche imprimée dans ce fichier".into());
        }
        Ok(Apercu { maillage: Arc::new(takumi_gcode::maillage(&t)), min: t.min, max: t.max })
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "etat", rename_all = "snake_case")]
pub enum Decoupe {
    Aucune,
    EnCours,
    Terminee { resultat: ResultatUi },
    Erreur { message: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultatUi {
    pub chemin: String,
    pub nom: String,
    pub duree: Option<String>,
    pub filament: Option<String>,
    pub couches: Option<u32>,
    pub avertissements: Vec<String>,
    /// Fichier découpé ouvert depuis l'ordinateur (et non produit par Takumi).
    pub ouvert: bool,
    pub filament_g: Option<f64>,
    /// Bobine choisie comme filament (sinon la bobine en place sera débitée).
    pub bobine: Option<u64>,
}

/// Instantané transmis au fil de découpage.
pub struct Travail {
    pub moteur: Moteur,
    pub profils: Profils,
    pub plateau: Plateau,
    pub reglages: Reglages,
    pub surcharge: SurchargeFilament,
    pub dossier: PathBuf,
    pub annuler: Arc<AtomicBool>,
}

pub struct Preparation {
    pub plateau: Plateau,
    reglages: Reglages,
    moteur: Result<(Moteur, Profils), String>,
    decoupe: Decoupe,
    apercu: Option<Apercu>,
    import_en_cours: bool,
    message: Option<String>,
    dossier: PathBuf,
    annuler: Arc<AtomicBool>,
    numero: u64,
    bobines: Vec<Bobine>,
    bobine_active: Option<u64>,
}

fn duree_texte(s: f64) -> String {
    let s = s.round() as u64;
    let (h, m) = (s / 3600, s % 3600 / 60);
    if h > 0 { format!("{h} h {m:02} min") } else if m > 0 { format!("{m} min {:02} s", s % 60) } else { format!("{} s", s % 60) }
}

fn nombre_fr(v: f64, decimales: usize) -> String {
    format!("{v:.decimales$}").replace('.', ",")
}

impl Preparation {
    /// `donnees` : dossier de données de Takumi (les découpages vont dans `preparation/`).
    pub fn nouvelle(donnees: &Path) -> Preparation {
        let dossier = donnees.join("preparation");
        let moteur = Moteur::trouver().map_err(|e| e.to_string()).and_then(|m| m.charger_profils().map(|p| (m, p)).map_err(|e| e.to_string()));
        if let Err(e) = &moteur {
            tracing::warn!("découpage indisponible : {e}");
        }
        let reglages = std::fs::read(dossier.join("reglages.json")).ok().and_then(|o| serde_json::from_slice(&o).ok()).unwrap_or_default();
        let mut p = Preparation { plateau: Plateau::default(), reglages, moteur, decoupe: Decoupe::Aucune, apercu: None, import_en_cours: false, message: None, dossier, annuler: Arc::new(AtomicBool::new(false)), numero: 0, bobines: Vec::new(), bobine_active: None };
        p.reglages = p.valider(&p.reglages);
        p
    }

    fn bobine(&self, filament: &str) -> Option<&Bobine> {
        let id: u64 = filament.strip_prefix(PREFIXE_BOBINE)?.parse().ok()?;
        self.bobines.iter().find(|b| b.id == id)
    }

    /// Réglages corrigés ; un filament « bobine:N » reste valable tant que la bobine existe.
    fn valider(&self, r: &Reglages) -> Reglages {
        let Ok((_, p)) = &self.moteur else { return r.clone() };
        match self.bobine(&r.filament) {
            Some(_) => {
                let mut v = p.valider(&Reglages { filament: String::new(), ..r.clone() });
                v.filament = r.filament.clone();
                v
            }
            None => p.valider(r),
        }
    }

    /// Bobines de l'onglet « Filaments » (proposées comme filaments) et bobine en place.
    pub fn definir_bobines(&mut self, bobines: Vec<Bobine>, active: Option<u64>) {
        let avant = self.bobine(&self.reglages.filament).cloned();
        self.bobines = bobines;
        self.bobine_active = active;
        let r = self.valider(&self.reglages);
        let apres = self.bobine(&self.reglages.filament).cloned();
        if r != self.reglages || avant != apres {
            self.reglages = r;
            self.modifie();
        }
    }

    pub fn apercu(&self) -> Option<&Apercu> {
        self.apercu.as_ref()
    }

    pub fn reglages(&self) -> &Reglages {
        &self.reglages
    }

    /// Toute modification du plateau ou des réglages rend le découpage précédent caduc.
    fn modifie(&mut self) {
        if !matches!(self.decoupe, Decoupe::EnCours) {
            self.decoupe = Decoupe::Aucune;
            self.apercu = None;
        }
        self.message = None;
    }

    pub fn debut_import(&mut self) {
        self.import_en_cours = true;
        self.message = None;
    }

    /// Ajoute les objets lus ; `erreurs` : fichiers non lus (nom, raison).
    pub fn fin_import(&mut self, objets: Vec<ObjetImporte>, erreurs: Vec<(String, String)>) {
        self.import_en_cours = false;
        if !objets.is_empty() {
            self.plateau.ajouter(objets);
            self.modifie();
        }
        if !erreurs.is_empty() {
            self.message = Some(erreurs.iter().map(|(n, e)| format!("« {n} » : {e}")).collect::<Vec<_>>().join("\n"));
        }
    }

    pub fn deplacer(&mut self, id: u64, x: f32, y: f32) {
        if self.plateau.deplacer(id, x, y) {
            self.modifie();
        }
    }

    pub fn tourner(&mut self, id: u64, axe: &str, degres: f32) {
        let axe = match axe {
            "x" => Axe::X,
            "y" => Axe::Y,
            _ => Axe::Z,
        };
        if self.plateau.tourner(id, axe, degres) {
            self.modifie();
        }
    }

    pub fn reinitialiser_rotation(&mut self, id: u64) {
        if self.plateau.reinitialiser_rotation(id) {
            self.modifie();
        }
    }

    pub fn echelle(&mut self, id: u64, pourcentage: f32) {
        if self.plateau.definir_echelle(id, pourcentage) {
            self.modifie();
        }
    }

    pub fn dupliquer(&mut self, id: u64) {
        if self.plateau.dupliquer(id).is_some() {
            self.modifie();
        }
    }

    pub fn retirer(&mut self, id: u64) {
        if self.plateau.retirer(id) {
            self.modifie();
        }
    }

    pub fn vider(&mut self) {
        self.plateau.vider();
        self.modifie();
    }

    pub fn disposer(&mut self) {
        self.plateau.disposer();
        self.modifie();
    }

    /// Réglages reçus de l'interface (JSON) ; enregistrés pour la prochaine fois.
    pub fn definir_reglages(&mut self, json: &str) {
        let Ok(r) = serde_json::from_str::<Reglages>(json) else { return };
        let r = self.valider(&r);
        if r != self.reglages {
            self.reglages = r;
            let _ = std::fs::create_dir_all(&self.dossier);
            let _ = std::fs::write(self.dossier.join("reglages.json"), serde_json::to_vec_pretty(&self.reglages).unwrap_or_default());
            self.modifie();
        }
    }

    /// Prépare un découpage ; `None` si impossible (raison dans l'état).
    pub fn lancer(&mut self) -> Option<Travail> {
        if matches!(self.decoupe, Decoupe::EnCours) {
            return None;
        }
        let (moteur, profils) = match &self.moteur {
            Ok(mp) => mp.clone(),
            Err(e) => {
                self.decoupe = Decoupe::Erreur { message: e.clone() };
                return None;
            }
        };
        if let Some(p) = self.plateau.verifier().first() {
            self.decoupe = Decoupe::Erreur { message: p.message.clone() };
            return None;
        }
        // Un seul dossier de découpage à la fois : le précédent (fichiers de Takumi) est effacé.
        if let Ok(entrees) = std::fs::read_dir(&self.dossier) {
            for e in entrees.flatten() {
                if e.file_name().to_string_lossy().starts_with("decoupe-") {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
        self.numero += 1;
        let horodatage = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let dossier = self.dossier.join(format!("decoupe-{horodatage}-{}", self.numero));
        self.annuler = Arc::new(AtomicBool::new(false));
        self.decoupe = Decoupe::EnCours;
        self.apercu = None;
        self.message = None;
        let (reglages, surcharge) = match self.bobine(&self.reglages.filament) {
            Some(b) => (Reglages { filament: b.profil.clone(), ..self.reglages.clone() }, SurchargeFilament { buse_c: b.buse_c, plateau_c: b.plateau_c }),
            None => (self.reglages.clone(), SurchargeFilament::default()),
        };
        Some(Travail { moteur, profils, plateau: self.plateau.clone(), reglages, surcharge, dossier, annuler: self.annuler.clone() })
    }

    pub fn annuler(&self) {
        self.annuler.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Résultat du fil de découpage (aperçu calculé dans ce fil).
    pub fn terminer(&mut self, r: Result<(Resultat, Apercu), ErreurDecoupe>) {
        match r {
            Ok((res, apercu)) => {
                let nom = res.fichier.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let filament = match (res.filament_g, res.filament_m) {
                    (Some(g), Some(m)) => Some(format!("{} g · {} m", nombre_fr(g, 1), nombre_fr(m, 2))),
                    (Some(g), None) => Some(format!("{} g", nombre_fr(g, 1))),
                    _ => None,
                };
                self.decoupe = Decoupe::Terminee { resultat: ResultatUi { chemin: res.fichier.to_string_lossy().into_owned(), nom, duree: res.duree_s.map(duree_texte), filament, couches: res.couches, avertissements: res.avertissements, ouvert: false, filament_g: res.filament_g, bobine: self.bobine(&self.reglages.filament).map(|b| b.id) } };
                self.apercu = Some(apercu);
            }
            Err(ErreurDecoupe::Annule) => self.decoupe = Decoupe::Aucune,
            Err(e) => self.decoupe = Decoupe::Erreur { message: e.to_string() },
        }
    }

    /// Fichier déjà découpé ouvert depuis l'ordinateur : aperçu et envoi, sans plateau.
    pub fn ouvrir_decoupe(&mut self, chemin: &Path, r: Result<(Apercu, Option<f64>, Option<u32>), String>) {
        match r {
            Ok((apercu, duree, couches)) => {
                let nom = chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.decoupe = Decoupe::Terminee { resultat: ResultatUi { chemin: chemin.to_string_lossy().into_owned(), nom, duree: duree.map(duree_texte), filament: None, couches, avertissements: vec![], ouvert: true, filament_g: None, bobine: None } };
                self.apercu = Some(apercu);
                self.message = None;
            }
            Err(e) => self.message = Some(format!("« {} » : {e}", chemin.display())),
        }
    }

    pub fn fermer_resultat(&mut self) {
        if !matches!(self.decoupe, Decoupe::EnCours) {
            self.decoupe = Decoupe::Aucune;
            self.apercu = None;
        }
    }

    pub fn noter(&mut self, message: String) {
        self.message = Some(message);
    }

    /// Modèle de présentation (JSON) pour la page « Préparer ».
    pub fn json(&self) -> Value {
        let objets: Vec<Value> = self
            .plateau
            .objets()
            .iter()
            .map(|o| {
                let e = o.etendue();
                json!({
                    "id": o.id, "nom": o.nom, "x": o.x, "y": o.y, "rotation": o.rotation,
                    "echelle": (o.echelle * 1000.0).round() / 10.0, "q": o.quaternion_scene(), "dz": e.dz,
                    "etendue": e, "hors": o.hors_plateau(), "triangles": o.maillage.nombre_triangles(),
                    "dimensions": format!("{} × {} × {} mm", nombre_fr((e.max_x - e.min_x) as f64, 1), nombre_fr((e.max_y - e.min_y) as f64, 1), nombre_fr(e.hauteur as f64, 1)),
                })
            })
            .collect();
        let (moteur, qualites, filaments) = match &self.moteur {
            Ok((_, p)) => {
                // Bobines d'abord, avec les températures effectives.
                let mut liste: Vec<Value> = self
                    .bobines
                    .iter()
                    .filter_map(|b| {
                        let base = p.filament(&b.profil)?;
                        Some(json!({
                            "id": format!("{PREFIXE_BOBINE}{}", b.id), "nom": format!("{} (ma bobine)", b.libelle()), "matiere": b.matiere,
                            "buse_c": b.buse_c.or(base.buse_c), "plateau_c": b.plateau_c.or(base.plateau_c), "bobine": true, "base": base.nom,
                        }))
                    })
                    .collect();
                liste.extend(p.index.filaments.iter().map(|f| json!(f)));
                (json!({ "disponible": true, "message": "", "orca": p.index.orca }), json!(p.index.qualites), json!(liste))
            }
            Err(e) => (json!({ "disponible": false, "message": e, "orca": null }), json!([]), json!([])),
        };
        // Filament suffisant sur la bobine qui sera débitée ?
        let manque = match &self.decoupe {
            Decoupe::Terminee { resultat } => resultat.filament_g.and_then(|g| {
                let b = resultat.bobine.or(self.bobine_active).and_then(|id| self.bobines.iter().find(|b| b.id == id))?;
                (b.restant_g < g).then(|| format!("Il reste environ {} g sur « {} », pour {} g nécessaires : prévoyez une autre bobine.", nombre_fr(b.restant_g, 0), b.libelle(), nombre_fr(g, 0)))
            }),
            _ => None,
        };
        let apercu = self.apercu.as_ref().map(|a| json!({ "debuts": a.maillage.debuts, "min": a.min, "max": a.max, "simplifie": a.maillage.simplifie }));
        json!({
            "moteur": moteur, "qualites": qualites, "filaments": filaments, "reglages": self.reglages,
            "objets": objets, "problemes": self.plateau.verifier(), "import_en_cours": self.import_en_cours,
            "message": self.message, "decoupe": self.decoupe, "apercu": apercu, "manque": manque,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use takumi_slicer::maillage::Maillage;

    fn objet(nom: &str) -> ObjetImporte {
        ObjetImporte { nom: nom.into(), maillage: Maillage { sommets: vec![[0., 0., 0.], [20., 0., 0.], [0., 20., 10.]] } }
    }

    #[test]
    fn modifications_et_etat_sans_moteur() {
        let d = std::env::temp_dir().join(format!("takumi-prep-{}", std::process::id()));
        let mut p = Preparation { moteur: Err("moteur absent".into()), ..Preparation::nouvelle(&d) };
        p.fin_import(vec![objet("A")], vec![("b.step".into(), "format non pris en charge".into())]);
        let v = p.json();
        assert_eq!(v["objets"].as_array().unwrap().len(), 1);
        assert_eq!(v["objets"][0]["dimensions"], "20,0 × 20,0 × 10,0 mm");
        assert!(v["message"].as_str().unwrap().contains("b.step"));
        assert_eq!(v["moteur"]["disponible"], false);
        // Sans moteur, le découpage est refusé avec la raison.
        assert!(p.lancer().is_none());
        assert_eq!(p.json()["decoupe"]["etat"], "erreur");
        assert_eq!(p.json()["decoupe"]["message"], "moteur absent");
        // Une modification efface l'erreur et l'éventuel résultat.
        let id = p.plateau.objets()[0].id;
        p.tourner(id, "x", 90.0);
        assert_eq!(p.json()["decoupe"]["etat"], "aucune");
        assert_eq!(p.json()["objets"][0]["rotation"][0], 90.0);
        p.echelle(id, 50.0);
        assert_eq!(p.json()["objets"][0]["echelle"], 50.0);
        p.vider();
        assert_eq!(p.json()["problemes"][0]["message"], "Le plateau est vide : ajoutez un modèle.");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bobine_choisie_comme_filament() {
        let d = std::env::temp_dir().join(format!("takumi-prep-bobine-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("f.json"), "{}").unwrap();
        let index = r#"{"orca":"2.5.4","machine":{"id":"M","nom":"M","fichier":"f.json"},
            "qualites":[{"id":"0.20mm Standard @Flashforge AD5M 0.4 Nozzle","nom":"Standard","fichier":"f.json","hauteur_couche":0.2}],
            "filaments":[{"id":"Flashforge PLA Basic","nom":"PLA","fichier":"f.json","matiere":"PLA","buse_c":220,"plateau_c":50},
                         {"id":"Generic HS PLA @Flashforge","nom":"Generic HS PLA","fichier":"f.json","matiere":"PLA","buse_c":220,"plateau_c":50}]}"#;
        std::fs::write(d.join("index.json"), index).unwrap();
        let moteur = Moteur { executable: d.join("AppRun"), profils: d.clone() };
        let profils = moteur.charger_profils().unwrap();
        let mut p = Preparation { moteur: Ok((moteur, profils)), ..Preparation::nouvelle(&d) };
        let b = Bobine { id: 3, marque: "DEEPLEE".into(), nom: "PLA+".into(), matiere: "PLA".into(), couleur: "#000000".into(), profil: "Generic HS PLA @Flashforge".into(), buse_c: Some(210), plateau_c: None, poids_initial_g: 1000.0, restant_g: 5.0, notes: String::new() };
        p.definir_bobines(vec![b], Some(3));
        p.definir_reglages(r#"{"qualite":"0.20mm Standard @Flashforge AD5M 0.4 Nozzle","filament":"bobine:3","remplissage":15,"supports":"aucun","bordure":false}"#);
        let v = p.json();
        assert_eq!(v["reglages"]["filament"], "bobine:3");
        assert_eq!(v["filaments"][0]["nom"], "DEEPLEE PLA+ (ma bobine)");
        assert_eq!(v["filaments"][0]["buse_c"], 210);
        p.fin_import(vec![objet("A")], vec![]);
        let t = p.lancer().unwrap();
        assert_eq!(t.reglages.filament, "Generic HS PLA @Flashforge");
        assert_eq!(t.surcharge, SurchargeFilament { buse_c: Some(210), plateau_c: None });
        // Bobine retirée : retour au filament par défaut.
        p.terminer(Err(ErreurDecoupe::Annule));
        p.definir_bobines(vec![], None);
        assert_eq!(p.json()["reglages"]["filament"], "Flashforge PLA Basic");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn textes_de_duree() {
        assert_eq!(duree_texte(843.0), "14 min 03 s");
        assert_eq!(duree_texte(3725.0), "1 h 02 min");
        assert_eq!(duree_texte(42.0), "42 s");
    }
}
