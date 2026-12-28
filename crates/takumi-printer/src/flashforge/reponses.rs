//! Analyse des réponses texte du port TCP 8899.
//!
//! Une réponse a la forme :
//! ```text
//! CMD M115 Received.
//! <lignes de données>
//! ok
//! ```
//! Les valeurs dont la signification n'est pas établie sont conservées brutes.

use crate::erreur::{Erreur, Resultat};

/// Vérifie l'en-tête `CMD Mxxx Received.` et la ligne finale `ok`, puis renvoie les
/// lignes de données (sans espaces de fin de ligne).
pub fn corps<'a>(code: &str, reponse: &'a str) -> Resultat<Vec<&'a str>> {
    let lignes: Vec<&str> = reponse
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .collect();
    let attendu = format!("CMD {code} Received.");
    let inattendue = || Erreur::ReponseInattendue {
        commande: code.to_string(),
        recu: reponse.to_string(),
    };
    match (lignes.first(), lignes.last()) {
        (Some(premiere), Some(derniere))
            if lignes.len() >= 2 && premiere.trim() == attendu && derniere.trim() == "ok" =>
        {
            Ok(lignes[1..lignes.len() - 1].to_vec())
        }
        _ => Err(inattendue()),
    }
}

fn valeur<'a>(lignes: &[&'a str], cle: &str) -> Option<&'a str> {
    lignes
        .iter()
        .find_map(|l| l.trim().strip_prefix(cle))
        .map(str::trim)
}

fn nombre<T: std::str::FromStr>(texte: &str, champ: &'static str, ligne: &str) -> Resultat<T> {
    texte.trim().parse().map_err(|_| Erreur::Analyse {
        champ,
        ligne: ligne.to_string(),
    })
}

/// Découpe `X:0.000 Y:0.000 B:0` en paires (clé, valeur). Accepte `X: 220` (espace après « : »).
fn paires(ligne: &str) -> Vec<(String, String)> {
    let mut resultat = Vec::new();
    let mut cle: Option<String> = None;
    for jeton in ligne.split_whitespace() {
        if let Some((k, v)) = jeton.split_once(':') {
            if v.is_empty() {
                cle = Some(k.to_string());
            } else {
                resultat.push((k.to_string(), v.to_string()));
                cle = None;
            }
        } else if let Some(k) = cle.take() {
            resultat.push((k, jeton.to_string()));
        }
    }
    resultat
}

/// Réponse à `~M115` : identification de l'imprimante.
#[derive(Debug, Clone, PartialEq)]
pub struct Identification {
    pub type_machine: Option<String>,
    pub nom: Option<String>,
    pub firmware: Option<String>,
    pub numero_serie: Option<String>,
    /// Volume d'impression annoncé (X, Y, Z) en mm.
    pub volume_mm: Option<(f64, f64, f64)>,
    pub nombre_outils: Option<u32>,
    pub adresse_mac: Option<String>,
}

pub fn identification(reponse: &str) -> Resultat<Identification> {
    let lignes = corps("M115", reponse)?;
    let volume_mm = match lignes.iter().find(|l| l.trim_start().starts_with("X:")) {
        Some(ligne) => {
            let p = paires(ligne);
            let axe = |a: &str| p.iter().find(|(k, _)| k == a).map(|(_, v)| v.clone());
            match (axe("X"), axe("Y"), axe("Z")) {
                (Some(x), Some(y), Some(z)) => Some((
                    nombre(&x, "volume X", ligne)?,
                    nombre(&y, "volume Y", ligne)?,
                    nombre(&z, "volume Z", ligne)?,
                )),
                _ => None,
            }
        }
        None => None,
    };
    let nombre_outils = match valeur(&lignes, "Tool Count:") {
        Some(v) => Some(nombre(v, "nombre d'outils", v)?),
        None => None,
    };
    let texte = |cle: &str| valeur(&lignes, cle).filter(|v| !v.is_empty()).map(String::from);
    Ok(Identification {
        type_machine: texte("Machine Type:"),
        nom: texte("Machine Name:"),
        firmware: texte("Firmware:"),
        numero_serie: texte("SN:"),
        volume_mm,
        nombre_outils,
        adresse_mac: texte("Mac Address:"),
    })
}

/// Température actuelle et consigne, en °C. Une consigne de 0 signifie « pas de chauffe demandée ».
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Temperature {
    pub actuelle: f64,
    pub consigne: f64,
}

/// Réponse à `~M105`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Temperatures {
    /// Extrudeuses dans l'ordre de leur numéro (`T0`, `T1`…), telles que l'imprimante les annonce.
    /// L'Adventurer 5M annonce `T1` alors qu'elle n'a qu'une extrudeuse : se fier à `M115`.
    pub extrudeuses: Vec<(u32, Temperature)>,
    pub plateau: Option<Temperature>,
}

