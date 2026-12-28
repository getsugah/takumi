//! Pont entre QML et le cœur de Takumi.
//!
//! Le pont ne contient pas de logique métier : il transmet les demandes de QML à
//! [`takumi_core::application::Application`] et publie le modèle de présentation (JSON calculé
//! et testé dans `takumi-core`). Les opérations réseau tournent sur le moteur Tokio ; les
//! résultats reviennent sur le fil Qt par `qt_thread().queue()`.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        /// Tableau de bord (JSON, voir `takumi_core::presentation::TableauDeBord`).
        #[qproperty(QString, tableau)]
        /// Historique (JSON, liste de `LigneHistorique`).
        #[qproperty(QString, historique)]
        /// Résultat de la dernière recherche d'imprimantes (JSON).
        #[qproperty(QString, decouverte)]
        #[qproperty(bool, decouverte_en_cours, cxx_name = "decouverteEnCours")]
        /// État de l'assistant d'ajout : `{"en_cours", "succes", "message"}` (JSON).
        #[qproperty(QString, assistant)]
        /// `systeme`, `clair` ou `sombre`.
        #[qproperty(QString, theme)]
        #[qproperty(bool, notifications)]
        #[qproperty(f64, intervalle_impression, cxx_name = "intervalleImpression")]
        #[qproperty(f64, intervalle_repos, cxx_name = "intervalleRepos")]
        /// Emplacement des données locales (affiché dans « À propos »).
        #[qproperty(QString, dossier_donnees, cxx_name = "dossierDonnees")]
        /// Message d'erreur bloquant au démarrage (vide si tout va bien).
        #[qproperty(QString, erreur_demarrage, cxx_name = "erreurDemarrage")]
        /// Dossier de captures pour les tests d'interface (`TAKUMI_CAPTURE`), vide sinon.
        #[qproperty(QString, capture)]
        #[qproperty(QString, version)]
        /// Fichiers de l'imprimante : `{"en_cours", "erreur", "fichiers": [{nom, miniature}]}` (JSON).
        #[qproperty(QString, fichiers)]
        /// Dernière commande : `{"en_cours", "succes", "message"}` (JSON).
        #[qproperty(QString, commande)]
        /// Jumeau 3D : affichage (JSON, voir `takumi_core::jumeau::JumeauUi`).
        #[qproperty(QString, jumeau)]
        /// Sommets du jumeau (position + normale, f32), pour `GeometrieTrajets`.
        #[qproperty(QByteArray, jumeau_donnees, cxx_name = "jumeauDonnees")]
        /// Ouverture d'un fichier pour le jumeau : `{"en_cours", "erreur"}` (JSON).
        #[qproperty(QString, jumeau_ouverture, cxx_name = "jumeauOuverture")]
        /// Page « Préparer » (JSON, voir `takumi_core::preparation::Preparation::json`).
        #[qproperty(QString, preparation)]
        /// Maillage de l'aperçu des couches du fichier découpé.
        #[qproperty(QByteArray, apercu_donnees, cxx_name = "apercuDonnees")]
        /// Onglet « Filaments » (JSON, voir `takumi_core::filaments::Inventaire::json`).
        #[qproperty(QString, filaments)]
        type Takumi = super::TakumiRust;

        #[qinvokable]
        fn demarrer(self: Pin<&mut Self>);

        /// Contenu d'aide pédagogique (JSON) pour une clé, ou `null`.
        #[qinvokable]
        fn aide(self: &Self, cle: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "lancerDecouverte"]
        fn lancer_decouverte(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "ajouterImprimante"]
        fn ajouter_imprimante(self: Pin<&mut Self>, hote: &QString, code: &QString);

        #[qinvokable]
        #[cxx_name = "retirerImprimante"]
        fn retirer_imprimante(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "declarerResultat"]
        fn declarer_resultat(self: Pin<&mut Self>, id: i64, resultat: &QString);

        #[qinvokable]
        #[cxx_name = "definirTheme"]
        fn definir_theme(self: Pin<&mut Self>, theme: &QString);

        #[qinvokable]
        #[cxx_name = "definirIntervalles"]
        fn definir_intervalles(self: Pin<&mut Self>, impression: f64, repos: f64);

        #[qinvokable]
        #[cxx_name = "reinitialiserAssistant"]
        fn reinitialiser_assistant(self: Pin<&mut Self>);

        /// Relit la liste des fichiers de l'imprimante et leurs miniatures (lecture seule).
        #[qinvokable]
        #[cxx_name = "chargerFichiers"]
        fn charger_fichiers(self: Pin<&mut Self>);

        /// Action confirmée par l'utilisateur dans une fenêtre de confirmation.
        /// `code` : eclairage_allume, eclairage_eteint, pause, reprise, annulation, imprimer.
        #[qinvokable]
        #[cxx_name = "executerConfirme"]
        fn executer_confirme(self: Pin<&mut Self>, code: &QString, fichier: &QString, nivellement: bool);

        #[qinvokable]
        #[cxx_name = "definirNotifications"]
        fn definir_notifications(self: Pin<&mut Self>, actives: bool);

        /// Affiche une notification d'essai.
        #[qinvokable]
        #[cxx_name = "testerNotification"]
        fn tester_notification(self: Pin<&mut Self>);

        /// Ouvre un G-code ou 3MF local pour la vue 3D (URL `file://`).
        #[qinvokable]
        #[cxx_name = "ouvrirJumeau"]
        fn ouvrir_jumeau(self: Pin<&mut Self>, url: &QString);

        #[qinvokable]
        #[cxx_name = "fermerJumeau"]
        fn fermer_jumeau(self: Pin<&mut Self>);

        /// Envoi confirmé d'un fichier local (URL `file://`).
        #[qinvokable]
        #[cxx_name = "envoyerConfirme"]
        fn envoyer_confirme(self: Pin<&mut Self>, url: &QString, imprimer: bool, nivellement: bool);

        /// Importe des modèles (URL `file://` séparées par des retours à la ligne).
        #[qinvokable]
        #[cxx_name = "importerModeles"]
        fn importer_modeles(self: Pin<&mut Self>, urls: &QString);

        /// Octets d'affichage du maillage d'un objet du plateau (vide si inconnu).
        #[qinvokable]
        #[cxx_name = "maillageObjet"]
        fn maillage_objet(self: &Self, id: i64) -> QByteArray;

        #[qinvokable]
        #[cxx_name = "deplacerObjet"]
        fn deplacer_objet(self: Pin<&mut Self>, id: i64, x: f64, y: f64);

        #[qinvokable]
        #[cxx_name = "tournerObjet"]
        fn tourner_objet(self: Pin<&mut Self>, id: i64, axe: &QString, degres: f64);

        #[qinvokable]
        #[cxx_name = "reinitialiserRotation"]
        fn reinitialiser_rotation(self: Pin<&mut Self>, id: i64);

        #[qinvokable]
        #[cxx_name = "echelleObjet"]
        fn echelle_objet(self: Pin<&mut Self>, id: i64, pourcentage: f64);

        #[qinvokable]
        #[cxx_name = "dupliquerObjet"]
        fn dupliquer_objet(self: Pin<&mut Self>, id: i64);

        #[qinvokable]
        #[cxx_name = "retirerObjet"]
        fn retirer_objet(self: Pin<&mut Self>, id: i64);

        #[qinvokable]
        #[cxx_name = "viderPlateau"]
        fn vider_plateau(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "disposerObjets"]
        fn disposer_objets(self: Pin<&mut Self>);

        /// Réglages du mode Simple (JSON, voir `takumi_slicer::profils::Reglages`).
        #[qinvokable]
        #[cxx_name = "definirReglages"]
        fn definir_reglages(self: Pin<&mut Self>, reglages: &QString);

        #[qinvokable]
        fn decouper(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "annulerDecoupe"]
        fn annuler_decoupe(self: Pin<&mut Self>);

        /// Ouvre un fichier déjà découpé pour l'aperçu et l'envoi (URL `file://`).
        #[qinvokable]
        #[cxx_name = "ouvrirDecoupe"]
        fn ouvrir_decoupe(self: Pin<&mut Self>, url: &QString);

        #[qinvokable]
        #[cxx_name = "fermerResultat"]
        fn fermer_resultat(self: Pin<&mut Self>);

        /// Copie le fichier découpé à l'emplacement choisi (URL `file://`).
        #[qinvokable]
        #[cxx_name = "enregistrerResultat"]
        fn enregistrer_resultat(self: Pin<&mut Self>, url: &QString);

        /// Efface le dernier échec, reconnecte l'imprimante et relit son état et ses fichiers
        /// (comme un redémarrage de Takumi, sans perdre le plateau ni le découpage).
        #[qinvokable]
        fn actualiser(self: Pin<&mut Self>);

        /// Ajoute (id 0) ou modifie une bobine (JSON, voir `takumi_core::filaments::Bobine`).
        #[qinvokable]
        #[cxx_name = "enregistrerBobine"]
        fn enregistrer_bobine(self: Pin<&mut Self>, bobine: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "retirerBobine"]
        fn retirer_bobine(self: Pin<&mut Self>, id: i64);

        #[qinvokable]
        #[cxx_name = "activerBobine"]
        fn activer_bobine(self: Pin<&mut Self>, id: i64);
    }

    impl cxx_qt::Threading for Takumi {}
}

