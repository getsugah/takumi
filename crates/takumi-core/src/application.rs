//! Service applicatif : ce que l'interface (et plus tard l'API locale) peut demander au cœur.
//!
//! Phase 1 : une seule imprimante surveillée (la première enregistrée). Lecture seule.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use takumi_printer::modele::Statut;
use takumi_printer::flashforge::{ClientHttp, ClientTcp, Connexion, Identifiants, PORT_HTTP, PORT_TCP, decouvrir};
use tokio::sync::watch;

use crate::config::{Configuration, Emplacements, ImprimanteEnregistree, Secrets, Surveillance, Theme};
use crate::erreur::Resultat;
use crate::historique::{Historique, ResultatDeclare};
use crate::jumeau::{self, JumeauUi, ModeleJumeau, Source};
use crate::pilotage::Pilote;
use crate::presentation::{self, LigneHistorique, TableauDeBord};
use crate::surveillance::{Moniteur, Vue};

/// Ports standard (TCP, HTTP) de la série Adventurer 5M.
pub const PORTS_STANDARD: (u16, u16) = (PORT_TCP, PORT_HTTP);

/// Imprimante trouvée sur le réseau (pour l'assistant d'ajout).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImprimanteTrouvee {
    pub adresse: String,
    pub nom: String,
    pub numero_serie: String,
    pub firmware: Option<String>,
    pub deja_enregistree: bool,
}

pub struct Application {
    emplacements: Emplacements,
    config: Configuration,
    secrets: Secrets,
    historique: Arc<Mutex<Historique>>,
    moniteur: Option<Moniteur>,
    pilote: Option<Pilote>,
    jumeau: Option<Arc<ModeleJumeau>>,
    jumeau_couche: Option<usize>,
    /// Copie locale dont le chargement automatique a échoué (pas de nouvel essai en boucle).
    jumeau_refus: Option<String>,
    filaments: crate::filaments::Inventaire,
}

impl Application {
    pub fn ouvrir(emplacements: Emplacements) -> Resultat<Self> {
        let config = Configuration::charger(&emplacements)?;
        let secrets = Secrets::charger(&emplacements)?;
        let historique = Arc::new(Mutex::new(Historique::ouvrir(&emplacements.base_historique())?));
        let filaments = crate::filaments::Inventaire::charger(&emplacements.donnees);
        Ok(Self { emplacements, config, secrets, historique, moniteur: None, pilote: None, jumeau: None, jumeau_couche: None, jumeau_refus: None, filaments })
    }

    pub fn configuration(&self) -> &Configuration {
        &self.config
    }

    pub fn imprimante(&self) -> Option<&ImprimanteEnregistree> {
        self.config.imprimantes.first()
    }

    /// (Re)démarre la surveillance de l'imprimante enregistrée. À appeler dans un contexte Tokio.
    /// Renvoie le canal de l'état surveillé.
    pub fn demarrer_surveillance(&mut self) -> Option<watch::Receiver<Vue>> {
        self.moniteur = None;
        self.pilote = None;
        let imp = self.imprimante()?.clone();
        let code = self.secrets.code_acces(&imp.numero_serie)?.to_string();
        let mut c = Connexion::nouvelle(&imp.hote, Identifiants { numero_serie: imp.numero_serie.clone(), code_acces: code });
        c.port_http = imp.port_http;
        c.port_tcp = imp.port_tcp;
        c.delai = Duration::from_secs_f64(self.config.surveillance.delai_reponse_s);
        let client = ClientHttp::nouveau(&c.hote, c.port_http, c.identifiants.clone(), c.delai);
        let m = Moniteur::demarrer(c, self.config.surveillance.clone());
        let rx = m.vue.clone();
        match client {
            Ok(client) => self.pilote = Some(Pilote::nouveau(client, rx.clone(), m.reveil())),
            Err(e) => tracing::warn!("pilotage indisponible : {e}"),
        }
        self.moniteur = Some(m);
        Some(rx)
    }

    /// Événements de la surveillance en cours (pour les notifications).
    pub fn evenements(&self) -> Option<tokio::sync::broadcast::Receiver<crate::surveillance::Evenement>> {
        self.moniteur.as_ref().map(Moniteur::evenements)
    }

    pub fn definir_notifications(&mut self, actives: bool) -> Resultat<()> {
        self.config.interface.notifications = actives;
        self.config.enregistrer(&self.emplacements)
    }

    /// Accès au pilotage de l'imprimante surveillée (actions confirmées et vérifiées).
    pub fn pilote(&self) -> Option<Pilote> {
        self.pilote.clone()
    }

