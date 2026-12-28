//! Surveillance contre le simulateur (jamais contre l'imprimante réelle).

use std::net::SocketAddr;
use std::time::Duration;

use takumi_core::config::Surveillance;
use takumi_core::historique::Historique;
use takumi_core::surveillance::{EtatConnexion, Evenement, Moniteur, Vue};
use takumi_printer::flashforge::{Connexion, Identifiants};
use takumi_simulateur::{Configuration, Scenario, Simulateur};

async fn simulateur(scenario: Scenario, vitesse: f64) -> Simulateur {
    let local: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let config = Configuration { scenario, vitesse, ..Default::default() };
    Simulateur::demarrer(config, local, local).await.unwrap()
}

fn connexion(s: &Simulateur, code: &str) -> Connexion {
    let mut c = Connexion::nouvelle(
        "127.0.0.1",
        Identifiants { numero_serie: "SNADV50000001".into(), code_acces: code.into() },
    );
    c.port_http = s.adresse_http.port();
    c.port_tcp = s.adresse_tcp.port();
    c.delai = Duration::from_millis(800);
    c
}

fn reglages() -> Surveillance {
    Surveillance { intervalle_impression_s: 1.0, intervalle_repos_s: 1.0, delai_reponse_s: 1.0 }
}

async fn attendre(m: &mut Moniteur, condition: impl Fn(&Vue) -> bool) -> Vue {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if condition(&m.vue.borrow()) {
                return m.vue.borrow().clone();
            }
            m.vue.changed().await.unwrap();
        }
    })
    .await
    .expect("condition non atteinte à temps")
}

#[tokio::test]
async fn suit_une_impression_et_alimente_l_historique() {
    let sim = simulateur(Scenario::Impression, 400.0).await;
    let mut m = Moniteur::demarrer(connexion(&sim, "0000abcd"), reglages());
    let mut ev = m.evenements();
    let v = attendre(&mut m, |v| v.connexion == EtatConnexion::Connectee).await;
    let etat = v.etat.unwrap();
    assert!(etat.statut.as_ref().unwrap().travail_en_cours());
    assert_eq!(etat.travail.fichier.as_deref(), Some("cube-simulation.gcode.3mf"));
    assert_eq!(etat.position, Some((0.0, 0.0, 0.0)));
    assert_eq!(v.identite.unwrap().buse_mm, Some(0.4));
    assert_eq!(ev.recv().await.unwrap(), Evenement::Connectee);

    let mut h = Historique::en_memoire().unwrap();
    h.observer("SNADV50000001", &etat).unwrap();
    let v = attendre(&mut m, |v| v.etat.as_ref().is_some_and(|e| e.travail.progression.is_some_and(|p| p > 0.0))).await;
    assert!(v.temperatures.len() >= 2);
    h.observer("SNADV50000001", v.etat.as_ref().unwrap()).unwrap();
    let l = h.liste(5).unwrap();
    assert_eq!(l.len(), 1);
    assert!(l[0].fin.is_none());
}

/// Comportement réel de l'Adventurer 5M : « printing » dès la préparation (progression 0), puis
/// retour direct à « ready » quand l'état « completed » est trop bref pour être observé.
#[tokio::test]
async fn preparation_puis_fin_manquee_compte_comme_terminee() {
    use takumi_core::config::ImprimanteEnregistree;
    use takumi_core::presentation;
    use takumi_simulateur::Impression;

    let local: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let impression = Impression { chauffe_s: 2.0, duree_s: 10.0, couches: 2, fin_affichee_s: 0.0, ..Default::default() };
    let config = Configuration { scenario: Scenario::Impression, vitesse: 1.0, impression, ..Default::default() };
    let sim = Simulateur::demarrer(config, local, local).await.unwrap();
    let mut m = Moniteur::demarrer(connexion(&sim, "0000abcd"), reglages());
    let imp = ImprimanteEnregistree {
        numero_serie: "SNADV50000001".into(),
        nom: "Simulateur".into(),
        modele: "Flashforge Adventurer 5M".into(),
        hote: "127.0.0.1".into(),
        port_http: sim.adresse_http.port(),
        port_tcp: sim.adresse_tcp.port(),
    };

    let mut h = Historique::en_memoire().unwrap();
    let mut codes = Vec::new();
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            m.vue.changed().await.unwrap();
            let v = m.vue.borrow().clone();
            let Some(etat) = v.etat.as_ref() else { continue };
            h.observer("SNADV50000001", etat).unwrap();
            let tb = presentation::tableau_de_bord(&imp, &v, std::time::SystemTime::now(), 30.0);
            let code = tb.statut.map(|s| s.code).unwrap_or_default();
            if codes.last() != Some(&code) {
                codes.push(code.clone());
            }
            if code == "prete" && codes.len() > 1 {
                break;
            }
        }
    })
    .await
    .expect("fin de l'impression simulée");

    assert_eq!(codes, ["preparation", "impression", "prete"]);
    let l = h.liste(5).unwrap();
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].statut_final.as_deref(), Some("terminee"), "l'état « completed » a été manqué : la dernière couche suffit");
}