use core::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QString};
use serde_json::json;
use takumi_core::application::{Application, PORTS_STANDARD};
use takumi_core::config::{Emplacements, Surveillance, Theme};
use takumi_core::historique::ResultatDeclare;
use takumi_core::jumeau::{ModeleJumeau, Source};
use takumi_core::notifications::{Notification, Notifieur, Urgence};
use takumi_core::pilotage::{Confirmation, ErreurPilotage, Issue};
use takumi_core::preparation::{Apercu, Preparation};
use takumi_core::takumi_printer::modele::{Action, OptionsEnvoi};
use tokio::runtime::Runtime;
use tokio::task::JoinHandle;

fn moteur() -> &'static Runtime {
    static R: OnceLock<Runtime> = OnceLock::new();
    R.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("takumi-reseau")
            .enable_all()
            .build()
            .expect("moteur Tokio")
    })
}

pub struct TakumiRust {
    tableau: QString,
    historique: QString,
    decouverte: QString,
    decouverte_en_cours: bool,
    assistant: QString,
    theme: QString,
    notifications: bool,
    intervalle_impression: f64,
    intervalle_repos: f64,
    dossier_donnees: QString,
    erreur_demarrage: QString,
    capture: QString,
    version: QString,
    fichiers: QString,
    commande: QString,
    jumeau: QString,
    jumeau_donnees: QByteArray,
    jumeau_ouverture: QString,
    preparation: QString,
    apercu_donnees: QByteArray,
    filaments: QString,
    prep: Option<Preparation>,
    app: Option<Arc<Mutex<Application>>>,
    veille: Option<JoinHandle<()>>,
}

