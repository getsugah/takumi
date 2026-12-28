//! Configuration et secrets (codes d'accès), stockés dans `$XDG_CONFIG_HOME/takumi/`.
//!
//! - `takumi.toml` : préférences et imprimantes ;
//! - `secrets.toml` : codes d'accès, droits 0600, jamais journalisés.
//!
//! Écritures atomiques (fichier temporaire puis renommage).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::erreur::{Erreur, Resultat};

/// Version du format de `takumi.toml` (pour les migrations futures).
pub const VERSION_FORMAT: u32 = 1;

/// Emplacements des fichiers de Takumi.
#[derive(Debug, Clone)]
pub struct Emplacements {
    pub configuration: PathBuf,
    pub donnees: PathBuf,
    pub etat: PathBuf,
}

fn xdg(var: &str, defaut: &str) -> Resultat<PathBuf> {
    match std::env::var_os(var).filter(|v| !v.is_empty()) {
        Some(v) => Ok(PathBuf::from(v)),
        None => {
            let home = std::env::var_os("HOME").filter(|v| !v.is_empty()).ok_or(Erreur::DossierPersonnel)?;
            Ok(PathBuf::from(home).join(defaut))
        }
    }
}

impl Emplacements {
    /// Emplacements XDG standard. `TAKUMI_RACINE` regroupe tout sous un même dossier (tests,
    /// essais) sans toucher à la configuration réelle.
    pub fn standard() -> Resultat<Self> {
        if let Some(racine) = std::env::var_os("TAKUMI_RACINE").filter(|v| !v.is_empty()) {
            return Ok(Self::sous(Path::new(&racine)));
        }
        Ok(Self {
            configuration: xdg("XDG_CONFIG_HOME", ".config")?.join("takumi"),
            donnees: xdg("XDG_DATA_HOME", ".local/share")?.join("takumi"),
            etat: xdg("XDG_STATE_HOME", ".local/state")?.join("takumi"),
        })
    }

    pub fn sous(racine: &Path) -> Self {
        Self {
            configuration: racine.join("config"),
            donnees: racine.join("donnees"),
            etat: racine.join("etat"),
        }
    }

    pub fn fichier_configuration(&self) -> PathBuf {
        self.configuration.join("takumi.toml")
    }

    pub fn fichier_secrets(&self) -> PathBuf {
        self.configuration.join("secrets.toml")
    }

    pub fn base_historique(&self) -> PathBuf {
        self.donnees.join("takumi.sqlite")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Systeme,
    Clair,
    Sombre,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Interface {
    pub theme: Theme,
    /// Conseils proposés automatiquement (les info-bulles restent toujours disponibles).
    pub conseils_automatiques: bool,
    /// Notifications de bureau (fin, pause, erreur, connexion perdue pendant une impression).
    pub notifications: bool,
}

impl Default for Interface {
    fn default() -> Self {
        Self { theme: Theme::Systeme, conseils_automatiques: true, notifications: true }
    }
}

/// Fréquences d'interrogation (secondes), bornées pour ne pas saturer l'imprimante.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Surveillance {
    pub intervalle_impression_s: f64,
    pub intervalle_repos_s: f64,
    pub delai_reponse_s: f64,
}

impl Default for Surveillance {
    fn default() -> Self {
        Self { intervalle_impression_s: 2.0, intervalle_repos_s: 10.0, delai_reponse_s: 5.0 }
    }
}

impl Surveillance {
    pub const INTERVALLE_MIN_S: f64 = 1.0;
    pub const INTERVALLE_MAX_S: f64 = 300.0;

