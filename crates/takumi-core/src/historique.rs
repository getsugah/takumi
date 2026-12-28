//! Historique local des impressions (SQLite).
//!
//! Les impressions sont déduites des changements d'état observés. Si Takumi démarre pendant
//! une impression, le début est estimé à partir de la durée écoulée annoncée par l'imprimante et
//! marqué comme tel.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use takumi_printer::modele::{EtatImprimante, Statut};

use crate::erreur::Resultat;

const MIGRATIONS: &[&str] = &["
CREATE TABLE impressions (
    id               INTEGER PRIMARY KEY,
    numero_serie     TEXT NOT NULL,
    fichier          TEXT,
    debut            INTEGER NOT NULL,      -- secondes depuis 1970 (UTC)
    debut_estime     INTEGER NOT NULL DEFAULT 0,
    fin              INTEGER,
    duree_s          REAL,
    couches_total    INTEGER,
    statut_final     TEXT,                  -- terminee, annulee, erreur, interrompue
    code_erreur      TEXT,
    resultat_declare TEXT,                  -- reussie, partielle, ratee (saisi par l'utilisateur)
    notes            TEXT
);
CREATE INDEX impressions_ouvertes ON impressions (numero_serie, fin);
", "
-- Dernière avancée observée : l'Adventurer 5M quitte l'état « terminée » dès que l'utilisateur
-- valide le message de fin sur l'écran ; si cet état est manqué, l'avancée permet de conclure.
ALTER TABLE impressions ADD COLUMN derniere_progression REAL;
ALTER TABLE impressions ADD COLUMN derniere_couche INTEGER;
"];

/// Résultat déclaré par l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultatDeclare {
    Reussie,
    Partielle,
    Ratee,
}

impl ResultatDeclare {
    pub fn code(self) -> &'static str {
        match self {
            Self::Reussie => "reussie",
            Self::Partielle => "partielle",
            Self::Ratee => "ratee",
        }
    }

    pub fn depuis_code(c: &str) -> Option<Self> {
        match c {
            "reussie" => Some(Self::Reussie),
            "partielle" => Some(Self::Partielle),
            "ratee" => Some(Self::Ratee),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Impression {
    pub id: i64,
    pub numero_serie: String,
    pub fichier: Option<String>,
    pub debut: i64,
    pub debut_estime: bool,
    pub fin: Option<i64>,
    pub duree_s: Option<f64>,
    pub couches_total: Option<i64>,
    pub statut_final: Option<String>,
    pub code_erreur: Option<String>,
    pub resultat_declare: Option<ResultatDeclare>,
    pub notes: Option<String>,
}

fn secondes(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub struct Historique {
    base: Connection,
}

impl Historique {
    pub fn ouvrir(chemin: &Path) -> Resultat<Self> {
        if let Some(d) = chemin.parent() {
            std::fs::create_dir_all(d).map_err(|source| crate::Erreur::Fichier {
                chemin: d.display().to_string(),
                source,
            })?;
        }
        Self::initialiser(Connection::open(chemin)?)
    }

    pub fn en_memoire() -> Resultat<Self> {
        Self::initialiser(Connection::open_in_memory()?)
    }

    fn initialiser(base: Connection) -> Resultat<Self> {
        base.pragma_update(None, "journal_mode", "WAL")?;
        let version: i64 = base.pragma_query_value(None, "user_version", |r| r.get(0))?;
        for (i, m) in MIGRATIONS.iter().enumerate().skip(version as usize) {
            base.execute_batch(m)?;
            base.pragma_update(None, "user_version", (i + 1) as i64)?;
        }
        Ok(Self { base })
    }

    fn ouverte(&self, numero_serie: &str) -> Resultat<Option<(i64, Option<String>)>> {
        Ok(self
            .base
            .query_row(
                "SELECT id, fichier FROM impressions WHERE numero_serie = ?1 AND fin IS NULL ORDER BY id DESC LIMIT 1",
                params![numero_serie],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    /// Met à jour l'historique avec un nouvel état observé. Renvoie l'identifiant de
    /// l'impression créée ou clôturée, le cas échéant.
    pub fn observer(&mut self, numero_serie: &str, etat: &EtatImprimante) -> Resultat<Option<i64>> {
        let Some(statut) = &etat.statut else { return Ok(None) };
        let maintenant = secondes(etat.horodatage);
        let ouverte = self.ouverte(numero_serie)?;
        let fichier = etat.travail.fichier.clone();
        // Avancée retenue seulement pendant l'impression proprement dite : pendant la chauffe de
        // reprise après une pause, l'Adventurer 5M annonce la dernière couche (relevé réel).
        let avancee = if *statut == Statut::Impression {
            (etat.travail.progression, etat.travail.couche.map(|c| c as i64))
        } else {
            (None, None)
        };

        if statut.travail_en_cours() {
            match ouverte {
                // Même travail (ou fichier inconnu) : rien à faire, hormis compléter les données.
                Some((id, f)) if f.is_none() || fichier.is_none() || f == fichier => {
                    self.base.execute(
                        "UPDATE impressions SET fichier = COALESCE(fichier, ?2), couches_total = COALESCE(?3, couches_total),
                         derniere_progression = COALESCE(?4, derniere_progression), derniere_couche = COALESCE(?5, derniere_couche)
                         WHERE id = ?1",
                        params![
                            id,
                            fichier,
                            etat.travail.couches_total.map(|c| c as i64),
                            avancee.0,
                            avancee.1
                        ],
                    )?;
                    Ok(None)
                }
                autre => {
                    // Un autre travail a commencé sans que la fin du précédent ait été vue.
                    if let Some((id, _)) = autre {
                        self.cloturer(id, maintenant, "interrompue", None)?;
                    }
                    let (debut, estime) = match etat.travail.duree_ecoulee_s {
                        Some(d) if d > 5.0 => (maintenant - d as i64, true),
                        _ => (maintenant, false),
                    };
                    self.base.execute(
                        "INSERT INTO impressions (numero_serie, fichier, debut, debut_estime, couches_total, derniere_progression, derniere_couche)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![
                            numero_serie,
                            fichier,
                            debut,
                            estime as i64,
                            etat.travail.couches_total.map(|c| c as i64),
                            avancee.0,
                            avancee.1
                        ],
                    )?;
                    Ok(Some(self.base.last_insert_rowid()))
                }
            }
        } else if let Some((id, _)) = ouverte {
            let final_ = match statut {
                Statut::Terminee => "terminee",
                Statut::Annulee => "annulee",
                Statut::Erreur => "erreur",
                // État final manqué (retour direct à « prête ») : terminée si la fin a été vue.
                _ if self.fin_atteinte(id)? => "terminee",
                _ => "interrompue",
            };
            self.cloturer(id, maintenant, final_, etat.code_erreur.as_deref())?;
            Ok(Some(id))
        } else {
            Ok(None)
        }
    }

    /// Vrai si la dernière avancée observée montre que l'impression était allée au bout.
    fn fin_atteinte(&self, id: i64) -> Resultat<bool> {
        let (progression, couche, total): (Option<f64>, Option<i64>, Option<i64>) = self.base.query_row(
            "SELECT derniere_progression, derniere_couche, couches_total FROM impressions WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        // La dernière couche seule ne suffit pas : la progression doit aussi être presque complète.
        let par_couche = matches!((couche, total), (Some(c), Some(n)) if n > 0 && c >= n) && progression.is_some_and(|p| p >= 0.9);
        Ok(progression.is_some_and(|p| p >= 0.999) || par_couche)
    }

    fn cloturer(&self, id: i64, fin: i64, statut_final: &str, code_erreur: Option<&str>) -> Resultat<()> {
        self.base.execute(
            "UPDATE impressions SET fin = ?2, duree_s = ?2 - debut, statut_final = ?3, code_erreur = ?4 WHERE id = ?1",
            params![id, fin, statut_final, code_erreur],
        )?;
        Ok(())
    }

    pub fn declarer_resultat(&self, id: i64, resultat: Option<ResultatDeclare>, notes: Option<&str>) -> Resultat<()> {
        self.base.execute(
            "UPDATE impressions SET resultat_declare = ?2, notes = ?3 WHERE id = ?1",
            params![id, resultat.map(|r| r.code()), notes],
        )?;
        Ok(())
    }

    /// Impressions les plus récentes d'abord.
    pub fn liste(&self, limite: usize) -> Resultat<Vec<Impression>> {
        let mut req = self.base.prepare(
            "SELECT id, numero_serie, fichier, debut, debut_estime, fin, duree_s, couches_total, statut_final, code_erreur, resultat_declare, notes
             FROM impressions ORDER BY debut DESC, id DESC LIMIT ?1",
        )?;
        let lignes = req.query_map(params![limite as i64], |r| {
            Ok(Impression {
                id: r.get(0)?,
                numero_serie: r.get(1)?,
                fichier: r.get(2)?,
                debut: r.get(3)?,
                debut_estime: r.get::<_, i64>(4)? != 0,
                fin: r.get(5)?,
                duree_s: r.get(6)?,
                couches_total: r.get(7)?,
                statut_final: r.get(8)?,
                code_erreur: r.get(9)?,
                resultat_declare: r.get::<_, Option<String>>(10)?.as_deref().and_then(ResultatDeclare::depuis_code),
                notes: r.get(11)?,
            })
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use takumi_printer::modele::TravailEnCours;

    fn etat(t: u64, statut: Statut, fichier: Option<&str>, ecoule: Option<f64>) -> EtatImprimante {
        let mut e = EtatImprimante::vide(UNIX_EPOCH + Duration::from_secs(t));
        e.statut = Some(statut);
        e.travail = TravailEnCours {
            fichier: fichier.map(String::from),
            duree_ecoulee_s: ecoule,
            couches_total: Some(100),
            ..Default::default()
        };
        e
    }

    #[test]
    fn cycle_complet() {
        let mut h = Historique::en_memoire().unwrap();
        assert_eq!(h.observer("SN", &etat(1000, Statut::Prete, None, None)).unwrap(), None);
        let id = h.observer("SN", &etat(1010, Statut::Chauffe, Some("cube.3mf"), Some(0.0))).unwrap().unwrap();
        assert_eq!(h.observer("SN", &etat(1100, Statut::Impression, Some("cube.3mf"), Some(90.0))).unwrap(), None);
        assert_eq!(h.observer("SN", &etat(1900, Statut::Terminee, Some("cube.3mf"), None)).unwrap(), Some(id));
        assert_eq!(h.observer("SN", &etat(1910, Statut::Prete, None, None)).unwrap(), None);
        h.declarer_resultat(id, Some(ResultatDeclare::Reussie), Some("parfait")).unwrap();
        let l = h.liste(10).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].duree_s, Some(890.0));
        assert_eq!(l[0].statut_final.as_deref(), Some("terminee"));
        assert!(!l[0].debut_estime);
        assert_eq!(l[0].resultat_declare, Some(ResultatDeclare::Reussie));
    }

    fn avancee(mut e: EtatImprimante, progression: f64, couche: u64) -> EtatImprimante {
        e.travail.progression = Some(progression);
        e.travail.couche = Some(couche);
        e
    }

    #[test]
    fn etat_termine_manque_mais_fin_observee() {
        // Comportement réel : « completed » disparaît dès la validation du message sur l'écran.
        let mut h = Historique::en_memoire().unwrap();
        let id = h.observer("SN", &avancee(etat(1000, Statut::Impression, Some("a.3mf"), Some(0.0)), 0.0, 0)).unwrap().unwrap();
        h.observer("SN", &avancee(etat(1400, Statut::Impression, Some("a.3mf"), Some(400.0)), 0.92, 59)).unwrap();
        h.observer("SN", &avancee(etat(1480, Statut::Impression, Some("a.3mf"), Some(480.0)), 1.0, 100)).unwrap();
        assert_eq!(h.observer("SN", &etat(1490, Statut::Prete, None, None)).unwrap(), Some(id));
        assert_eq!(h.liste(1).unwrap()[0].statut_final.as_deref(), Some("terminee"));
    }

    #[test]
    fn couche_fantome_pendant_la_reprise_ignoree() {
        // Relevé réel : pendant la chauffe de reprise, printLayer = 60/60 et progression 0,06.
        let mut h = Historique::en_memoire().unwrap();
        h.observer("SN", &avancee(etat(1000, Statut::Impression, Some("a.3mf"), Some(80.0)), 0.06, 6)).unwrap();
        h.observer("SN", &avancee(etat(1010, Statut::Chauffe, Some("a.3mf"), Some(87.0)), 0.06, 100)).unwrap();
        h.observer("SN", &etat(1020, Statut::Prete, None, None)).unwrap();
        assert_eq!(h.liste(1).unwrap()[0].statut_final.as_deref(), Some("interrompue"));
    }

    #[test]
    fn retour_a_pret_avant_la_fin_reste_interrompue() {
        let mut h = Historique::en_memoire().unwrap();
        h.observer("SN", &avancee(etat(1000, Statut::Impression, Some("a.3mf"), Some(0.0)), 0.4, 40)).unwrap();
        // Une lecture sans avancée ne doit pas effacer la dernière connue.
        h.observer("SN", &etat(1010, Statut::Impression, Some("a.3mf"), Some(10.0))).unwrap();
        h.observer("SN", &etat(1020, Statut::Prete, None, None)).unwrap();
        assert_eq!(h.liste(1).unwrap()[0].statut_final.as_deref(), Some("interrompue"));
    }

    #[test]
    fn migration_depuis_la_version_1() {
        let base = Connection::open_in_memory().unwrap();
        base.execute_batch(MIGRATIONS[0]).unwrap();
        base.pragma_update(None, "user_version", 1).unwrap();
        base.execute("INSERT INTO impressions (numero_serie, debut) VALUES ('SN', 1)", []).unwrap();
        let mut h = Historique::initialiser(base).unwrap();
        h.observer("SN", &etat(5, Statut::Prete, None, None)).unwrap();
        assert_eq!(h.liste(1).unwrap()[0].statut_final.as_deref(), Some("interrompue"));
    }

    #[test]
    fn demarrage_en_cours_d_impression_et_changement_de_fichier() {
        let mut h = Historique::en_memoire().unwrap();
        h.observer("SN", &etat(5000, Statut::Impression, Some("a.3mf"), Some(600.0))).unwrap();
        h.observer("SN", &etat(6000, Statut::Impression, Some("b.3mf"), Some(10.0))).unwrap();
        h.observer("SN", &etat(7000, Statut::Erreur, Some("b.3mf"), None)).unwrap();
        let l = h.liste(10).unwrap();
        assert_eq!(l.len(), 2);
        let a = l.iter().find(|i| i.fichier.as_deref() == Some("a.3mf")).unwrap();
        assert!(a.debut_estime);
        assert_eq!(a.debut, 4400);
        assert_eq!(a.statut_final.as_deref(), Some("interrompue"));
        let b = l.iter().find(|i| i.fichier.as_deref() == Some("b.3mf")).unwrap();
        assert_eq!(b.statut_final.as_deref(), Some("erreur"));
    }

    #[test]
    fn migrations_idempotentes() {
        let d = std::env::temp_dir().join(format!("takumi-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let chemin = d.join("h.sqlite");
        Historique::ouvrir(&chemin).unwrap();
        let h = Historique::ouvrir(&chemin).unwrap();
        assert!(h.liste(1).unwrap().is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
