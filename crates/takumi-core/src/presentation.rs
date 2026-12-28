//! Modèle de présentation du tableau de bord, calculé ici (testé) et sérialisé en JSON pour
//! l'interface. QML n'interprète pas les données : il affiche ce modèle.
//!
//! Une information indisponible est `null`, jamais une valeur inventée.

use std::time::SystemTime;

use serde::Serialize;
use takumi_printer::modele::Statut;

use crate::config::ImprimanteEnregistree;
use crate::format;
use crate::historique::{Impression, ResultatDeclare};
use crate::surveillance::{EtatConnexion, Vue};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Niveau {
    Information,
    Conseil,
    Avertissement,
    Erreur,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Alerte {
    pub niveau: Niveau,
    pub titre: String,
    pub texte: String,
    /// Clé d'aide pédagogique associée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aide: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Imprimante {
    pub configuree: bool,
    pub nom: Option<String>,
    pub modele: Option<String>,
    pub firmware: Option<String>,
    pub adresse: Option<String>,
    pub numero_serie: Option<String>,
    pub buse_mm: Option<f64>,
    pub volume: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Connexion {
    /// `aucune`, `connexion`, `connectee`, `injoignable`, `code_refuse`.
    pub code: &'static str,
    pub libelle: String,
    pub anciennete: Option<String>,
    pub anciennete_s: Option<f64>,
    /// Vrai si les valeurs affichées peuvent ne plus refléter l'état actuel.
    pub donnees_anciennes: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatutUi {
    pub code: String,
    pub libelle: String,
    pub travail: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TemperatureUi {
    pub actuelle: f64,
    pub consigne: f64,
    pub texte: String,
    pub consigne_texte: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TravailUi {
    pub fichier: Option<String>,
    pub progression_pct: Option<f64>,
    pub couche: Option<u64>,
    pub couches_total: Option<u64>,
    pub ecoule: Option<String>,
    pub restant: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TableauDeBord {
    pub imprimante: Imprimante,
    pub connexion: Connexion,
    pub statut: Option<StatutUi>,
    pub buse: Option<TemperatureUi>,
    pub plateau: Option<TemperatureUi>,
    pub travail: Option<TravailUi>,
    pub position: Option<String>,
    pub eclairage: Option<bool>,
    pub erreur: Option<String>,
    pub espace_libre: Option<String>,
    pub alertes: Vec<Alerte>,
    /// Points `[secondes avant maintenant (≤ 0), buse, consigne buse, plateau, consigne plateau]`.
    pub temperatures: Vec<[Option<f64>; 5]>,
    pub diagnostic: Vec<(String, String)>,
}

fn temperature(t: Option<takumi_printer::modele::Temperature>) -> Option<TemperatureUi> {
    t.map(|t| TemperatureUi {
        actuelle: t.actuelle,
        consigne: t.consigne,
        texte: format::temperature(t.actuelle),
        consigne_texte: (t.consigne > 0.0).then(|| format::temperature(t.consigne)),
    })
}

/// L'Adventurer 5M annonce « printing » dès l'acceptation du fichier, pendant la chauffe et le
/// nivellement, alors que rien n'est encore déposé : progression et couche restent à 0.
fn en_preparation(e: &takumi_printer::modele::EtatImprimante) -> bool {
    e.statut == Some(Statut::Impression)
        && e.travail.progression.is_none_or(|p| p <= 0.0)
        && e.travail.couche.is_none_or(|c| c == 0)
        && e.travail.duree_ecoulee_s.is_none_or(|d| d <= 0.0)
}

/// Tableau de bord quand aucune imprimante n'est configurée.
pub fn sans_imprimante() -> TableauDeBord {
    TableauDeBord {
        imprimante: Imprimante {
            configuree: false,
            nom: None,
            modele: None,
            firmware: None,
            adresse: None,
            numero_serie: None,
            buse_mm: None,
            volume: None,
        },
        connexion: Connexion {
            code: "aucune",
            libelle: "Aucune imprimante".into(),
            anciennete: None,
            anciennete_s: None,
            donnees_anciennes: false,
        },
        statut: None,
        buse: None,
        plateau: None,
        travail: None,
        position: None,
        eclairage: None,
        erreur: None,
        espace_libre: None,
        alertes: vec![],
        temperatures: vec![],
        diagnostic: vec![],
    }
}

/// Calcule le tableau de bord. `seuil_ancien_s` : au-delà, les données sont signalées anciennes.
pub fn tableau_de_bord(
    config: &ImprimanteEnregistree,
    vue: &Vue,
    maintenant: SystemTime,
    seuil_ancien_s: f64,
) -> TableauDeBord {
    let identite = vue.identite.clone().unwrap_or_default();
    let anciennete_s = vue.anciennete_s(maintenant);
    let (code, libelle) = match &vue.connexion {
        EtatConnexion::Connexion => ("connexion", "Connexion en cours…".to_string()),
        EtatConnexion::Connectee => ("connectee", "Connectée".to_string()),
        EtatConnexion::Injoignable { .. } => ("injoignable", "Imprimante injoignable".to_string()),
        EtatConnexion::CodeRefuse => ("code_refuse", "Code d'accès refusé".to_string()),
    };
    let donnees_anciennes = vue.etat.is_some()
        && (code != "connectee" || anciennete_s.is_some_and(|a| a > seuil_ancien_s));

    let mut alertes = Vec::new();
    match &vue.connexion {
        EtatConnexion::CodeRefuse => alertes.push(Alerte {
            niveau: Niveau::Erreur,
            titre: "Code d'accès refusé".into(),
            texte: "L'imprimante n'accepte plus le code enregistré. Relevez le « Printer ID » dans ses réglages réseau, puis saisissez-le dans Paramètres.".into(),
            aide: Some("code_acces"),
        }),
        EtatConnexion::Injoignable { erreur, tentatives } => alertes.push(Alerte {
            niveau: Niveau::Avertissement,
            titre: "Imprimante injoignable".into(),
            texte: format!(
                "Vérifiez qu'elle est allumée et connectée au même réseau. Nouvel essai automatique ({tentatives} tentative{}). Détail : {erreur}",
                if *tentatives > 1 { "s" } else { "" }
            ),
            aide: Some("adresse_ip"),
        }),
        _ => {}
    }
    if donnees_anciennes && let Some(a) = anciennete_s {
        alertes.push(Alerte {
            niveau: Niveau::Information,
            titre: "Informations anciennes".into(),
            texte: format!("Dernière réponse de l'imprimante {} : les valeurs affichées peuvent ne plus être à jour.", format::anciennete(a)),
            aide: Some("anciennete"),
        });
    }

    let etat = vue.etat.as_ref();
    let preparation = etat.is_some_and(en_preparation);
    if preparation {
        alertes.push(Alerte {
            niveau: Niveau::Information,
            titre: "Préparation de l'impression".into(),
            texte: "L'imprimante chauffe le plateau et la buse, puis nivelle le plateau si l'option est activée. Cela prend plusieurs minutes ; la progression démarrera ensuite.".into(),
            aide: Some("preparation"),
        });
    }
    if let Some(code_erreur) = etat.and_then(|e| e.code_erreur.clone()) {
        alertes.push(Alerte {
            niveau: Niveau::Erreur,
            titre: "L'imprimante signale une erreur".into(),
            texte: format!("Code « {code_erreur} ». Consultez l'écran de l'imprimante pour le message complet avant toute nouvelle action."),
            aide: Some("code_erreur"),
        });
    }
    if let Some(s) = etat.and_then(|e| e.statut.as_ref()) {
        match s {
            Statut::Chauffe if etat.is_some_and(|e| e.travail.progression.is_some_and(|p| p > 0.0)) => alertes.push(Alerte {
                niveau: Niveau::Information,
                titre: "Reprise de l'impression".into(),
                texte: "La buse, refroidie pendant la pause, est réchauffée (environ 20 s) ; l'impression continue ensuite là où elle s'était arrêtée.".into(),
                aide: Some("consigne"),
            }),
            Statut::Chauffe => alertes.push(Alerte {
                niveau: Niveau::Information,
                titre: "Chauffe en cours".into(),
                texte: "La buse et le plateau montent en température ; l'impression commencera ensuite.".into(),
                aide: Some("consigne"),
            }),
            Statut::Terminee => alertes.push(Alerte {
                niveau: Niveau::Conseil,
                titre: "Impression terminée".into(),
                texte: "Laissez refroidir le plateau avant de retirer l'objet : il se détache souvent plus facilement une fois froid. Validez ensuite le message de fin sur l'écran de l'imprimante ou avec « Valider la fin » (page Imprimante) ; Takumi le valide aussi de lui-même avant la prochaine impression confirmée.".into(),
                aide: Some("temperature_plateau"),
            }),
            Statut::Inconnu(t) => alertes.push(Alerte {
                niveau: Niveau::Information,
                titre: "État non reconnu".into(),
                texte: format!("L'imprimante annonce l'état « {t} », que Takumi ne connaît pas encore."),
                aide: Some("statut"),
            }),
            _ => {}
        }
    }

    let travail = etat.filter(|e| e.statut.as_ref().is_some_and(|s| s.travail_en_cours() || *s == Statut::Terminee)).map(|e| {
        let t = &e.travail;
        // Pendant la chauffe de reprise, l'imprimante annonce la dernière couche : non affichée.
        let couche_fiable = e.statut != Some(Statut::Chauffe);
        TravailUi {
            fichier: t.fichier.clone(),
            progression_pct: t.progression.map(|p| (p * 1000.0).round() / 10.0),
            couche: t.couche.filter(|_| couche_fiable),
            // Le total annoncé peut être faux (cube d'usine : 50 annoncées, fin à la couche 29) :
            // il n'est plus affiché une fois l'impression terminée.
            couches_total: t.couches_total.filter(|_| e.statut != Some(Statut::Terminee)),
            ecoule: t.duree_ecoulee_s.map(format::duree),
            restant: temps_restant(e),
        }
    });

    let temperatures = vue
        .temperatures
        .iter()
        .map(|p| {
            let dt = maintenant.duration_since(p.instant).map(|d| -d.as_secs_f64()).unwrap_or(0.0);
            [Some((dt * 10.0).round() / 10.0), p.buse, p.buse_consigne, p.plateau, p.plateau_consigne]
        })
        .collect();

    TableauDeBord {
        imprimante: Imprimante {
            configuree: true,
            nom: Some(config.nom.clone()),
            modele: identite.modele.or_else(|| Some(config.modele.clone())),
            firmware: identite.firmware,
            adresse: Some(config.hote.clone()),
            numero_serie: Some(config.numero_serie.clone()),
            buse_mm: identite.buse_mm,
            volume: identite.volume_mm.map(|(x, y, z)| format!("{x} × {y} × {z} mm")),
        },
        connexion: Connexion {
            code,
            libelle,
            anciennete: anciennete_s.map(format::anciennete),
            anciennete_s,
            donnees_anciennes,
        },
        statut: etat.and_then(|e| e.statut.as_ref()).map(|s| match preparation {
            true => StatutUi { code: "preparation".into(), libelle: "Préparation (chauffe, nivellement)".into(), travail: true },
            false => StatutUi { code: s.code().into(), libelle: s.libelle().into(), travail: s.travail_en_cours() },
        }),
        buse: temperature(etat.and_then(|e| e.buse)),
        plateau: temperature(etat.and_then(|e| e.plateau)),
        travail,
        position: etat
            .and_then(|e| e.position)
            .map(|(x, y, z)| format!("X {x:.2} · Y {y:.2} · Z {z:.2} mm").replace('.', ",")),
        eclairage: etat.and_then(|e| e.eclairage),
        erreur: etat.and_then(|e| e.code_erreur.clone()),
        espace_libre: etat.and_then(|e| e.espace_libre).map(|g| format!("{g:.2}").replace('.', ",")),
        alertes,
        temperatures,
        diagnostic: etat.map(|e| e.brut.clone()).unwrap_or_default(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LigneHistorique {
    pub id: i64,
    pub fichier: String,
    /// Secondes depuis 1970 (l'interface formate selon le fuseau local).
    pub debut: i64,
    pub debut_estime: bool,
    pub duree: Option<String>,
    pub en_cours: bool,
    pub statut: String,
    pub resultat: Option<&'static str>,
}

pub fn historique(lignes: &[Impression]) -> Vec<LigneHistorique> {
    lignes
        .iter()
        .map(|i| LigneHistorique {
            id: i.id,
            fichier: i.fichier.clone().unwrap_or_else(|| "Fichier inconnu".into()),
            debut: i.debut,
            debut_estime: i.debut_estime,
            duree: i.duree_s.map(format::duree),
            en_cours: i.fin.is_none(),
            statut: match i.statut_final.as_deref() {
                None => "En cours".into(),
                Some("terminee") => "Terminée".into(),
                Some("annulee") => "Annulée".into(),
                Some("erreur") => "Erreur".into(),
                Some("interrompue") => "Fin non observée".into(),
                Some(autre) => autre.into(),
            },
            resultat: i.resultat_declare.map(ResultatDeclare::code),
        })
        .collect()
}

/// Temps restant annoncé ; s'il manque (0 pour certains fichiers), estimation tirée de la
/// progression et du temps écoulé, signalée comme telle. Aucun temps une fois terminé.
fn temps_restant(e: &takumi_printer::modele::EtatImprimante) -> Option<String> {
    let t = &e.travail;
    match e.statut {
        Some(Statut::Terminee) => None,
        _ if t.temps_restant_s.is_some_and(|s| s > 0.0) => t.temps_restant_s.map(format::duree),
        Some(Statut::Impression) => match (t.progression, t.duree_ecoulee_s) {
            (Some(p), Some(d)) if (0.05..1.0).contains(&p) && d > 0.0 => {
                Some(format!("≈ {} (estimé)", format::duree(d * (1.0 - p) / p)))
            }
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::time::Duration;
    use takumi_printer::modele::{EtatImprimante, Identite, Temperature, TravailEnCours};

    fn config() -> ImprimanteEnregistree {
        ImprimanteEnregistree {
            numero_serie: "SN".into(),
            nom: "Atelier".into(),
            modele: "Flashforge Adventurer 5M".into(),
            hote: "192.168.1.79".into(),
            port_http: 8898,
            port_tcp: 8899,
        }
    }

    fn vue(connexion: EtatConnexion, statut: Statut, t: SystemTime) -> Vue {
        let mut e = EtatImprimante::vide(t);
        e.statut = Some(statut);
        e.buse = Some(Temperature { actuelle: 215.04, consigne: 220.0 });
        e.plateau = Some(Temperature { actuelle: 21.5, consigne: 0.0 });
        e.travail = TravailEnCours { progression: Some(0.4237), couche: Some(42), couches_total: Some(100), temps_restant_s: Some(420.0), ..Default::default() };
        Vue {
            connexion,
            identite: Some(Identite { buse_mm: Some(0.4), ..Default::default() }),
            etat: Some(e),
            derniere_reussite: Some(t),
            temperatures: VecDeque::new(),
        }
    }

    #[test]
    fn impression_en_cours() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
        let tb = tableau_de_bord(&config(), &vue(EtatConnexion::Connectee, Statut::Impression, t), t, 30.0);
        assert_eq!(tb.connexion.code, "connectee");
        assert!(!tb.connexion.donnees_anciennes);
        let tr = tb.travail.unwrap();
        assert_eq!(tr.progression_pct, Some(42.4));
        assert_eq!(tr.restant.as_deref(), Some("7 min 00 s"));
        assert_eq!(tb.buse.as_ref().unwrap().texte, "215,0 °C");
        assert_eq!(tb.plateau.unwrap().consigne_texte, None);
        assert!(tb.alertes.is_empty());
    }

    #[test]
    fn repos_sans_travail_et_donnees_anciennes_signalees() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
        let v = vue(EtatConnexion::Injoignable { erreur: "délai".into(), tentatives: 2 }, Statut::Prete, t);
        let tb = tableau_de_bord(&config(), &v, t + Duration::from_secs(185), 30.0);
        assert!(tb.travail.is_none());
        assert!(tb.connexion.donnees_anciennes);
        assert_eq!(tb.connexion.anciennete.as_deref(), Some("il y a 3 min"));
        assert_eq!(tb.alertes[0].niveau, Niveau::Avertissement);
        assert!(tb.alertes.iter().any(|a| a.niveau == Niveau::Information && a.texte.contains("il y a 3 min")));
    }

    #[test]
    fn preparation_avant_la_premiere_couche() {
        // Relevé réel : « printing », progression 0, couche 0, durée 0, plateau en chauffe.
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
        let mut v = vue(EtatConnexion::Connectee, Statut::Impression, t);
        if let Some(e) = v.etat.as_mut() {
            e.travail = TravailEnCours { progression: Some(0.0), couche: Some(0), couches_total: Some(60), duree_ecoulee_s: Some(0.0), ..Default::default() };
        }
        let tb = tableau_de_bord(&config(), &v, t, 30.0);
        let s = tb.statut.unwrap();
        assert_eq!(s.code, "preparation");
        assert!(s.travail);
        assert!(tb.travail.is_some());
        assert!(tb.alertes.iter().any(|a| a.aide == Some("preparation")));
        // Dès la première couche, retour à « Impression en cours ».
        if let Some(e) = v.etat.as_mut() {
            e.travail = TravailEnCours { progression: Some(0.04), couche: Some(5), couches_total: Some(60), duree_ecoulee_s: Some(73.0), ..Default::default() };
        }
        let tb = tableau_de_bord(&config(), &v, t, 30.0);
        assert_eq!(tb.statut.unwrap().code, "impression");
        assert!(!tb.alertes.iter().any(|a| a.aide == Some("preparation")));
    }

    #[test]
    fn json_stable() {
        let v = serde_json::to_value(sans_imprimante()).unwrap();
        assert_eq!(v["imprimante"]["configuree"], false);
        assert!(v["buse"].is_null());
        assert_eq!(v["connexion"]["code"], "aucune");
    }

    #[test]
    fn total_masque_a_la_fin_et_temps_restant_estime() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
        let construire = |v: &Vue| tableau_de_bord(&config(), v, t, 30.0);
        let mut v = vue(EtatConnexion::Connectee, Statut::Impression, t);
        let e = v.etat.as_mut().unwrap();
        e.statut = Some(Statut::Impression);
        e.travail = TravailEnCours { progression: Some(0.5), couche: Some(24), couches_total: Some(50), duree_ecoulee_s: Some(120.0), temps_restant_s: Some(0.0), ..Default::default() };
        let tr = construire(&v).travail.unwrap();
        assert_eq!(tr.restant.as_deref(), Some("≈ 2 min 00 s (estimé)"));
        assert_eq!(tr.couches_total, Some(50));
        let e = v.etat.as_mut().unwrap();
        e.statut = Some(Statut::Terminee);
        e.travail.couche = Some(29);
        e.travail.progression = Some(1.0);
        let tr = construire(&v).travail.unwrap();
        assert_eq!((tr.couche, tr.couches_total, tr.restant), (Some(29), None, None));
        // Préparation : progression nulle, temps inconnu plutôt qu'inventé.
        let e = v.etat.as_mut().unwrap();
        e.statut = Some(Statut::Impression);
        e.travail.progression = Some(0.0);
        assert_eq!(construire(&v).travail.unwrap().restant, None);
    }
}