pub fn temperatures(reponse: &str) -> Resultat<Temperatures> {
    let lignes = corps("M105", reponse)?;
    let mut t = Temperatures::default();
    for ligne in &lignes {
        for (cle, v) in paires(ligne) {
            let (a, c) = v.split_once('/').ok_or(Erreur::Analyse {
                champ: "température",
                ligne: ligne.to_string(),
            })?;
            let mesure = Temperature {
                actuelle: nombre(a, "température actuelle", ligne)?,
                consigne: nombre(c, "consigne de température", ligne)?,
            };
            if cle == "B" {
                t.plateau = Some(mesure);
            } else if let Some(n) = cle.strip_prefix('T') {
                t.extrudeuses.push((nombre(n, "numéro d'extrudeuse", ligne)?, mesure));
            }
        }
    }
    Ok(t)
}

/// État de la machine (`MachineStatus`). Les libellés autres que `READY` n'ont pas encore été
/// observés sur l'imprimante de référence : ils proviennent de `ff-5mp-api-ts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EtatMachine {
    /// `READY` (observé).
    Prete,
    /// `BUILDING_FROM_SD` (documenté par ff-5mp-api-ts, non observé).
    ImpressionEnCours,
    /// `BUILDING_COMPLETED` (documenté par ff-5mp-api-ts, non observé).
    ImpressionTerminee,
    /// `PAUSED` (documenté par ff-5mp-api-ts, non observé).
    EnPause,
    /// `BUSY` (documenté par ff-5mp-api-ts, non observé).
    Occupee,
    /// Libellé non reconnu, conservé tel quel.
    Autre(String),
}

impl EtatMachine {
    fn depuis(texte: &str) -> Self {
        match texte {
            "READY" => Self::Prete,
            "BUILDING_FROM_SD" => Self::ImpressionEnCours,
            "BUILDING_COMPLETED" => Self::ImpressionTerminee,
            "PAUSED" => Self::EnPause,
            "BUSY" => Self::Occupee,
            autre => Self::Autre(autre.to_string()),
        }
    }

    pub fn libelle(&self) -> &str {
        match self {
            Self::Prete => "prête",
            Self::ImpressionEnCours => "impression en cours",
            Self::ImpressionTerminee => "impression terminée",
            Self::EnPause => "en pause",
            Self::Occupee => "occupée",
            Self::Autre(t) => t,
        }
    }
}

/// Réponse à `~M119`.
#[derive(Debug, Clone, PartialEq)]
pub struct Etat {
    pub etat_machine: Option<EtatMachine>,
    /// Valeur brute de `MoveMode` (seul `READY` a été observé).
    pub mode_deplacement: Option<String>,
    /// Valeurs brutes de la ligne `Endstop:` (signification non documentée).
    pub butees: Vec<(String, String)>,
    /// Indicateurs bruts de la ligne `Status:` (`S`, `L`, `J`, `F` : signification non documentée).
    pub indicateurs: Vec<(String, String)>,
    /// `LED: 1` / `LED: 0`.
    pub eclairage: Option<bool>,
    /// Fichier en cours, absent si la ligne `CurrentFile:` est vide.
    pub fichier_courant: Option<String>,
}

pub fn etat(reponse: &str) -> Resultat<Etat> {
    let lignes = corps("M119", reponse)?;
    let eclairage = match valeur(&lignes, "LED:") {
        Some("1") => Some(true),
        Some("0") => Some(false),
        Some(v) => {
            return Err(Erreur::Analyse {
                champ: "éclairage",
                ligne: v.to_string(),
            });
        }
        None => None,
    };
    Ok(Etat {
        etat_machine: valeur(&lignes, "MachineStatus:").map(EtatMachine::depuis),
        mode_deplacement: valeur(&lignes, "MoveMode:").map(String::from),
        butees: valeur(&lignes, "Endstop:").map(paires).unwrap_or_default(),
        indicateurs: valeur(&lignes, "Status:").map(paires).unwrap_or_default(),
        eclairage,
        fichier_courant: valeur(&lignes, "CurrentFile:")
            .filter(|v| !v.is_empty())
            .map(String::from),
    })
}

/// Réponse à `~M114` : positions brutes, dans l'ordre annoncé (`X`, `Y`, `Z`, `A`, `B`).
#[derive(Debug, Clone, PartialEq)]
pub struct Position {
    pub axes: Vec<(String, f64)>,
}

impl Position {
    pub fn axe(&self, nom: &str) -> Option<f64> {
        self.axes.iter().find(|(k, _)| k == nom).map(|(_, v)| *v)
    }
}

pub fn position(reponse: &str) -> Resultat<Position> {
    let lignes = corps("M114", reponse)?;
    let mut axes = Vec::new();
    for ligne in &lignes {
        for (k, v) in paires(ligne) {
            axes.push((k, nombre(&v, "position", ligne)?));
        }
    }
    Ok(Position { axes })
}

/// Réponse à `~M27`. Valeurs brutes : relevées au repos uniquement (`0/100`, `0/0`).
/// Leur sens pendant une impression (octets ou pourcentage) reste à vérifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progression {
    /// Ligne `SD printing byte a/b`.
    pub sd: Option<(u64, u64)>,
    /// Ligne `Layer: a/b`.
    pub couche: Option<(u64, u64)>,
}

