//! Contenus pédagogiques (info-bulles), stockés comme données dans `aide/<langue>.json`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const FR: &str = include_str!("../aide/fr.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntreeAide {
    pub cle: String,
    /// Libellé français.
    pub libelle: String,
    /// Terme technique standard (souvent anglais), pour apprendre le vocabulaire.
    pub terme: String,
    pub explication: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utilite: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quand_agir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risques: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valeur_reference: Option<String>,
}

#[derive(Deserialize)]
struct Fichier {
    entrees: Vec<EntreeAide>,
}

fn catalogue() -> &'static BTreeMap<String, EntreeAide> {
    static C: OnceLock<BTreeMap<String, EntreeAide>> = OnceLock::new();
    C.get_or_init(|| {
        let f: Fichier = serde_json::from_str(FR).expect("aide/fr.json valide (vérifié par les tests)");
        f.entrees.into_iter().map(|e| (e.cle.clone(), e)).collect()
    })
}

pub fn entree(cle: &str) -> Option<&'static EntreeAide> {
    catalogue().get(cle)
}

pub fn cles() -> impl Iterator<Item = &'static str> {
    catalogue().keys().map(String::as_str)
}

/// Clés utilisées par le tableau de bord (phase 1) : chacune doit avoir son aide.
pub const CLES_TABLEAU_DE_BORD: &[&str] = &[
    "temperature_buse",
    "temperature_plateau",
    "consigne",
    "couche",
    "progression",
    "temps_restant",
    "duree_ecoulee",
    "statut",
    "preparation",
    "code_erreur",
    "eclairage",
    "position",
    "anciennete",
    "buse_diametre",
    "espace_libre",
    "code_acces",
    "mode_lan",
    "adresse_ip",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fichier_valide_et_cles_uniques() {
        let f: Fichier = serde_json::from_str(FR).unwrap();
        assert_eq!(f.entrees.len(), catalogue().len(), "clé en double dans aide/fr.json");
    }

    #[test]
    fn tableau_de_bord_entierement_documente() {
        for cle in CLES_TABLEAU_DE_BORD {
            let e = entree(cle).unwrap_or_else(|| panic!("aide manquante : {cle}"));
            assert!(!e.libelle.trim().is_empty() && !e.terme.trim().is_empty(), "{cle}");
            assert!(e.explication.trim().len() > 30, "explication trop courte : {cle}");
        }
    }
}
