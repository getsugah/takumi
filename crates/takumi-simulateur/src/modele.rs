//! État simulé de l'imprimante, calculé uniquement à partir du temps écoulé (déterministe).
//!
//! Scénario « repos » : réponses **réelles** relevées sur l'Adventurer 5M (firmware v5.2.1).
//! Autres scénarios : réponses **synthétiques**. Leur forme suit les réponses réelles ; les
//! libellés d'état viennent de `ff-5mp-api-ts` ; les valeurs (durées, températures, nom de
//! fichier, code d'erreur) sont inventées pour les tests et ne décrivent pas l'imprimante.

use serde_json::{Value, json};

/// Réponse HTTP `/detail` réelle, imprimante au repos.
pub const DETAIL_REPOS: &str = include_str!("../../takumi-printer/tests/donnees/http-detail-repos.json");
/// Réponse HTTP `/product` réelle.
pub const PRODUIT: &str = include_str!("../../takumi-printer/tests/donnees/http-product.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    /// Imprimante au repos (réponses réelles).
    Repos,
    /// Chauffe puis impression, températures et progression évolutives (synthétique).
    Impression,
    /// Impression terminée (synthétique).
    Terminee,
    /// Imprimante en erreur (synthétique, code d'erreur fictif `SIMULATION`).
    Erreur,
    /// TCP : la connexion est fermée après quelques réponses.
    Coupure,
    /// TCP : réponse tronquée, sans ligne `ok`.
    Incomplete,
    /// TCP : la connexion est acceptée mais rien n'est répondu.
    Muette,
}