    pub fn tableau_de_bord(&self, maintenant: SystemTime) -> TableauDeBord {
        match (self.imprimante(), &self.moniteur) {
            (Some(imp), Some(m)) => {
                let seuil = 3.0 * self.config.surveillance.intervalle_repos_s.max(self.config.surveillance.intervalle_impression_s);
                presentation::tableau_de_bord(imp, &m.vue.borrow(), maintenant, seuil.max(30.0))
            }
            (Some(imp), None) => {
                let mut t = presentation::sans_imprimante();
                t.imprimante.configuree = true;
                t.imprimante.nom = Some(imp.nom.clone());
                t.imprimante.adresse = Some(imp.hote.clone());
                t.imprimante.numero_serie = Some(imp.numero_serie.clone());
                t.connexion.libelle = "Code d'accès manquant".into();
                t.connexion.code = "code_refuse";
                t
            }
            _ => presentation::sans_imprimante(),
        }
    }

    /// Affichage du jumeau 3D d'après le dernier état observé.
    pub fn jumeau_ui(&mut self) -> JumeauUi {
        let vue = self.moniteur.as_ref().map(|m| m.vue.borrow().clone()).unwrap_or_else(Vue::initiale);
        jumeau::affichage(self.jumeau.as_ref(), &vue, &mut self.jumeau_couche)
    }

    pub fn jumeau(&self) -> Option<Arc<ModeleJumeau>> {
        self.jumeau.clone()
    }

    /// Copie locale à charger automatiquement pour le travail en cours, s'il y a lieu (un fichier
    /// ouvert à la main par l'utilisateur n'est jamais remplacé).
    pub fn jumeau_a_charger(&self) -> Option<PathBuf> {
        let m = self.moniteur.as_ref()?;
        let nom = {
            let v = m.vue.borrow();
            let e = v.etat.as_ref()?;
            if !e.statut.as_ref().is_some_and(|s| s.travail_en_cours() || *s == Statut::Terminee) {
                return None;
            }
            e.travail.fichier.clone().filter(|f| !f.is_empty())?
        };
        match &self.jumeau {
            Some(j) if j.source == Source::Ouvert || j.nom.eq_ignore_ascii_case(&nom) => return None,
            _ => {}
        }
        if self.jumeau_refus.as_deref() == Some(nom.as_str()) {
            return None;
        }
        jumeau::copie_pour(&self.emplacements.donnees, &nom)
    }

    /// Installe (ou retire) le modèle du jumeau.
    pub fn installer_jumeau(&mut self, modele: Option<Arc<ModeleJumeau>>) {
        self.jumeau = modele;
        self.jumeau_couche = None;
    }

    pub fn noter_refus_jumeau(&mut self, nom: String) {
        self.jumeau_refus = Some(nom);
    }

    /// Bobines de filament.
    pub fn filaments(&self) -> &crate::filaments::Inventaire {
        &self.filaments
    }

    pub fn filaments_mut(&mut self) -> &mut crate::filaments::Inventaire {
        &mut self.filaments
    }

    /// Dossier des données de Takumi.
    pub fn donnees(&self) -> &Path {
        &self.emplacements.donnees
    }

    /// Conserve une copie locale d'un fichier envoyé à l'imprimante (pour le jumeau 3D).
    pub fn conserver_copie(&self, chemin: &Path) -> std::io::Result<PathBuf> {
        jumeau::conserver_copie(&self.emplacements.donnees, chemin)
    }

    /// Met à jour l'historique avec le dernier état. Vrai si l'historique a changé.
    pub fn observer_historique(&self) -> bool {
        let (Some(imp), Some(m)) = (self.imprimante(), &self.moniteur) else { return false };
        let Some(etat) = m.vue.borrow().etat.clone() else { return false };
        match self.historique.lock().expect("historique").observer(&imp.numero_serie, &etat) {
            Ok(changement) => changement.is_some(),
            Err(e) => {
                tracing::warn!("historique : {e}");
                false
            }
        }
    }

    pub fn historique(&self, limite: usize) -> Vec<LigneHistorique> {
        match self.historique.lock().expect("historique").liste(limite) {
            Ok(l) => presentation::historique(&l),
            Err(e) => {
                tracing::warn!("historique : {e}");
                Vec::new()
            }
        }
    }

    pub fn declarer_resultat(&self, id: i64, resultat: Option<ResultatDeclare>) -> Resultat<()> {
        self.historique.lock().expect("historique").declarer_resultat(id, resultat, None)
    }