impl Default for TakumiRust {
    fn default() -> Self {
        let tableau = serde_json::to_string(&takumi_core::presentation::sans_imprimante()).unwrap_or_default();
        Self {
            tableau: QString::from(&tableau),
            historique: QString::from("[]"),
            decouverte: QString::from("[]"),
            decouverte_en_cours: false,
            assistant: QString::from(r#"{"en_cours":false,"succes":false,"message":""}"#),
            theme: QString::from("systeme"),
            notifications: true,
            intervalle_impression: 2.0,
            intervalle_repos: 10.0,
            dossier_donnees: QString::default(),
            erreur_demarrage: QString::default(),
            capture: QString::from(&std::env::var("TAKUMI_CAPTURE").unwrap_or_default()),
            version: QString::from(env!("CARGO_PKG_VERSION")),
            fichiers: QString::from(r#"{"en_cours":false,"erreur":null,"fichiers":[]}"#),
            commande: QString::from(r#"{"en_cours":false,"succes":false,"message":""}"#),
            jumeau: QString::from(r#"{"phase":"aucun","message":""}"#),
            jumeau_donnees: QByteArray::default(),
            jumeau_ouverture: QString::from(r#"{"en_cours":false,"erreur":null}"#),
            preparation: QString::from("{}"),
            filaments: QString::from(r#"{"bobines":[],"active":null,"journal":[]}"#),
            apercu_donnees: QByteArray::default(),
            prep: None,
            app: None,
            veille: None,
        }
    }
}

impl Drop for TakumiRust {
    fn drop(&mut self) {
        if let Some(v) = self.veille.take() {
            v.abort();
        }
    }
}

fn theme_texte(t: Theme) -> &'static str {
    match t {
        Theme::Systeme => "systeme",
        Theme::Clair => "clair",
        Theme::Sombre => "sombre",
    }
}

/// Ports utilisés pour vérifier une imprimante : standard, ou imposés pour les essais avec le
/// simulateur (`TAKUMI_PORT_TCP`, `TAKUMI_PORT_HTTP`).
fn ports() -> (u16, u16) {
    let lire = |v: &str, d: u16| std::env::var(v).ok().and_then(|p| p.parse().ok()).unwrap_or(d);
    (lire("TAKUMI_PORT_TCP", PORTS_STANDARD.0), lire("TAKUMI_PORT_HTTP", PORTS_STANDARD.1))
}

/// Affiche une notification par le service du bureau (D-Bus) ; un échec est seulement journalisé.
fn afficher_notification(n: &Notification) {
    let urgence = match n.urgence {
        Urgence::Basse => notify_rust::Urgency::Low,
        Urgence::Normale => notify_rust::Urgency::Normal,
        Urgence::Critique => notify_rust::Urgency::Critical,
    };
    let resultat = notify_rust::Notification::new()
        .appname("Takumi")
        .summary(&n.titre)
        .body(&n.texte)
        .icon("printer")
        .hint(notify_rust::Hint::DesktopEntry("takumi".into()))
        .urgency(urgence)
        .show();
    if let Err(e) = resultat {
        tracing::warn!("notification « {} » non affichée : {e}", n.cle);
    }
}

fn commande_json(en_cours: bool, succes: bool, message: &str) -> QString {
    QString::from(&json!({"en_cours": en_cours, "succes": succes, "message": message}).to_string())
}

fn action_depuis(code: &str, fichier: String, nivellement: bool) -> Option<Action> {
    Some(match code {
        "eclairage_allume" => Action::Eclairage(true),
        "eclairage_eteint" => Action::Eclairage(false),
        "pause" => Action::Pause,
        "reprise" => Action::Reprise,
        "annulation" => Action::Annulation,
        "valider_fin" => Action::ValiderFin,
        "imprimer" if !fichier.is_empty() => Action::Imprimer { fichier, nivellement },
        _ => return None,
    })
}

fn message_issue(libelle: &str, r: &Result<Issue, ErreurPilotage>) -> (bool, String) {
    match r {
        Ok(Issue::Confirmee) => (true, format!("{libelle} : fait.")),
        Ok(Issue::NonObservee) => (
            false,
            format!("{libelle} : commande acceptée, mais l'effet n'a pas encore été observé. Vérifiez l'écran de l'imprimante."),
        ),
        Err(e) => (false, format!("{libelle} : impossible — {e}.")),
    }
}

fn assistant_json(en_cours: bool, succes: bool, message: &str) -> QString {
    QString::from(&json!({"en_cours": en_cours, "succes": succes, "message": message}).to_string())
}

impl qobject::Takumi {
    fn demarrer(mut self: Pin<&mut Self>) {
        if self.app.is_some() {
            return;
        }
        let ouverture = Emplacements::standard().and_then(|e| {
            let dossier = e.donnees.display().to_string();
            Application::ouvrir(e).map(|a| (a, dossier))
        });
        let (app, dossier) = match ouverture {
            Ok(v) => v,
            Err(e) => {
                tracing::error!("démarrage impossible : {e}");
                self.as_mut().set_erreur_demarrage(QString::from(&format!("Takumi ne peut pas ouvrir ses données : {e}")));
                return;
            }
        };
        let c = app.configuration();
        self.as_mut().set_theme(QString::from(theme_texte(c.interface.theme)));
        self.as_mut().set_notifications(c.interface.notifications);
        self.as_mut().set_intervalle_impression(c.surveillance.intervalle_impression_s);
        self.as_mut().set_intervalle_repos(c.surveillance.intervalle_repos_s);
        self.as_mut().set_dossier_donnees(QString::from(&dossier));
        let historique = serde_json::to_string(&app.historique(200)).unwrap_or_else(|_| "[]".into());
        self.as_mut().set_historique(QString::from(&historique));
        self.as_mut().rust_mut().prep = Some(Preparation::nouvelle(app.donnees()));
        self.as_mut().rust_mut().app = Some(Arc::new(Mutex::new(app)));
        self.as_mut().publier_filaments();
        // Essais d'interface (mode capture) : modèles chargés d'office, découpés sur demande.
        if !self.capture.is_empty()
            && let Ok(modeles) = std::env::var("TAKUMI_ESSAI_MODELES")
        {
            let decouper = std::env::var_os("TAKUMI_ESSAI_DECOUPER").is_some();
            self.as_mut().importer_puis(modeles.split(':').map(String::from).collect(), decouper);
        }
        self.relancer_surveillance();
    }

    /// (Re)démarre la surveillance et la tâche qui publie le tableau de bord.
    fn relancer_surveillance(mut self: Pin<&mut Self>) {
        if let Some(v) = self.as_mut().rust_mut().veille.take() {
            v.abort();
        }
        let Some(app) = self.app.clone() else { return };
        let rx = {
            let _contexte = moteur().enter();
            app.lock().expect("application").demarrer_surveillance()
        };
        let tableau = serde_json::to_string(&app.lock().expect("application").tableau_de_bord(SystemTime::now()));
        self.as_mut().set_tableau(QString::from(&tableau.unwrap_or_default()));
        let Some(mut rx) = rx else { return };
        let mut evenements = app.lock().expect("application").evenements();
        let fil = self.qt_thread();
        let veille = moteur().spawn(async move {
            let mut notifieur = Notifieur::default();
            let mut modele_affiche: Option<Arc<ModeleJumeau>> = None;
            loop {
                // Nouvel état, événement, ou au moins une fois par seconde pour l'ancienneté.
                let mut evenement = None;
                tokio::select! {
                    r = rx.changed() => if r.is_err() { break },
                    e = async {
                        match evenements.as_mut() {
                            Some(r) => r.recv().await.ok(),
                            None => std::future::pending().await,
                        }
                    } => evenement = e,
                    _ = tokio::time::sleep(Duration::from_secs(1)) => {}
                }
                // Copie locale du fichier en cours : chargée hors du verrou (analyse parfois longue).
                let a_charger = app.lock().expect("application").jumeau_a_charger();
                if let Some(chemin) = a_charger {
                    let nom = chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let r = tokio::task::spawn_blocking(move || ModeleJumeau::depuis_fichier(&chemin, Source::CopieEnvoi)).await;
                    let mut a = app.lock().expect("application");
                    match r {
                        Ok(Ok(m)) => a.installer_jumeau(Some(Arc::new(m))),
                        Ok(Err(e)) => {
                            tracing::warn!("jumeau : {e}");
                            a.noter_refus_jumeau(nom);
                        }
                        Err(e) => tracing::warn!("jumeau : {e}"),
                    }
                }
                let (tableau, historique, notifications, jumeau, modele, filaments_change) = {
                    let mut a = app.lock().expect("application");
                    // Fin d'une impression lancée par Takumi : filament débité de sa bobine.
                    let mut filaments_change = false;
                    if let Some(takumi_core::surveillance::Evenement::StatutChange { avant: Some(_), apres }) = &evenement
                        && matches!(apres, takumi_core::takumi_printer::modele::Statut::Terminee | takumi_core::takumi_printer::modele::Statut::Annulee)
                    {
                        let vue = rx.borrow().clone();
                        if let Some(e) = vue.etat.as_ref()
                            && let Some(f) = e.travail.fichier.as_deref()
                        {
                            let terminee = matches!(apres, takumi_core::takumi_printer::modele::Statut::Terminee);
                            filaments_change = a.filaments_mut().fin_impression(f, terminee, e.travail.progression).is_some();
                        }
                    }
                    let change = a.observer_historique();
                    let t = serde_json::to_string(&a.tableau_de_bord(SystemTime::now())).unwrap_or_default();
                    let h = change.then(|| serde_json::to_string(&a.historique(200)).unwrap_or_default());
                    let mut n = Vec::new();
                    if let Some(imp) = a.imprimante() {
                        let vue = rx.borrow().clone();
                        n.extend(evenement.as_ref().and_then(|e| notifieur.evenement(e, &vue, &imp.nom)));
                        n.extend(notifieur.etat(&vue, &imp.nom));
                    }
                    if !a.configuration().interface.notifications {
                        n.clear();
                    }
                    let j = serde_json::to_string(&a.jumeau_ui()).unwrap_or_default();
                    (t, h, n, j, a.jumeau(), filaments_change)
                };
                let meme = match (&modele, &modele_affiche) {
                    (Some(x), Some(y)) => Arc::ptr_eq(x, y),
                    (None, None) => true,
                    _ => false,
                };
                let donnees = (!meme).then(|| modele.as_ref().map(|m| m.maillage.octets()).unwrap_or_default());
                modele_affiche = modele;
                for n in notifications {
                    tokio::task::spawn_blocking(move || afficher_notification(&n));
                }
                let envoi = fil.queue(move |mut o| {
                    if let Some(d) = donnees {
                        o.as_mut().set_jumeau_donnees(QByteArray::from(d.as_slice()));
                    }
                    o.as_mut().set_jumeau(QString::from(&jumeau));
                    o.as_mut().set_tableau(QString::from(&tableau));
                    if let Some(h) = historique {
                        o.as_mut().set_historique(QString::from(&h));
                    }
                    if filaments_change {
                        o.as_mut().publier_filaments();
                    }
                });
                if envoi.is_err() {
                    break; // objet QML détruit
                }
            }
        });
        self.as_mut().rust_mut().veille = Some(veille);
    }

    fn aide(&self, cle: &QString) -> QString {
        let texte = takumi_core::aide::entree(&cle.to_string())
            .and_then(|e| serde_json::to_string(e).ok())
            .unwrap_or_else(|| "null".into());
        QString::from(&texte)
    }

    fn lancer_decouverte(mut self: Pin<&mut Self>) {
        let Some(app) = self.app.clone() else { return };
        if self.decouverte_en_cours {
            return;
        }
        self.as_mut().set_decouverte_en_cours(true);
        let connues = app.lock().expect("application").numeros_connus();
        let fil = self.qt_thread();
        moteur().spawn(async move {
            let texte = match Application::decouvrir(connues, Duration::from_secs(3)).await {
                Ok(liste) => json!({"imprimantes": liste, "erreur": null}).to_string(),
                Err(e) => json!({"imprimantes": [], "erreur": e.to_string()}).to_string(),
            };
            let _ = fil.queue(move |mut o| {
                o.as_mut().set_decouverte(QString::from(&texte));
                o.as_mut().set_decouverte_en_cours(false);
            });
        });
    }

    fn ajouter_imprimante(mut self: Pin<&mut Self>, hote: &QString, code: &QString) {
        let Some(app) = self.app.clone() else { return };
        let hote = hote.to_string().trim().to_string();
        let code = code.to_string().trim().to_string();
        if hote.is_empty() {
            self.as_mut().set_assistant(assistant_json(false, false, "Indiquez l'adresse IP de l'imprimante."));
            return;
        }
        if code.is_empty() {
            self.as_mut().set_assistant(assistant_json(false, false, "Indiquez le code d'accès (« Printer ID » affiché par l'imprimante)."));
            return;
        }
        self.as_mut().set_assistant(assistant_json(true, false, "Vérification de l'imprimante…"));
        let fil = self.qt_thread();
        moteur().spawn(async move {
            let verif = Application::verifier_imprimante(&hote, ports(), &code, Duration::from_secs(5)).await;
            let resultat = verif.and_then(|imp| {
                let nom = imp.nom.clone();
                app.lock().expect("application").enregistrer_imprimante(imp, &code).map(|_| nom)
            });
            let _ = fil.queue(move |mut o| match resultat {
                Ok(nom) => {
                    o.as_mut().set_assistant(assistant_json(false, true, &format!("{nom} est connectée.")));
                    o.as_mut().relancer_surveillance();
                }
                Err(e) => {
                    let message = match &e {
                        takumi_core::Erreur::Imprimante(takumi_printer_erreur) if takumi_printer_erreur.est_transitoire() => {
                            format!("Impossible de joindre l'imprimante à l'adresse {hote}. Vérifiez qu'elle est allumée et sur le même réseau. ({e})")
                        }
                        _ => e.to_string(),
                    };
                    o.as_mut().set_assistant(assistant_json(false, false, &message));
                }
            });
        });
    }

    fn reinitialiser_assistant(self: Pin<&mut Self>) {
        self.set_assistant(assistant_json(false, false, ""));
    }

    fn retirer_imprimante(mut self: Pin<&mut Self>) {
        let Some(app) = self.app.clone() else { return };
        if let Err(e) = app.lock().expect("application").retirer_imprimante() {
            tracing::warn!("retrait de l'imprimante : {e}");
        }
        self.as_mut().relancer_surveillance();
    }

    fn declarer_resultat(mut self: Pin<&mut Self>, id: i64, resultat: &QString) {
        let Some(app) = self.app.clone() else { return };
        let r = ResultatDeclare::depuis_code(&resultat.to_string());
        let a = app.lock().expect("application");
        if let Err(e) = a.declarer_resultat(id, r) {
            tracing::warn!("résultat déclaré : {e}");
        }
        let h = serde_json::to_string(&a.historique(200)).unwrap_or_default();
        drop(a);
        self.as_mut().set_historique(QString::from(&h));
    }

    fn definir_theme(mut self: Pin<&mut Self>, theme: &QString) {
        let t = match theme.to_string().as_str() {
            "clair" => Theme::Clair,
            "sombre" => Theme::Sombre,
            _ => Theme::Systeme,
        };
        if let Some(app) = self.app.clone()
            && let Err(e) = app.lock().expect("application").definir_theme(t)
        {
            tracing::warn!("thème : {e}");
        }
        self.as_mut().set_theme(QString::from(theme_texte(t)));
    }

    fn definir_intervalles(mut self: Pin<&mut Self>, impression: f64, repos: f64) {
        let Some(app) = self.app.clone() else { return };
        let s = {
            let mut a = app.lock().expect("application");
            let s = Surveillance { intervalle_impression_s: impression, intervalle_repos_s: repos, ..a.configuration().surveillance.clone() };
            if let Err(e) = a.definir_surveillance(s) {
                tracing::warn!("fréquences : {e}");
            }
            a.configuration().surveillance.clone()
        };
        self.as_mut().set_intervalle_impression(s.intervalle_impression_s);
        self.as_mut().set_intervalle_repos(s.intervalle_repos_s);
        self.as_mut().relancer_surveillance();
    }

    fn ouvrir_jumeau(mut self: Pin<&mut Self>, url: &QString) {
        let Some(app) = self.app.clone() else { return };
        let texte = url.to_string();
        let chemin = std::path::PathBuf::from(texte.strip_prefix("file://").map(decoder_url).unwrap_or(texte));
        self.as_mut().set_jumeau_ouverture(QString::from(r#"{"en_cours":true,"erreur":null}"#));
        let fil = self.qt_thread();
        moteur().spawn(async move {
            let r = tokio::task::spawn_blocking(move || ModeleJumeau::depuis_fichier(&chemin, Source::Ouvert)).await;
            let erreur = match r {
                Ok(Ok(m)) => {
                    app.lock().expect("application").installer_jumeau(Some(Arc::new(m)));
                    None
                }
                Ok(Err(e)) => Some(e),
                Err(e) => Some(e.to_string()),
            };
            let etat = json!({"en_cours": false, "erreur": erreur}).to_string();
            let _ = fil.queue(move |mut o| o.as_mut().set_jumeau_ouverture(QString::from(&etat)));
        });
    }

    fn fermer_jumeau(self: Pin<&mut Self>) {
        if let Some(app) = self.app.clone() {
            app.lock().expect("application").installer_jumeau(None);
        }
    }

    fn definir_notifications(mut self: Pin<&mut Self>, actives: bool) {
        if let Some(app) = self.app.clone()
            && let Err(e) = app.lock().expect("application").definir_notifications(actives)
        {
            tracing::warn!("notifications : {e}");
        }
        self.as_mut().set_notifications(actives);
    }

    fn tester_notification(self: Pin<&mut Self>) {
        let n = Notification {
            cle: "essai",
            titre: "Takumi : notification d'essai".into(),
            texte: "Les notifications de Takumi s'affichent ici : fin d'impression, pause, erreur.".into(),
            urgence: Urgence::Normale,
        };
        moteur().spawn_blocking(move || afficher_notification(&n));
    }

    fn charger_fichiers(mut self: Pin<&mut Self>) {
        let Some(pilote) = self.app.as_ref().and_then(|a| a.lock().expect("application").pilote()) else {
            self.as_mut().set_fichiers(QString::from(r#"{"en_cours":false,"erreur":"Imprimante non connectée.","fichiers":[]}"#));
            return;
        };
        self.as_mut().set_fichiers(QString::from(r#"{"en_cours":true,"erreur":null,"fichiers":[]}"#));
        let fil = self.qt_thread();
        moteur().spawn(async move {
            use base64::Engine;
            let texte = match pilote.fichiers().await {
                Ok(noms) => {
                    let mut liste = Vec::new();
                    for nom in noms.into_iter().take(50) {
                        let miniature = match pilote.miniature(&nom).await {
                            Ok(Some(png)) => format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)),
                            _ => String::new(),
                        };
                        liste.push(json!({"nom": nom, "miniature": miniature}));
                    }
                    json!({"en_cours": false, "erreur": null, "fichiers": liste}).to_string()
                }
                Err(e) => json!({"en_cours": false, "erreur": e.to_string(), "fichiers": []}).to_string(),
            };
            let _ = fil.queue(move |mut o| o.as_mut().set_fichiers(QString::from(&texte)));
        });
    }

    fn executer_confirme(mut self: Pin<&mut Self>, code: &QString, fichier: &QString, nivellement: bool) {
        let Some(action) = action_depuis(&code.to_string(), fichier.to_string(), nivellement) else { return };
        let Some(pilote) = self.app.as_ref().and_then(|a| a.lock().expect("application").pilote()) else { return };
        let libelle = action.libelle();
        self.as_mut().set_commande(commande_json(true, false, &format!("{libelle}…")));
        let fil = self.qt_thread();
        moteur().spawn(async move {
            let r = pilote.executer(action, Confirmation::par_l_utilisateur(libelle.clone())).await;
            let (succes, message) = message_issue(&libelle, &r);
            let _ = fil.queue(move |mut o| o.as_mut().set_commande(commande_json(false, succes, &message)));
        });
    }

    fn envoyer_confirme(mut self: Pin<&mut Self>, url: &QString, imprimer: bool, nivellement: bool) {
        let Some(pilote) = self.app.as_ref().and_then(|a| a.lock().expect("application").pilote()) else { return };
        let texte = url.to_string();
        let chemin = std::path::PathBuf::from(texte.strip_prefix("file://").map(decoder_url).unwrap_or(texte));
        let nom = chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let libelle = if imprimer { format!("Envoyer et imprimer « {nom} »") } else { format!("Envoyer « {nom} »") };
        // Fichier découpé par Takumi : filament à débiter de la bobine à la fin de l'impression.
        let consommation = self.prep.as_ref().and_then(|p| {
            let r = p.json()["decoupe"]["resultat"].clone();
            (imprimer && r["chemin"].as_str() == Some(&*chemin.to_string_lossy())).then(|| (r["filament_g"].as_f64(), r["bobine"].as_u64()))
        });
        self.as_mut().set_commande(commande_json(true, false, &format!("{libelle}…")));
        let fil = self.qt_thread();
        let app = self.app.clone();
        moteur().spawn(async move {
            let o = OptionsEnvoi { imprimer, nivellement };
            let r = pilote.envoyer(&chemin, o, Confirmation::par_l_utilisateur(libelle.clone())).await;
            if r.is_ok()
                && let (Some(app), Some((Some(g), bobine))) = (&app, consommation)
                && let Err(e) = app.lock().expect("application").filaments_mut().noter_envoi(&nom, g, bobine)
            {
                tracing::warn!("consommation de filament non notée : {e}");
            }
            // Fichier transféré : copie locale conservée pour le jumeau 3D.
            if r.is_ok()
                && let Some(app) = app
                && let Err(e) = app.lock().expect("application").conserver_copie(&chemin)
            {
                tracing::warn!("copie locale de « {} » non conservée : {e}", chemin.display());
            }
            let (succes, message) = message_issue(&libelle, &r);
            let _ = fil.queue(move |mut o| {
                o.as_mut().set_commande(commande_json(false, succes, &message));
                o.as_mut().charger_fichiers();
            });
        });
    }
}

fn chemin_url(url: &QString) -> std::path::PathBuf {
    let texte = url.to_string();
    std::path::PathBuf::from(texte.strip_prefix("file://").map(decoder_url).unwrap_or(texte))
}

impl qobject::Takumi {
    /// Publie l'état de la page « Préparer » ; `apercu` : republier aussi le maillage de l'aperçu.
    fn publier_preparation(mut self: Pin<&mut Self>, apercu: bool) {
        let Some(p) = self.prep.as_ref() else { return };
        let texte = p.json().to_string();
        let octets = apercu.then(|| p.apercu().map(|a| a.maillage.octets()).unwrap_or_default());
        if let Some(o) = octets {
            self.as_mut().set_apercu_donnees(QByteArray::from(o.as_slice()));
        }
        self.as_mut().set_preparation(QString::from(&texte));
    }

    /// Publie l'inventaire des filaments et le transmet à la page « Préparer ».
    fn publier_filaments(mut self: Pin<&mut Self>) {
        let Some(app) = self.app.clone() else { return };
        let (texte, bobines, active) = {
            let a = app.lock().expect("application");
            let f = a.filaments();
            (f.json().to_string(), f.bobines.clone(), f.active)
        };
        self.as_mut().set_filaments(QString::from(&texte));
        self.modifier_preparation(|p| p.definir_bobines(bobines, active));
    }

    /// Applique une modification à la préparation puis republie (l'aperçu disparaît alors).
    fn modifier_preparation(mut self: Pin<&mut Self>, f: impl FnOnce(&mut Preparation)) {
        let changement = {
            let mut r = self.as_mut().rust_mut();
            let Some(p) = r.prep.as_mut() else { return };
            let avait_apercu = p.apercu().map(|a| Arc::as_ptr(&a.maillage));
            f(p);
            avait_apercu != p.apercu().map(|a| Arc::as_ptr(&a.maillage))
        };
        self.publier_preparation(changement);
    }
}

impl qobject::Takumi {
    fn importer_modeles(self: Pin<&mut Self>, urls: &QString) {
        let urls = urls.to_string().lines().map(String::from).collect();
        self.importer_puis(urls, false);
    }

    /// Importe des modèles ; `decouper` : lance le découpage une fois l'import terminé.
    fn importer_puis(mut self: Pin<&mut Self>, urls: Vec<String>, decouper: bool) {
        let chemins: Vec<_> = urls.iter().filter(|l| !l.trim().is_empty()).map(|l| chemin_url(&QString::from(l.trim()))).collect();
        if chemins.is_empty() {
            return;
        }
        self.as_mut().modifier_preparation(|p| p.debut_import());
        let fil = self.qt_thread();
        moteur().spawn(async move {
            let r = tokio::task::spawn_blocking(move || {
                let (mut objets, mut erreurs) = (Vec::new(), Vec::new());
                for c in chemins {
                    let nom = c.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    match takumi_slicer::maillage::importer(&c) {
                        Ok(o) => objets.extend(o),
                        Err(e) => erreurs.push((nom, e.to_string())),
                    }
                }
                (objets, erreurs)
            })
            .await;
            let (objets, erreurs) = r.unwrap_or_else(|e| (Vec::new(), vec![("import".into(), e.to_string())]));
            let _ = fil.queue(move |mut o| {
                o.as_mut().modifier_preparation(|p| p.fin_import(objets, erreurs));
                if decouper {
                    o.decouper();
                }
            });
        });
    }

    fn maillage_objet(&self, id: i64) -> QByteArray {
        let o = self.prep.as_ref().and_then(|p| p.plateau.objet(id as u64)).map(|o| takumi_slicer::plateau::octets_affichage(&o.maillage)).unwrap_or_default();
        QByteArray::from(o.as_slice())
    }

    fn deplacer_objet(self: Pin<&mut Self>, id: i64, x: f64, y: f64) {
        self.modifier_preparation(|p| p.deplacer(id as u64, x as f32, y as f32));
    }

    fn tourner_objet(self: Pin<&mut Self>, id: i64, axe: &QString, degres: f64) {
        let axe = axe.to_string();
        self.modifier_preparation(|p| p.tourner(id as u64, &axe, degres as f32));
    }

    fn reinitialiser_rotation(self: Pin<&mut Self>, id: i64) {
        self.modifier_preparation(|p| p.reinitialiser_rotation(id as u64));
    }

    fn echelle_objet(self: Pin<&mut Self>, id: i64, pourcentage: f64) {
        self.modifier_preparation(|p| p.echelle(id as u64, pourcentage as f32));
    }

    fn dupliquer_objet(self: Pin<&mut Self>, id: i64) {
        self.modifier_preparation(|p| p.dupliquer(id as u64));
    }

    fn retirer_objet(self: Pin<&mut Self>, id: i64) {
        self.modifier_preparation(|p| p.retirer(id as u64));
    }

    fn vider_plateau(self: Pin<&mut Self>) {
        self.modifier_preparation(|p| p.vider());
    }

    fn disposer_objets(self: Pin<&mut Self>) {
        self.modifier_preparation(|p| p.disposer());
    }

    fn definir_reglages(self: Pin<&mut Self>, reglages: &QString) {
        let r = reglages.to_string();
        self.modifier_preparation(|p| p.definir_reglages(&r));
    }

    fn decouper(mut self: Pin<&mut Self>) {
        let mut travail = None;
        self.as_mut().modifier_preparation(|p| travail = p.lancer());
        let Some(t) = travail else { return };
        let fil = self.qt_thread();
        moteur().spawn(async move {
            let r = tokio::task::spawn_blocking(move || {
                let res = t.moteur.decouper_avec(&t.plateau, &t.profils, &t.reglages, &t.surcharge, &t.dossier, &t.annuler)?;
                let octets = std::fs::read(&res.fichier)?;
                let apercu = Apercu::depuis_octets(&octets).map_err(|e| takumi_slicer::orca::ErreurDecoupe::Echec(format!("fichier produit illisible : {e}")))?;
                Ok((res, apercu))
            })
            .await;
            let r = r.unwrap_or_else(|e| Err(takumi_slicer::orca::ErreurDecoupe::Echec(e.to_string())));
            let _ = fil.queue(move |o| o.modifier_preparation(|p| p.terminer(r)));
        });
    }

    fn annuler_decoupe(self: Pin<&mut Self>) {
        if let Some(p) = self.prep.as_ref() {
            p.annuler();
        }
    }

    fn ouvrir_decoupe(mut self: Pin<&mut Self>, url: &QString) {
        let chemin = chemin_url(url);
        self.as_mut().modifier_preparation(|p| p.debut_import());
        let fil = self.qt_thread();
        moteur().spawn(async move {
            let c = chemin.clone();
            let r = tokio::task::spawn_blocking(move || {
                let octets = std::fs::read(&c).map_err(|e| e.to_string())?;
                let t = takumi_gcode::lire(&octets).map_err(|e| e.to_string())?;
                let apercu = Apercu::depuis_octets(&octets)?;
                Ok((apercu, t.entete.duree_s, t.entete.couches.or(Some(t.couches.len() as u32))))
            })
            .await;
            let r = r.unwrap_or_else(|e| Err(e.to_string()));
            let _ = fil.queue(move |o| {
                o.modifier_preparation(|p| {
                    p.fin_import(Vec::new(), Vec::new());
                    p.ouvrir_decoupe(&chemin, r);
                })
            });
        });
    }

    fn fermer_resultat(self: Pin<&mut Self>) {
        self.modifier_preparation(|p| p.fermer_resultat());
    }

    fn enregistrer_resultat(self: Pin<&mut Self>, url: &QString) {
        let destination = chemin_url(url);
        let source = self.prep.as_ref().and_then(|p| p.json()["decoupe"]["resultat"]["chemin"].as_str().map(std::path::PathBuf::from));
        let Some(source) = source else { return };
        let message = match std::fs::copy(&source, &destination) {
            Ok(_) => format!("Fichier enregistré : {}", destination.display()),
            Err(e) => format!("Enregistrement impossible ({}) : {e}", destination.display()),
        };
        self.modifier_preparation(|p| p.noter(message));
    }
}

impl qobject::Takumi {
    fn actualiser(mut self: Pin<&mut Self>) {
        tracing::info!("actualisation demandée : reconnexion à l'imprimante");
        self.as_mut().set_commande(commande_json(false, false, ""));
        self.as_mut().relancer_surveillance();
        self.as_mut().charger_fichiers();
    }

    fn enregistrer_bobine(mut self: Pin<&mut Self>, bobine: &QString) -> QString {
        let Some(app) = self.app.clone() else { return QString::from("Takumi n'est pas démarré.") };
        let b: takumi_core::filaments::Bobine = match serde_json::from_str(&bobine.to_string()) {
            Ok(b) => b,
            Err(e) => return QString::from(&format!("Bobine invalide : {e}")),
        };
        let r = app.lock().expect("application").filaments_mut().enregistrer_bobine(b);
        self.as_mut().publier_filaments();
        match r {
            Ok(_) => QString::default(),
            Err(e) => QString::from(&format!("Enregistrement impossible : {e}")),
        }
    }

    fn retirer_bobine(mut self: Pin<&mut Self>, id: i64) {
        if let Some(app) = self.app.clone()
            && let Err(e) = app.lock().expect("application").filaments_mut().retirer(id as u64)
        {
            tracing::warn!("bobine non retirée : {e}");
        }
        self.as_mut().publier_filaments();
    }

    fn activer_bobine(mut self: Pin<&mut Self>, id: i64) {
        if let Some(app) = self.app.clone()
            && let Err(e) = app.lock().expect("application").filaments_mut().activer(id as u64)
        {
            tracing::warn!("bobine non mise en place : {e}");
        }
        self.as_mut().publier_filaments();
    }
}

/// Décode les séquences `%XX` d'un chemin d'URL `file://`.
fn decoder_url(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodage_des_url_de_fichier() {
        assert_eq!(super::decoder_url("/home/a/Pi%C3%A8ce%20un.gcode"), "/home/a/Pièce un.gcode");
        assert_eq!(super::decoder_url("/tmp/100%"), "/tmp/100%");
    }

}