impl Scenario {
    pub const TOUS: [(&'static str, Scenario); 7] = [
        ("repos", Scenario::Repos),
        ("impression", Scenario::Impression),
        ("terminee", Scenario::Terminee),
        ("erreur", Scenario::Erreur),
        ("coupure", Scenario::Coupure),
        ("incomplete", Scenario::Incomplete),
        ("muette", Scenario::Muette),
    ];

    pub fn depuis_nom(nom: &str) -> Option<Self> {
        Self::TOUS.iter().find(|(n, _)| *n == nom).map(|(_, s)| *s)
    }
}

/// Paramètres de l'impression simulée.
#[derive(Debug, Clone)]
pub struct Impression {
    pub fichier: String,
    pub couches: u64,
    /// Durée de la chauffe, en secondes simulées.
    pub chauffe_s: f64,
    /// Durée de l'impression après la chauffe, en secondes simulées.
    pub duree_s: f64,
    pub consigne_buse: f64,
    pub consigne_plateau: f64,
    /// Temps passé à l'état « completed » avant le retour à « ready ». Sur l'Adventurer 5M
    /// réelle, c'est le temps que met l'utilisateur à valider le message de fin sur l'écran
    /// (de quelques secondes à plusieurs minutes) ; 0 simule une validation immédiate.
    pub fin_affichee_s: f64,
}

impl Default for Impression {
    fn default() -> Self {
        Self {
            fichier: "cube-simulation.gcode.3mf".into(),
            couches: 100,
            chauffe_s: 120.0,
            duree_s: 724.0,
            consigne_buse: 220.0,
            consigne_plateau: 55.0,
            fin_affichee_s: 5.0,
        }
    }
}

/// Miniature PNG 1×1 (synthétique) servie par `/gcodeThumb`.
pub const MINIATURE_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49,
    0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D,
    0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// Instantané de l'état simulé.
#[derive(Debug, Clone, PartialEq)]
pub struct Instantane {
    /// Valeur de `status` (HTTP `/detail`).
    pub statut: &'static str,
    /// Valeur de `MachineStatus` (TCP `M119`).
    pub etat_machine: &'static str,
    pub buse: (f64, f64),
    pub plateau: (f64, f64),
    /// Fraction 0..1.
    pub progression: f64,
    pub couche: (u64, u64),
    pub fichier: String,
    pub duree_ecoulee_s: f64,
    pub temps_restant_s: f64,
    pub code_erreur: &'static str,
}

const AMBIANTE_BUSE: f64 = 22.5;
const AMBIANTE_PLATEAU: f64 = 21.4;

/// Rapproche `depart` de `cible` (réponse du premier ordre, constante de temps `tau`).
fn approche(depart: f64, cible: f64, t: f64, tau: f64) -> f64 {
    cible + (depart - cible) * (-t.max(0.0) / tau).exp()
}

fn arrondi(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub fn instantane(scenario: Scenario, imp: &Impression, t: f64) -> Instantane {
    let repos = Instantane {
        statut: "ready",
        etat_machine: "READY",
        buse: (AMBIANTE_BUSE, 0.0),
        plateau: (AMBIANTE_PLATEAU, 0.0),
        progression: 0.0,
        couche: (0, 0),
        fichier: String::new(),
        duree_ecoulee_s: 0.0,
        temps_restant_s: 0.0,
        code_erreur: "",
    };
    match scenario {
        Scenario::Impression => {
            let (cb, cp) = (imp.consigne_buse, imp.consigne_plateau);
            let buse = arrondi(approche(AMBIANTE_BUSE, cb, t, imp.chauffe_s / 4.0));
            let plateau = arrondi(approche(AMBIANTE_PLATEAU, cp, t, imp.chauffe_s / 4.0));
            let impression_t = (t - imp.chauffe_s).clamp(0.0, imp.duree_s);
            let progression = impression_t / imp.duree_s;
            let fini = t >= imp.chauffe_s + imp.duree_s;
            if t >= imp.chauffe_s + imp.duree_s + imp.fin_affichee_s {
                // Comme la machine réelle : retour à « ready », compteurs remis à zéro.
                return repos;
            }
            // Comme la machine réelle : « printing » dès la préparation (chauffe, nivellement),
            // progression, couche et durée restant à 0 jusqu'à la première couche.
            let (statut, etat_machine) =
                if fini { ("completed", "BUILDING_COMPLETED") } else { ("printing", "BUILDING_FROM_SD") };
            Instantane {
                statut,
                etat_machine,
                buse: (buse, if fini { 0.0 } else { cb }),
                plateau: (plateau, if fini { 0.0 } else { cp }),
                progression,
                couche: (
                    ((progression * imp.couches as f64).ceil() as u64).min(imp.couches),
                    imp.couches,
                ),
                fichier: imp.fichier.clone(),
                duree_ecoulee_s: impression_t,
                temps_restant_s: (imp.duree_s - impression_t).max(0.0),
                code_erreur: "",
            }
        }
        Scenario::Terminee => Instantane {
            statut: "completed",
            etat_machine: "BUILDING_COMPLETED",
            progression: 1.0,
            couche: (imp.couches, imp.couches),
            fichier: imp.fichier.clone(),
            duree_ecoulee_s: imp.chauffe_s + imp.duree_s,
            ..repos
        },
        Scenario::Erreur => Instantane {
            statut: "error",
            etat_machine: "READY",
            code_erreur: "SIMULATION",
            ..repos
        },
        _ => repos,
    }
}

// ----- Réponses TCP -----

fn tcp(code: &str, lignes: &[String]) -> String {
    let mut r = format!("CMD {code} Received.\r\n");
    for l in lignes {
        r.push_str(l);
        r.push_str("\r\n");
    }
    r.push_str("ok\r\n");
    r
}

/// Réponse à une ligne de commande TCP (`~M105`…), `None` si la commande est inconnue
/// ou non autorisée par le simulateur (lecture seule pour l'instant).
pub fn reponse_tcp(commande: &str, s: &Instantane) -> Option<String> {
    let code = commande.trim().strip_prefix('~')?.split_whitespace().next()?;
    let r = match code {
        "M115" => tcp(code, &[
            "Machine Type: Flashforge Adventurer 5M".into(),
            "Machine Name: SNADV50000001".into(),
            "Firmware: v5.2.1".into(),
            "SN: SNADV50000001".into(),
            "X: 220 Y: 220 Z: 220".into(),
            "Tool Count: 1".into(),
            "Mac Address:02:00:00:00:5A:01 ".into(),
        ]),
        "M105" => tcp(code, &[format!(
            "T0:{:.1}/{:.1} T1:0.0/0.0 B:{:.1}/{:.1}",
            s.buse.0, s.buse.1, s.plateau.0, s.plateau.1
        )]),
        "M119" => tcp(code, &[
            "Endstop: X-max: 110 Y-max: 110 Z-min: 0".into(),
            format!("MachineStatus: {}", s.etat_machine),
            "MoveMode: READY".into(),
            "Status: S:1 L:0 J:0 F:0".into(),
            "LED: 1".into(),
            format!("CurrentFile:{}", if s.fichier.is_empty() { String::new() } else { format!(" {}", s.fichier) }),
        ]),
        "M114" => {
            // Synthétique : tête parquée en pause, sinon un cercle à la hauteur de la couche.
            let (x, y, z) = match s.statut {
                "pause" | "pausing" => (-105.0, -105.0, 100.0),
                "printing" if s.couche.0 > 0 => {
                    let a = s.progression * 2000.0;
                    (12.0 * a.cos(), 12.0 * a.sin(), s.couche.0 as f64 * 0.2)
                }
                _ => (0.0, 0.0, 0.0),
            };
            tcp(code, &[format!("X:{x:.3} Y:{y:.3} Z:{z:.3} A:0.000 B:0")])
        }
        // Hypothèse : « byte a/100 » exprime un pourcentage (à vérifier sur une vraie impression).
        "M27" => tcp(code, &[
            format!("SD printing byte {}/100", (s.progression * 100.0).floor() as u64),
            format!("Layer: {}/{}", s.couche.0, s.couche.1),
        ]),
        _ => return None,
    };
    Some(r)
}

// ----- Réponses HTTP -----

/// Corps JSON de `/detail` : la réponse réelle au repos, dont les champs dynamiques sont remplacés.
pub fn detail(s: &Instantane) -> Value {
    let mut v: Value = serde_json::from_str(DETAIL_REPOS).expect("donnée de test valide");
    let d = &mut v["detail"];
    d["status"] = json!(s.statut);
    d["rightTemp"] = json!(s.buse.0);
    d["rightTargetTemp"] = json!(s.buse.1);
    d["platTemp"] = json!(s.plateau.0);
    d["platTargetTemp"] = json!(s.plateau.1);
    d["printProgress"] = json!(s.progression);
    d["printLayer"] = json!(s.couche.0);
    d["targetPrintLayer"] = json!(s.couche.1);
    d["printFileName"] = json!(s.fichier);
    d["printDuration"] = json!(s.duree_ecoulee_s.round() as u64);
    d["estimatedTime"] = json!(s.temps_restant_s.round());
    d["errorCode"] = json!(s.code_erreur);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repos_reproduit_les_releves_reels() {
        let s = instantane(Scenario::Repos, &Impression::default(), 1000.0);
        assert_eq!(
            reponse_tcp("~M105", &s).unwrap(),
            "CMD M105 Received.\r\nT0:22.5/0.0 T1:0.0/0.0 B:21.4/0.0\r\nok\r\n"
        );
        assert_eq!(
            reponse_tcp("~M27", &s).unwrap(),
            "CMD M27 Received.\r\nSD printing byte 0/100\r\nLayer: 0/0\r\nok\r\n"
        );
        let reel: Value = serde_json::from_str(DETAIL_REPOS).unwrap();
        assert_eq!(detail(&s)["detail"]["status"], reel["detail"]["status"]);
    }

    #[test]
    fn impression_evolue() {
        let imp = Impression::default();
        let debut = instantane(Scenario::Impression, &imp, 0.0);
        assert_eq!(debut.statut, "printing");
        assert_eq!((debut.progression, debut.couche.0, debut.duree_ecoulee_s), (0.0, 0, 0.0));
        assert_eq!(debut.buse.0, 22.5);
        let chauffe = instantane(Scenario::Impression, &imp, 120.0);
        assert!(chauffe.buse.0 > 215.0 && chauffe.plateau.0 > 53.0);
        let milieu = instantane(Scenario::Impression, &imp, 120.0 + 362.0);
        assert_eq!(milieu.statut, "printing");
        assert!((milieu.progression - 0.5).abs() < 1e-9);
        assert_eq!(milieu.couche, (50, 100));
        let fin = instantane(Scenario::Impression, &imp, 120.0 + 724.0 + 1.0);
        assert_eq!(fin.statut, "completed");
        assert_eq!(fin.couche, (100, 100));
        assert_eq!(fin.buse.1, 0.0);
        let apres = instantane(Scenario::Impression, &imp, 120.0 + 724.0 + 6.0);
        assert_eq!(apres.statut, "ready");
        assert_eq!(apres.couche, (0, 0));
    }

    #[test]
    fn commande_inconnue_ou_physique_refusee() {
        let s = instantane(Scenario::Repos, &Impression::default(), 0.0);
        assert!(reponse_tcp("~G28", &s).is_none());
        assert!(reponse_tcp("~M104 S200", &s).is_none());
        assert!(reponse_tcp("M105", &s).is_none());
    }
}
