//! Adaptateur Flashforge Adventurer 5M : HTTP 8898 pour l'état, TCP 8899 en complément.
//!
//! Les requêtes vers une même imprimante sont faites l'une après l'autre (l'appelant ne doit pas
//! partager un `Adventurer5M` entre plusieurs tâches concurrentes sans les sérialiser).

use std::time::{Duration, SystemTime};

use super::client::{ClientTcp, PORT_TCP};
use super::http::{ClientHttp, Detail, Identifiants, PORT_HTTP, Produit};
use crate::erreur::Resultat;
use crate::modele::{Capacite, Capacites, EtatImprimante, Identite, Statut, Temperature, TravailEnCours};

/// Convertit le champ `status` de `/detail` (libellés documentés par ff-api, `ready` validé).
pub fn statut(texte: &str) -> Statut {
    match texte.trim().to_ascii_lowercase().as_str() {
        "ready" => Statut::Prete,
        "heating" => Statut::Chauffe,
        "printing" => Statut::Impression,
        "pausing" => Statut::PauseEnCours,
        "pause" | "paused" => Statut::EnPause,
        "canceling" => Statut::AnnulationEnCours,
        "cancel" => Statut::Annulee,
        "completed" => Statut::Terminee,
        "error" => Statut::Erreur,
        "calibrate_doing" => Statut::Calibration,
        "busy" | "downloading" | "loading" | "sending" | "unzipping" | "cloud_slicing" => {
            Statut::Occupee(texte.to_string())
        }
        _ => Statut::Inconnu(texte.to_string()),
    }
}

fn temperature(actuelle: Option<f64>, consigne: Option<f64>) -> Option<Temperature> {
    actuelle.map(|a| Temperature { actuelle: a, consigne: consigne.unwrap_or(0.0) })
}

fn non_vide(t: &Option<String>) -> Option<String> {
    t.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Construit l'état commun à partir de `/detail` (et de la position TCP si elle est connue).
pub fn etat_depuis_detail(d: &Detail, position: Option<(f64, f64, f64)>, horodatage: SystemTime) -> EtatImprimante {
    let st = d.status.as_deref().map(statut);
    let en_travail = st.as_ref().is_some_and(|s| s.travail_en_cours() || *s == Statut::Terminee);
    // Au repos, l'imprimante renvoie 0 partout : on n'affiche pas un « travail » fictif.
    let travail = if en_travail {
        TravailEnCours {
            fichier: non_vide(&d.print_file_name),
            progression: d.print_progress.map(|p| p.clamp(0.0, 1.0)),
            couche: d.print_layer,
            couches_total: d.target_print_layer.filter(|n| *n > 0),
            duree_ecoulee_s: d.print_duration,
            temps_restant_s: d.estimated_time,
        }
    } else {
        TravailEnCours::default()
    };
    let mut brut: Vec<(String, String)> = serde_json::to_value(d)
        .ok()
        .and_then(|v| v.as_object().cloned())
        .map(|o| {
            o.into_iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k, v.to_string().trim_matches('"').to_string()))
                .collect()
        })
        .unwrap_or_default();
    brut.sort();
    EtatImprimante {
        horodatage,
        statut: st,
        buse: temperature(d.right_temp, d.right_target_temp),
        plateau: temperature(d.plat_temp, d.plat_target_temp),
        travail,
        position,
        eclairage: d.light_status.as_deref().and_then(|l| match l {
            "open" => Some(true),
            "close" => Some(false),
            _ => None,
        }),
        code_erreur: non_vide(&d.error_code),
        espace_libre: d.remaining_disk_space,
        brut,
    }
}

/// Identité tirée de `/detail`.
pub fn identite_depuis_detail(d: &Detail) -> Identite {
    let volume_mm = d.measure.as_deref().and_then(|m| {
        let v: Vec<f64> = m.split(['X', 'x']).filter_map(|p| p.trim().parse().ok()).collect();
        (v.len() == 3).then(|| (v[0], v[1], v[2]))
    });
    Identite {
        modele: d.pid.filter(|p| *p == 35).map(|_| "Flashforge Adventurer 5M".to_string()),
        nom: non_vide(&d.name),
        firmware: non_vide(&d.firmware_version),
        numero_serie: None,
        adresse_ip: non_vide(&d.ip_addr),
        adresse_mac: non_vide(&d.mac_addr),
        buse_mm: d
            .nozzle_model
            .as_deref()
            .and_then(|n| n.trim().trim_end_matches("mm").trim().parse().ok()),
        volume_mm,
    }
}

/// Capacités en lecture de la série 5M (validées), complétées par `/product`.
/// Aucune capacité de commande n'est déclarée tant qu'elle n'a pas été validée (phase 2).
pub fn capacites(_produit: Option<&Produit>) -> Capacites {
    [
        Capacite::LectureTemperatures,
        Capacite::LectureProgression,
        Capacite::LecturePosition,
        Capacite::LectureEclairage,
        Capacite::LectureErreurs,
        Capacite::LectureStockage,
        // Commandes validées sur l'imprimante réelle (firmware 5.2.1).
        Capacite::CommandeEclairage,
        Capacite::EnvoiFichier,
        Capacite::DemarrageImpression,
        Capacite::PauseReprise,
    ]
    .into_iter()
    .collect()
}