fn fraction(texte: &str, champ: &'static str) -> Resultat<(u64, u64)> {
    let (a, b) = texte.split_once('/').ok_or(Erreur::Analyse {
        champ,
        ligne: texte.to_string(),
    })?;
    Ok((nombre(a, champ, texte)?, nombre(b, champ, texte)?))
}

pub fn progression(reponse: &str) -> Resultat<Progression> {
    let lignes = corps("M27", reponse)?;
    Ok(Progression {
        sd: valeur(&lignes, "SD printing byte")
            .map(|v| fraction(v, "progression SD"))
            .transpose()?,
        couche: valeur(&lignes, "Layer:")
            .map(|v| fraction(v, "couche"))
            .transpose()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Réponses réelles de l'Adventurer 5M (firmware v5.2.1), imprimante au repos.
    const M115: &str = "CMD M115 Received.\r\nMachine Type: Flashforge Adventurer 5M\r\nMachine Name: SNADV50000001\r\nFirmware: v5.2.1\r\nSN: SNADV50000001\r\nX: 220 Y: 220 Z: 220\r\nTool Count: 1\r\nMac Address:02:00:00:00:5A:01 \r\nok\r\n";
    const M105: &str = "CMD M105 Received.\r\nT0:22.5/0.0 T1:0.0/0.0 B:21.4/0.0\r\nok\r\n";
    const M119: &str = "CMD M119 Received.\r\nEndstop: X-max: 110 Y-max: 110 Z-min: 0\r\nMachineStatus: READY\r\nMoveMode: READY\r\nStatus: S:1 L:0 J:0 F:0\r\nLED: 1\r\nCurrentFile:\r\nok\r\n";
    const M114: &str = "CMD M114 Received.\r\nX:0.000 Y:0.000 Z:0.000 A:0.000 B:0\r\nok\r\n";
    const M27: &str = "CMD M27 Received.\r\nSD printing byte 0/100\r\nLayer: 0/0\r\nok\r\n";

    #[test]
    fn analyse_m115() {
        let i = identification(M115).unwrap();
        assert_eq!(i.type_machine.as_deref(), Some("Flashforge Adventurer 5M"));
        assert_eq!(i.firmware.as_deref(), Some("v5.2.1"));
        assert_eq!(i.numero_serie.as_deref(), Some("SNADV50000001"));
        assert_eq!(i.volume_mm, Some((220.0, 220.0, 220.0)));
        assert_eq!(i.nombre_outils, Some(1));
        assert_eq!(i.adresse_mac.as_deref(), Some("02:00:00:00:5A:01"));
    }

    #[test]
    fn analyse_m105() {
        let t = temperatures(M105).unwrap();
        assert_eq!(t.extrudeuses.len(), 2);
        assert_eq!(t.extrudeuses[0], (0, Temperature { actuelle: 22.5, consigne: 0.0 }));
        assert_eq!(t.plateau, Some(Temperature { actuelle: 21.4, consigne: 0.0 }));
    }

    #[test]
    fn analyse_m119() {
        let e = etat(M119).unwrap();
        assert_eq!(e.etat_machine, Some(EtatMachine::Prete));
        assert_eq!(e.mode_deplacement.as_deref(), Some("READY"));
        assert_eq!(e.eclairage, Some(true));
        assert_eq!(e.fichier_courant, None);
        assert_eq!(e.butees[0], ("X-max".to_string(), "110".to_string()));
        assert_eq!(e.butees[2], ("Z-min".to_string(), "0".to_string()));
        assert_eq!(e.indicateurs.len(), 4);
        assert_eq!(e.indicateurs[0], ("S".to_string(), "1".to_string()));
    }

    #[test]
    fn etat_inconnu_conserve() {
        let r = M119.replace("MachineStatus: READY", "MachineStatus: NOUVEAU_LIBELLE");
        assert_eq!(
            etat(&r).unwrap().etat_machine,
            Some(EtatMachine::Autre("NOUVEAU_LIBELLE".into()))
        );
    }

    #[test]
    fn analyse_m114() {
        let p = position(M114).unwrap();
        assert_eq!(p.axes.len(), 5);
        assert_eq!(p.axe("Z"), Some(0.0));
        assert_eq!(p.axe("B"), Some(0.0));
    }

    #[test]
    fn analyse_m27() {
        let p = progression(M27).unwrap();
        assert_eq!(p.sd, Some((0, 100)));
        assert_eq!(p.couche, Some((0, 0)));
    }

    #[test]
    fn rejette_mauvaise_commande_et_reponse_incomplete() {
        assert!(matches!(temperatures(M115), Err(Erreur::ReponseInattendue { .. })));
        assert!(identification("CMD M115 Received.\r\nFirmware: v5.2.1\r\n").is_err());
        assert!(temperatures("CMD M105 Received.\r\nT0:abc/0.0\r\nok\r\n").is_err());
    }
}