    pub fn numeros_connus(&self) -> Vec<String> {
        self.config.imprimantes.iter().map(|i| i.numero_serie.clone()).collect()
    }

    /// Cherche les imprimantes du réseau local (sans verrou sur l'application).
    pub async fn decouvrir(connues: Vec<String>, duree: Duration) -> Resultat<Vec<ImprimanteTrouvee>> {
        let diffusions: Vec<Ipv4Addr> = Vec::new();
        Ok(decouvrir(duree, &diffusions)
            .await?
            .into_iter()
            .map(|i| ImprimanteTrouvee {
                adresse: i.adresse.to_string(),
                deja_enregistree: connues.contains(&i.numero_serie),
                nom: i.nom,
                numero_serie: i.numero_serie,
                firmware: i.firmware,
            })
            .collect())
    }

    /// Vérifie qu'une imprimante répond et que le code d'accès est accepté, sans rien enregistrer.
    /// Seules des lectures sont effectuées (`M115`, `/checkCode`). `ports` : (TCP, HTTP),
    /// normalement [`PORTS_STANDARD`].
    pub async fn verifier_imprimante(
        hote: &str,
        ports: (u16, u16),
        code: &str,
        delai: Duration,
    ) -> Resultat<ImprimanteEnregistree> {
        let (port_tcp, port_http) = ports;
        let tcp = ClientTcp::connecter(hote, port_tcp, delai).await?;
        let id = tcp.identification().await?;
        drop(tcp);
        let numero_serie = id.numero_serie.clone().ok_or(takumi_printer::Erreur::Analyse {
            champ: "numéro de série",
            ligne: "réponse M115".into(),
        })?;
        let http = ClientHttp::nouveau(
            hote,
            port_http,
            Identifiants { numero_serie: numero_serie.clone(), code_acces: code.trim().to_string() },
            delai,
        )?;
        http.verifier_code().await?;
        Ok(ImprimanteEnregistree {
            nom: id.type_machine.clone().unwrap_or_else(|| "Imprimante".into()),
            modele: id.type_machine.unwrap_or_else(|| "Flashforge".into()),
            numero_serie,
            hote: hote.to_string(),
            port_http,
            port_tcp,
        })
    }

    /// Enregistre l'imprimante vérifiée et son code d'accès (phase 1 : remplace la précédente).
    pub fn enregistrer_imprimante(&mut self, imp: ImprimanteEnregistree, code: &str) -> Resultat<()> {
        for ancienne in self.config.imprimantes.clone() {
            if ancienne.numero_serie != imp.numero_serie {
                self.secrets.retirer(&ancienne.numero_serie)?;
                self.config.retirer_imprimante(&ancienne.numero_serie);
            }
        }
        self.secrets.definir_code_acces(&imp.numero_serie, code)?;
        self.config.ajouter_imprimante(imp);
        self.config.enregistrer(&self.emplacements)
    }

    pub fn retirer_imprimante(&mut self) -> Resultat<()> {
        self.moniteur = None;
        self.pilote = None;
        for i in self.config.imprimantes.clone() {
            self.secrets.retirer(&i.numero_serie)?;
        }
        self.config.imprimantes.clear();
        self.config.enregistrer(&self.emplacements)
    }

    pub fn definir_theme(&mut self, theme: Theme) -> Resultat<()> {
        self.config.interface.theme = theme;
        self.config.enregistrer(&self.emplacements)
    }

    /// Modifie les fréquences d'interrogation (bornées) ; la surveillance doit être redémarrée.
    pub fn definir_surveillance(&mut self, s: Surveillance) -> Resultat<()> {
        self.config.surveillance = s.bornee();
        self.config.enregistrer(&self.emplacements)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sans_imprimante_puis_enregistrement() {
        let d = std::env::temp_dir().join(format!("takumi-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut app = Application::ouvrir(Emplacements::sous(&d)).unwrap();
        assert!(!app.tableau_de_bord(SystemTime::now()).imprimante.configuree);
        let imp = ImprimanteEnregistree {
            numero_serie: "SN".into(),
            nom: "Atelier".into(),
            modele: "Flashforge Adventurer 5M".into(),
            hote: "127.0.0.1".into(),
            port_http: 1,
            port_tcp: 2,
        };
        app.enregistrer_imprimante(imp, "abcd1234").unwrap();
        let app = Application::ouvrir(Emplacements::sous(&d)).unwrap();
        assert_eq!(app.imprimante().unwrap().nom, "Atelier");
        assert_eq!(app.secrets.code_acces("SN"), Some("abcd1234"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
