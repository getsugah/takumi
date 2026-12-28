//! Bobines de filament (onglet « Filaments ») : inventaire, profil de découpage propre à chaque
//! bobine (profil de base et températures de l'étiquette), bobine en place et consommation
//! estimée des impressions envoyées par Takumi. Enregistré dans `filaments.json`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Nombre d'entrées gardées dans le journal de consommation.
pub const JOURNAL_MAX: usize = 100;
/// Préfixe des identifiants de filament qui désignent une bobine (réglages de « Préparer »).
pub const PREFIXE_BOBINE: &str = "bobine:";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bobine {
    pub id: u64,
    pub marque: String,
    /// Nom libre (« PLA+ rapide noir »…).
    pub nom: String,
    pub matiere: String,
    /// Couleur « #RRGGBB ».
    pub couleur: String,
    /// Profil de découpage de base (identifiant d'un profil filament de takumi-orca).
    pub profil: String,
    /// Températures de l'étiquette ; `None` : celles du profil de base.
    pub buse_c: Option<u32>,
    pub plateau_c: Option<u32>,
    pub poids_initial_g: f64,
    pub restant_g: f64,
    #[serde(default)]
    pub notes: String,
}

impl Bobine {
    pub fn libelle(&self) -> String {
        let n = [self.marque.trim(), self.nom.trim()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
        if n.is_empty() { self.matiere.clone() } else { n }
    }
}

/// Impression lancée par Takumi, en attente de sa fin pour décompter le filament.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envoi {
    pub fichier: String,
    pub grammes: f64,
    pub bobine: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Consommation {
    /// Secondes depuis l'époque Unix.
    pub date: u64,
    pub bobine: u64,
    pub fichier: String,
    pub grammes: f64,
    /// « terminee » ou « annulee » (part imprimée seulement).
    pub issue: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Inventaire {
    pub bobines: Vec<Bobine>,
    pub active: Option<u64>,
    #[serde(default)]
    pub envois: Vec<Envoi>,
    #[serde(default)]
    pub journal: Vec<Consommation>,
    #[serde(default)]
    suivant: u64,
    #[serde(skip)]
    chemin: Option<PathBuf>,
}

fn maintenant() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn meme_fichier(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

impl Inventaire {
    /// Lit `<donnees>/filaments.json` (vide s'il n'existe pas ou est illisible, avec un avertissement).
    pub fn charger(donnees: &Path) -> Inventaire {
        let chemin = donnees.join("filaments.json");
        let mut inv: Inventaire = match std::fs::read(&chemin) {
            Ok(o) => serde_json::from_slice(&o).unwrap_or_else(|e| {
                tracing::warn!("{} illisible ({e}) : inventaire vide", chemin.display());
                Inventaire::default()
            }),
            Err(_) => Inventaire::default(),
        };
        inv.suivant = inv.suivant.max(inv.bobines.iter().map(|b| b.id).max().unwrap_or(0));
        inv.chemin = Some(chemin);
        inv
    }

    fn enregistrer(&self) -> std::io::Result<()> {
        let Some(c) = &self.chemin else { return Ok(()) };
        if let Some(d) = c.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = c.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap_or_default())?;
        std::fs::rename(tmp, c)
    }

    pub fn bobine(&self, id: u64) -> Option<&Bobine> {
        self.bobines.iter().find(|b| b.id == id)
    }

    /// Bobine désignée par un identifiant de filament « bobine:N ».
    pub fn bobine_de_filament(&self, filament: &str) -> Option<&Bobine> {
        filament.strip_prefix(PREFIXE_BOBINE).and_then(|n| n.parse().ok()).and_then(|id| self.bobine(id))
    }

    /// Ajoute (id = 0) ou remplace une bobine ; renvoie son identifiant.
    pub fn enregistrer_bobine(&mut self, mut b: Bobine) -> std::io::Result<u64> {
        b.poids_initial_g = b.poids_initial_g.clamp(1.0, 100_000.0);
        b.restant_g = b.restant_g.clamp(0.0, b.poids_initial_g);
        b.buse_c = b.buse_c.map(|t| t.clamp(150, 300));
        b.plateau_c = b.plateau_c.map(|t| t.min(110));
        if !b.couleur.starts_with('#') || b.couleur.len() != 7 {
            b.couleur = "#808080".into();
        }
        let id = if b.id == 0 || self.bobine(b.id).is_none() {
            self.suivant += 1;
            b.id = self.suivant;
            let id = b.id;
            self.bobines.push(b);
            if self.active.is_none() {
                self.active = Some(id);
            }
            id
        } else {
            let id = b.id;
            if let Some(x) = self.bobines.iter_mut().find(|x| x.id == id) {
                *x = b;
            }
            id
        };
        self.enregistrer()?;
        Ok(id)
    }

    pub fn retirer(&mut self, id: u64) -> std::io::Result<()> {
        self.bobines.retain(|b| b.id != id);
        self.envois.retain(|e| e.bobine != id);
        if self.active == Some(id) {
            self.active = None;
        }
        self.enregistrer()
    }

    pub fn activer(&mut self, id: u64) -> std::io::Result<()> {
        if self.bobine(id).is_some() {
            self.active = Some(id);
            self.enregistrer()?;
        }
        Ok(())
    }

    /// Impression lancée par Takumi : `bobine` (sinon la bobine en place) sera débitée à la fin.
    pub fn noter_envoi(&mut self, fichier: &str, grammes: f64, bobine: Option<u64>) -> std::io::Result<()> {
        let Some(bobine) = bobine.filter(|id| self.bobine(*id).is_some()).or(self.active) else { return Ok(()) };
        if !(grammes.is_finite() && grammes > 0.0) {
            return Ok(());
        }
        self.envois.retain(|e| !meme_fichier(&e.fichier, fichier));
        self.envois.push(Envoi { fichier: fichier.to_string(), grammes, bobine });
        self.envois.truncate(20);
        self.enregistrer()
    }

    /// Fin d'une impression (`terminee` ou annulée à `progression` entre 0 et 1) : débite la bobine
    /// si le fichier avait été lancé par Takumi.
    pub fn fin_impression(&mut self, fichier: &str, terminee: bool, progression: Option<f64>) -> Option<Consommation> {
        let i = self.envois.iter().position(|e| meme_fichier(&e.fichier, fichier))?;
        let envoi = self.envois.remove(i);
        let part = if terminee { 1.0 } else { progression.unwrap_or(0.0).clamp(0.0, 1.0) };
        let grammes = (envoi.grammes * part * 10.0).round() / 10.0;
        if let Some(b) = self.bobines.iter_mut().find(|b| b.id == envoi.bobine) {
            b.restant_g = (b.restant_g - grammes).max(0.0);
        }
        let c = Consommation { date: maintenant(), bobine: envoi.bobine, fichier: envoi.fichier, grammes, issue: if terminee { "terminee" } else { "annulee" }.into() };
        self.journal.insert(0, c.clone());
        self.journal.truncate(JOURNAL_MAX);
        if let Err(e) = self.enregistrer() {
            tracing::warn!("inventaire des filaments non enregistré : {e}");
        }
        Some(c)
    }

    /// Modèle de présentation (JSON) de l'onglet « Filaments ».
    pub fn json(&self) -> serde_json::Value {
        let bobines: Vec<_> = self
            .bobines
            .iter()
            .map(|b| {
                let mut v = serde_json::to_value(b).unwrap_or_default();
                v["libelle"] = b.libelle().into();
                v["pourcentage"] = ((b.restant_g / b.poids_initial_g * 100.0).round()).into();
                v["active"] = (self.active == Some(b.id)).into();
                v
            })
            .collect();
        let journal: Vec<_> = self
            .journal
            .iter()
            .map(|c| {
                let mut v = serde_json::to_value(c).unwrap_or_default();
                v["bobine_libelle"] = self.bobine(c.bobine).map(|b| b.libelle()).unwrap_or_else(|| "bobine retirée".into()).into();
                v
            })
            .collect();
        serde_json::json!({ "bobines": bobines, "active": self.active, "journal": journal })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bobine() -> Bobine {
        Bobine { id: 0, marque: "DEEPLEE".into(), nom: "PLA+ rapide".into(), matiere: "PLA".into(), couleur: "#202020".into(), profil: "Generic HS PLA @Flashforge".into(), buse_c: Some(215), plateau_c: None, poids_initial_g: 1000.0, restant_g: 1000.0, notes: String::new() }
    }

    #[test]
    fn inventaire_enregistre_et_relu() {
        let d = std::env::temp_dir().join(format!("takumi-filaments-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut inv = Inventaire::charger(&d);
        let id = inv.enregistrer_bobine(bobine()).unwrap();
        assert_eq!(inv.active, Some(id), "première bobine mise en place");
        let mut b = inv.bobine(id).unwrap().clone();
        b.restant_g = 5000.0;
        b.couleur = "rouge".into();
        inv.enregistrer_bobine(b).unwrap();
        let relu = Inventaire::charger(&d);
        assert_eq!(relu.bobines.len(), 1);
        assert_eq!(relu.bobines[0].restant_g, 1000.0, "restant limité au poids de la bobine");
        assert_eq!(relu.bobines[0].couleur, "#808080");
        assert_eq!(relu.bobines[0].libelle(), "DEEPLEE PLA+ rapide");
        assert_eq!(relu.bobine_de_filament(&format!("bobine:{id}")).map(|b| b.id), Some(id));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn consommation_a_la_fin_des_impressions() {
        let mut inv = Inventaire::default();
        let a = inv.enregistrer_bobine(bobine()).unwrap();
        let b = inv.enregistrer_bobine(bobine()).unwrap();
        // Bobine choisie dans « Préparer », sinon la bobine en place.
        inv.noter_envoi("Boat_PLA_14m3s.gcode.3mf", 12.0, Some(b)).unwrap();
        inv.noter_envoi("Cube.gcode.3mf", 4.0, None).unwrap();
        assert!(inv.fin_impression("inconnu.gcode", true, None).is_none());
        let c = inv.fin_impression("boat_pla_14m3s.gcode.3mf", true, None).unwrap();
        assert_eq!((c.bobine, c.grammes), (b, 12.0));
        assert_eq!(inv.bobine(b).unwrap().restant_g, 988.0);
        // Annulée à 25 % : seule la part imprimée est décomptée.
        let c = inv.fin_impression("Cube.gcode.3mf", false, Some(0.25)).unwrap();
        assert_eq!((c.bobine, c.grammes, c.issue.as_str()), (a, 1.0, "annulee"));
        assert_eq!(inv.journal.len(), 2);
        assert!(inv.fin_impression("Cube.gcode.3mf", true, None).is_none(), "décompté une seule fois");
        inv.retirer(a).unwrap();
        assert_eq!(inv.active, None);
        assert_eq!(inv.json()["journal"][0]["bobine_libelle"], "bobine retirée");
    }
}