/// Paramètres de connexion.
#[derive(Debug, Clone)]
pub struct Connexion {
    pub hote: String,
    pub port_http: u16,
    pub port_tcp: u16,
    pub identifiants: Identifiants,
    pub delai: Duration,
}

impl Connexion {
    pub fn nouvelle(hote: &str, identifiants: Identifiants) -> Self {
        Self {
            hote: hote.to_string(),
            port_http: PORT_HTTP,
            port_tcp: PORT_TCP,
            identifiants,
            delai: Duration::from_secs(5),
        }
    }
}

/// Imprimante connectée.
pub struct Adventurer5M {
    connexion: Connexion,
    http: ClientHttp,
    tcp: Option<ClientTcp>,
}

impl Adventurer5M {
    pub fn nouvelle(connexion: Connexion) -> Resultat<Self> {
        let http = ClientHttp::nouveau(
            &connexion.hote,
            connexion.port_http,
            connexion.identifiants.clone(),
            connexion.delai,
        )?;
        Ok(Self { connexion, http, tcp: None })
    }

    pub fn http(&self) -> &ClientHttp {
        &self.http
    }

    /// Lit l'état complet. La position (TCP) est facultative : son échec n'empêche pas la
    /// lecture de l'état, et la connexion TCP est rouverte au cycle suivant.
    pub async fn lire_etat(&mut self) -> Resultat<(EtatImprimante, Identite)> {
        let detail = self.http.detail().await?;
        let position = self.lire_position().await;
        let maintenant = SystemTime::now();
        let mut identite = identite_depuis_detail(&detail);
        identite.numero_serie = Some(self.connexion.identifiants.numero_serie.clone());
        Ok((etat_depuis_detail(&detail, position, maintenant), identite))
    }

    async fn lire_position(&mut self) -> Option<(f64, f64, f64)> {
        if self.tcp.is_none() {
            match ClientTcp::connecter(&self.connexion.hote, self.connexion.port_tcp, self.connexion.delai).await {
                Ok(c) => self.tcp = Some(c),
                Err(e) => {
                    tracing::debug!("position indisponible (connexion TCP) : {e}");
                    return None;
                }
            }
        }
        let tcp = self.tcp.as_ref()?;
        match tcp.position().await {
            Ok(p) => match (p.axe("X"), p.axe("Y"), p.axe("Z")) {
                (Some(x), Some(y), Some(z)) => Some((x, y, z)),
                _ => None,
            },
            Err(e) => {
                tracing::debug!("position indisponible : {e}");
                self.tcp = None;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flashforge::http::analyser_detail;

    const DETAIL: &str = include_str!("../../tests/donnees/http-detail-repos.json");

    #[test]
    fn etat_au_repos_sans_travail_fictif() {
        let d = analyser_detail(DETAIL).unwrap();
        let e = etat_depuis_detail(&d, Some((0.0, 0.0, 0.0)), SystemTime::UNIX_EPOCH);
        assert_eq!(e.statut, Some(Statut::Prete));
        assert_eq!(e.buse.unwrap().consigne, 0.0);
        assert!(e.plateau.is_some());
        assert_eq!(e.travail, TravailEnCours::default());
        assert_eq!(e.eclairage, Some(true));
        assert_eq!(e.code_erreur, None);
        assert!(e.brut.iter().any(|(k, v)| k == "status" && v == "ready"));
    }

    #[test]
    fn identite_reelle() {
        let i = identite_depuis_detail(&analyser_detail(DETAIL).unwrap());
        assert_eq!(i.modele.as_deref(), Some("Flashforge Adventurer 5M"));
        assert_eq!(i.buse_mm, Some(0.4));
        assert_eq!(i.volume_mm, Some((220.0, 220.0, 220.0)));
        assert_eq!(i.firmware.as_deref(), Some("5.2.1"));
    }

    #[test]
    fn statuts_documentes() {
        assert_eq!(statut("printing"), Statut::Impression);
        assert_eq!(statut("pause"), Statut::EnPause);
        assert_eq!(statut("downloading"), Statut::Occupee("downloading".into()));
        assert_eq!(statut("nouveau"), Statut::Inconnu("nouveau".into()));
    }

    #[test]
    fn travail_en_cours() {
        let d = analyser_detail(r#"{"code":0,"detail":{"status":"printing","printProgress":0.42,"printLayer":42,"targetPrintLayer":100,"printFileName":"cube.gcode.3mf","printDuration":300,"estimatedTime":420,"errorCode":""}}"#).unwrap();
        let e = etat_depuis_detail(&d, None, SystemTime::UNIX_EPOCH);
        assert_eq!(e.travail.progression, Some(0.42));
        assert_eq!(e.travail.couche, Some(42));
        assert_eq!(e.travail.couches_total, Some(100));
        assert_eq!(e.travail.fichier.as_deref(), Some("cube.gcode.3mf"));
        assert_eq!(e.travail.temps_restant_s, Some(420.0));
        assert_eq!(e.position, None);
        assert_eq!(e.buse, None);
    }
}