#[tokio::test]
async fn code_refuse() {
    let sim = simulateur(Scenario::Repos, 1.0).await;
    let mut m = Moniteur::demarrer(connexion(&sim, "mauvais"), reglages());
    let v = attendre(&mut m, |v| v.connexion == EtatConnexion::CodeRefuse).await;
    assert!(v.etat.is_none());
}

#[tokio::test]
async fn perte_de_connexion_conserve_les_dernieres_donnees() {
    let sim = simulateur(Scenario::Repos, 1.0).await;
    let mut m = Moniteur::demarrer(connexion(&sim, "0000abcd"), reglages());
    let mut ev = m.evenements();
    attendre(&mut m, |v| v.connexion == EtatConnexion::Connectee).await;
    drop(sim);
    let v = attendre(&mut m, |v| matches!(v.connexion, EtatConnexion::Injoignable { .. })).await;
    assert!(v.etat.is_some(), "les dernières valeurs doivent rester disponibles");
    assert!(v.derniere_reussite.is_some());
    loop {
        if let Evenement::Deconnectee { .. } = ev.recv().await.unwrap() {
            break;
        }
    }
}

#[tokio::test]
async fn assistant_verifie_puis_enregistre() {
    use takumi_core::application::Application;
    use takumi_core::config::Emplacements;

    let s = simulateur(Scenario::Repos, 1.0).await;
    let ports = (s.adresse_tcp.port(), s.adresse_http.port());
    let delai = Duration::from_millis(800);

    let refus = Application::verifier_imprimante("127.0.0.1", ports, "mauvais0", delai).await;
    assert!(refus.unwrap_err().to_string().to_lowercase().contains("code"));

    let imp = Application::verifier_imprimante("127.0.0.1", ports, "0000abcd", delai).await.unwrap();
    assert_eq!(imp.numero_serie, "SNADV50000001");
    assert_eq!((imp.port_tcp, imp.port_http), ports);

    let d = std::env::temp_dir().join(format!("takumi-assistant-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let mut app = Application::ouvrir(Emplacements::sous(&d)).unwrap();
    app.enregistrer_imprimante(imp, "0000abcd").unwrap();
    let mut vue = app.demarrer_surveillance().expect("surveillance");
    tokio::time::timeout(Duration::from_secs(10), async {
        while !matches!(vue.borrow().connexion, EtatConnexion::Connectee) {
            vue.changed().await.unwrap();
        }
    })
    .await
    .expect("connexion");
    let tb = app.tableau_de_bord(std::time::SystemTime::now());
    assert_eq!(tb.connexion.code, "connectee");
    assert_eq!(tb.statut.unwrap().code, "prete");
    std::fs::remove_dir_all(&d).unwrap();
}

/// Pilotage complet par le cœur, contre le simulateur uniquement.
#[tokio::test]
async fn pilotage_confirme_et_observe() {
    use takumi_core::pilotage::{Confirmation, ErreurPilotage, Issue, Pilote};
    use takumi_printer::flashforge::ClientHttp;
    use takumi_printer::modele::{Action, OptionsEnvoi};
    use takumi_simulateur::Impression;

    let local: SocketAddr = "127.0.0.1:0".parse().unwrap();
    // Impression courte : préparation 1 s, impression 20 s (temps réel).
    let impression = Impression { chauffe_s: 1.0, duree_s: 20.0, couches: 10, ..Default::default() };
    let config = Configuration { scenario: Scenario::Repos, vitesse: 1.0, impression, ..Default::default() };
    let sim = Simulateur::demarrer(config, local, local).await.unwrap();
    let c = connexion(&sim, "0000abcd");
    let client = ClientHttp::nouveau("127.0.0.1", c.port_http, c.identifiants.clone(), c.delai).unwrap();
    let mut m = Moniteur::demarrer(c, reglages());
    attendre(&mut m, |v| v.connexion == EtatConnexion::Connectee).await;
    let p = Pilote::nouveau(client, m.vue.clone(), m.reveil());
    let ok = |l: &str| Confirmation::par_l_utilisateur(l);

    // Refus avant envoi : rien n'atteint l'imprimante.
    let refus = p.executer(Action::Pause, ok("pause")).await;
    assert!(matches!(refus, Err(ErreurPilotage::Interdit(_))), "{refus:?}");
    assert!(sim.journal().is_empty());

    assert_eq!(p.executer(Action::Eclairage(false), ok("lumière")).await.unwrap(), Issue::Confirmee);

    let d = std::env::temp_dir().join(format!("takumi-pilotage-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("essai.gcode");
    std::fs::write(&f, b"G28\n").unwrap();
    let o = OptionsEnvoi { imprimer: true, nivellement: false };
    assert_eq!(p.envoyer(&f, o, ok("envoi")).await.unwrap(), Issue::Confirmee);
    std::fs::remove_dir_all(&d).unwrap();

    // Attendre la première couche, puis pause / reprise / annulation.
    attendre(&mut m, |v| v.etat.as_ref().is_some_and(|e| e.travail.progression.is_some_and(|x| x > 0.0))).await;
    assert_eq!(p.executer(Action::Pause, ok("pause")).await.unwrap(), Issue::Confirmee);
    attendre(&mut m, |v| v.etat.as_ref().and_then(|e| e.statut.clone()) == Some(takumi_printer::modele::Statut::EnPause)).await;
    assert_eq!(p.executer(Action::Reprise, ok("reprise")).await.unwrap(), Issue::Confirmee);
    assert_eq!(p.executer(Action::Annulation, ok("annulation")).await.unwrap(), Issue::Confirmee);

    let j = sim.journal();
    assert_eq!(j.len(), 5, "{j:?}");
    assert!(j[1].starts_with("uploadGcode essai.gcode taille=4 printNow=true"));
}

/// Intervalle de repos long : l'action déclenche une lecture fraîche au lieu d'être refusée.
#[tokio::test]
async fn action_avec_surveillance_lente() {
    use takumi_core::pilotage::{Confirmation, Issue, Pilote};
    use takumi_printer::flashforge::ClientHttp;
    use takumi_printer::modele::Action;

    let sim = simulateur(Scenario::Repos, 1.0).await;
    let c = connexion(&sim, "0000abcd");
    let client = ClientHttp::nouveau("127.0.0.1", c.port_http, c.identifiants.clone(), c.delai).unwrap();
    let lent = Surveillance { intervalle_impression_s: 60.0, intervalle_repos_s: 300.0, delai_reponse_s: 1.0 };
    let mut m = Moniteur::demarrer(c, lent);
    attendre(&mut m, |v| v.connexion == EtatConnexion::Connectee).await;
    tokio::time::sleep(Duration::from_secs(8)).await; // état vieux de 8 s (> 7,5 s)
    let p = Pilote::nouveau(client, m.vue.clone(), m.reveil());
    let r = p.executer(Action::Eclairage(false), Confirmation::par_l_utilisateur("lumière")).await;
    assert_eq!(r.unwrap(), Issue::Confirmee);
}

/// Message de fin non validé sur l'écran : l'impression confirmée le valide d'abord à distance
/// (l'imprimante refuse sinon le travail), puis l'action seule est refusée faute de message.
#[tokio::test]
async fn impression_apres_fin_non_validee() {
    use takumi_core::pilotage::{Confirmation, ErreurPilotage, Issue, Pilote};
    use takumi_printer::flashforge::ClientHttp;
    use takumi_printer::modele::{Action, OptionsEnvoi, Statut};

    let sim = simulateur(Scenario::Terminee, 1.0).await;
    let c = connexion(&sim, "0000abcd");
    let client = ClientHttp::nouveau("127.0.0.1", c.port_http, c.identifiants.clone(), c.delai).unwrap();
    let mut m = Moniteur::demarrer(c, reglages());
    attendre(&mut m, |v| v.etat.as_ref().and_then(|e| e.statut.clone()) == Some(Statut::Terminee)).await;
    let p = Pilote::nouveau(client, m.vue.clone(), m.reveil());
    let ok = |l: &str| Confirmation::par_l_utilisateur(l);

    let d = std::env::temp_dir().join(format!("takumi-fin-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("suite.gcode");
    std::fs::write(&f, b"G28\n").unwrap();
    let o = OptionsEnvoi { imprimer: true, nivellement: false };
    assert_eq!(p.envoyer(&f, o, ok("envoi")).await.unwrap(), Issue::Confirmee);
    std::fs::remove_dir_all(&d).unwrap();
    let j = sim.journal();
    assert!(j[0].starts_with("stateCtrl_cmd"), "{j:?}");
    assert!(j[1].starts_with("uploadGcode suite.gcode taille=4 printNow=true"), "{j:?}");

    let r = p.executer(Action::ValiderFin, ok("fin")).await;
    assert!(matches!(r, Err(ErreurPilotage::Interdit(_))), "{r:?}");
}