    /// Ramène les valeurs dans des bornes sûres.
    pub fn bornee(&self) -> Self {
        let b = |v: f64, d: f64| if v.is_finite() { v.clamp(Self::INTERVALLE_MIN_S, Self::INTERVALLE_MAX_S) } else { d };
        Self {
            intervalle_impression_s: b(self.intervalle_impression_s, 2.0),
            intervalle_repos_s: b(self.intervalle_repos_s, 10.0),
            delai_reponse_s: if self.delai_reponse_s.is_finite() { self.delai_reponse_s.clamp(1.0, 30.0) } else { 5.0 },
        }
    }
}

/// Imprimante enregistrée. Le numéro de série est l'identifiant stable (l'IP peut changer).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImprimanteEnregistree {
    pub numero_serie: String,
    pub nom: String,
    pub modele: String,
    pub hote: String,
    #[serde(default = "port_http")]
    pub port_http: u16,
    #[serde(default = "port_tcp")]
    pub port_tcp: u16,
}

fn port_http() -> u16 {
    takumi_printer::flashforge::PORT_HTTP
}

fn port_tcp() -> u16 {
    takumi_printer::flashforge::PORT_TCP
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Configuration {
    pub version: u32,
    pub interface: Interface,
    pub surveillance: Surveillance,
    pub imprimantes: Vec<ImprimanteEnregistree>,
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            version: VERSION_FORMAT,
            interface: Interface::default(),
            surveillance: Surveillance::default(),
            imprimantes: Vec::new(),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct FichierSecrets {
    #[serde(default)]
    codes_acces: BTreeMap<String, String>,
}

fn ecrire_atomique(chemin: &Path, contenu: &str, mode: u32) -> Resultat<()> {
    let err = |source| Erreur::Fichier { chemin: chemin.display().to_string(), source };
    let dossier = chemin.parent().expect("chemin de fichier");
    fs::create_dir_all(dossier).map_err(err)?;
    let tmp = chemin.with_extension("tmp");
    {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(mode)
            .open(&tmp)
            .map_err(err)?;
        f.set_permissions(fs::Permissions::from_mode(mode)).map_err(err)?;
        f.write_all(contenu.as_bytes()).map_err(err)?;
        f.sync_all().map_err(err)?;
    }
    fs::rename(&tmp, chemin).map_err(err)
}

fn lire_toml<T: for<'de> Deserialize<'de> + Default>(chemin: &Path) -> Resultat<T> {
    match fs::read_to_string(chemin) {
        Ok(texte) => toml::from_str(&texte).map_err(|e| Erreur::Configuration {
            chemin: chemin.display().to_string(),
            message: e.to_string(),
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(source) => Err(Erreur::Fichier { chemin: chemin.display().to_string(), source }),
    }
}

impl Configuration {
    pub fn charger(e: &Emplacements) -> Resultat<Self> {
        let mut c: Configuration = lire_toml(&e.fichier_configuration())?;
        c.surveillance = c.surveillance.bornee();
        Ok(c)
    }

    pub fn enregistrer(&self, e: &Emplacements) -> Resultat<()> {
        let texte = toml::to_string_pretty(self).map_err(|err| Erreur::Configuration {
            chemin: e.fichier_configuration().display().to_string(),
            message: err.to_string(),
        })?;
        ecrire_atomique(&e.fichier_configuration(), &texte, 0o644)
    }

    /// Ajoute l'imprimante ou met à jour celle qui a le même numéro de série.
    pub fn ajouter_imprimante(&mut self, imp: ImprimanteEnregistree) {
        match self.imprimantes.iter_mut().find(|i| i.numero_serie == imp.numero_serie) {
            Some(existante) => *existante = imp,
            None => self.imprimantes.push(imp),
        }
    }

    pub fn retirer_imprimante(&mut self, numero_serie: &str) {
        self.imprimantes.retain(|i| i.numero_serie != numero_serie);
    }
}

/// Codes d'accès des imprimantes (fichier 0600). Les valeurs ne sont jamais journalisées.
pub struct Secrets {
    chemin: PathBuf,
    fichier: FichierSecrets,
}

impl Secrets {
    pub fn charger(e: &Emplacements) -> Resultat<Self> {
        let chemin = e.fichier_secrets();
        if let Ok(meta) = fs::metadata(&chemin)
            && meta.permissions().mode() & 0o077 != 0
        {
            tracing::warn!("droits trop larges sur {} : correction en 0600", chemin.display());
            fs::set_permissions(&chemin, fs::Permissions::from_mode(0o600))
                .map_err(|source| Erreur::Fichier { chemin: chemin.display().to_string(), source })?;
        }
        Ok(Self { fichier: lire_toml(&chemin)?, chemin })
    }

    pub fn code_acces(&self, numero_serie: &str) -> Option<&str> {
        self.fichier.codes_acces.get(numero_serie).map(String::as_str)
    }

    pub fn definir_code_acces(&mut self, numero_serie: &str, code: &str) -> Resultat<()> {
        self.fichier.codes_acces.insert(numero_serie.to_string(), code.trim().to_string());
        self.enregistrer()
    }

    pub fn retirer(&mut self, numero_serie: &str) -> Resultat<()> {
        self.fichier.codes_acces.remove(numero_serie);
        self.enregistrer()
    }

    fn enregistrer(&self) -> Resultat<()> {
        let texte = toml::to_string(&self.fichier).map_err(|e| Erreur::Configuration {
            chemin: self.chemin.display().to_string(),
            message: e.to_string(),
        })?;
        ecrire_atomique(&self.chemin, &texte, 0o600)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier_test(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("takumi-test-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn configuration_aller_retour() {
        let d = dossier_test("config");
        let e = Emplacements::sous(&d);
        assert_eq!(Configuration::charger(&e).unwrap(), Configuration::default());
        let mut c = Configuration::default();
        c.ajouter_imprimante(ImprimanteEnregistree {
            numero_serie: "SN1".into(),
            nom: "Atelier".into(),
            modele: "Flashforge Adventurer 5M".into(),
            hote: "192.168.1.79".into(),
            port_http: 8898,
            port_tcp: 8899,
        });
        c.ajouter_imprimante(ImprimanteEnregistree { hote: "192.168.1.80".into(), ..c.imprimantes[0].clone() });
        c.enregistrer(&e).unwrap();
        let relue = Configuration::charger(&e).unwrap();
        assert_eq!(relue.imprimantes.len(), 1);
        assert_eq!(relue.imprimantes[0].hote, "192.168.1.80");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn surveillance_bornee() {
        let s = Surveillance { intervalle_impression_s: 0.01, intervalle_repos_s: f64::NAN, delai_reponse_s: 999.0 }.bornee();
        assert_eq!(s.intervalle_impression_s, 1.0);
        assert_eq!(s.intervalle_repos_s, 10.0);
        assert_eq!(s.delai_reponse_s, 30.0);
    }

    #[test]
    fn secrets_en_0600() {
        let d = dossier_test("secrets");
        let e = Emplacements::sous(&d);
        let mut s = Secrets::charger(&e).unwrap();
        assert_eq!(s.code_acces("SN1"), None);
        s.definir_code_acces("SN1", " abcd1234 ").unwrap();
        let mode = fs::metadata(e.fichier_secrets()).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(Secrets::charger(&e).unwrap().code_acces("SN1"), Some("abcd1234"));
        fs::set_permissions(e.fichier_secrets(), fs::Permissions::from_mode(0o644)).unwrap();
        Secrets::charger(&e).unwrap();
        let mode = fs::metadata(e.fichier_secrets()).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn configuration_invalide_signalee() {
        let d = dossier_test("invalide");
        let e = Emplacements::sous(&d);
        fs::create_dir_all(&e.configuration).unwrap();
        fs::write(e.fichier_configuration(), "version = \"texte\"").unwrap();
        assert!(matches!(Configuration::charger(&e), Err(Erreur::Configuration { .. })));
        fs::remove_dir_all(&d).unwrap();
    }
}
