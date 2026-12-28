//! Simulateur d'Adventurer 5M pour les tests de Takumi.
//!
//! Sert le protocole TCP (port 8899 sur l'imprimante) en lecture seule et l'API HTTP (port 8898),
//! commandes de pilotage comprises (éclairage, pause, reprise, annulation, envoi, impression).
//! Ne remplace pas une validation sur l'imprimante réelle : voir [`modele`] pour la provenance
//! des réponses. Les réactions aux commandes sont synthétiques tant qu'elles n'ont pas été
//! relevées sur l'imprimante (voir `docs/PROTOCOLE-AD5M.md`).

pub mod modele;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::Instant;

pub use modele::{Impression, Scenario};

/// Configuration d'un simulateur.
#[derive(Debug, Clone)]
pub struct Configuration {
    pub scenario: Scenario,
    pub impression: Impression,
    /// Facteur d'accélération du temps simulé (1.0 = temps réel).
    pub vitesse: f64,
    pub numero_serie: String,
    /// Code d'accès attendu par l'API HTTP (factice ; jamais le code d'une vraie imprimante).
    pub code_acces: String,
    /// Scénario `Coupure` : nombre de réponses TCP avant fermeture.
    pub reponses_avant_coupure: usize,
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            scenario: Scenario::Repos,
            impression: Impression::default(),
            vitesse: 1.0,
            numero_serie: "SNADV50000001".into(),
            code_acces: "0000abcd".into(),
            reponses_avant_coupure: 3,
        }
    }
}

/// Durée de l'état « pausing » avant « pause » (≈ 4 s relevées le 25/12/2026).
const PAUSE_EN_COURS_S: f64 = 4.0;
/// Réchauffage de la buse à la reprise, état « heating » (≈ 20 s relevées le 25/12/2026).
const REPRISE_S: f64 = 20.0;
/// Durée simulée de l'état « cancel » avant « ready » (synthétique).
const ANNULATION_S: f64 = 5.0;
/// Durée simulée ajoutée à la préparation quand le nivellement est demandé (≈ 150 s observées).
const NIVELLEMENT_S: f64 = 150.0;
/// Taille maximale d'un fichier reçu.
const TAILLE_MAX_FICHIER: usize = 64 * 1024 * 1024;

/// Travail lancé par une commande (ou par le scénario `impression`).
struct Travail {
    impression: Impression,
    debut: f64,
    pause_cumulee: f64,
    pause_depuis: Option<f64>,
    /// Fin du réchauffage de reprise (la pause dure jusque-là).
    reprise_fin: Option<f64>,
    annule_a: Option<f64>,
}

struct Pilotage {
    fichiers: Vec<String>,
    eclairage: bool,
    travail: Option<Travail>,
    /// Message de fin validé à distance (scénario `terminee`, sans travail lancé).
    fin_validee: bool,
    journal: Vec<String>,
}

struct Etat {
    config: Configuration,
    debut: Instant,
    pilotage: Mutex<Pilotage>,
}

impl Etat {
    fn temps(&self) -> f64 {
        self.debut.elapsed().as_secs_f64() * self.config.vitesse
    }

    fn instantane(&self) -> modele::Instantane {
        let t = self.temps();
        let mut p = self.pilotage.lock().expect("pilotage");
        if let Some(tr) = p.travail.as_mut()
            && let (Some(d), Some(f)) = (tr.pause_depuis, tr.reprise_fin)
            && t >= f
        {
            tr.pause_cumulee += f - d;
            tr.pause_depuis = None;
            tr.reprise_fin = None;
        }
        let Some(tr) = p.travail.as_ref() else {
            let scenario = match self.config.scenario {
                Scenario::Impression => Scenario::Repos,
                Scenario::Terminee if p.fin_validee => Scenario::Repos,
                s => s,
            };
            return modele::instantane(scenario, &self.config.impression, t);
        };
        let pause_en_cours = tr.pause_depuis.map(|d| t - d).unwrap_or(0.0);
        let fige = tr.annule_a.unwrap_or(t);
        let t_travail = fige - tr.debut - tr.pause_cumulee - tr.pause_depuis.map(|d| fige - d).unwrap_or(0.0);
        let mut s = modele::instantane(Scenario::Impression, &tr.impression, t_travail.max(0.0));
        if let Some(a) = tr.annule_a {
            if t - a >= ANNULATION_S {
                p.travail = None;
                return modele::instantane(Scenario::Repos, &self.config.impression, t);
            }
            s.statut = "cancel";
            s.buse.1 = 0.0;
            s.plateau.1 = 0.0;
        } else if tr.reprise_fin.is_some() {
            // Relevé réel : « heating », buse réchauffée, et printLayer égal au nombre total.
            s.statut = "heating";
            s.couche.0 = s.couche.1;
        } else if tr.pause_depuis.is_some() {
            // Relevé réel : chauffe de la buse coupée pendant la pause, plateau maintenu.
            s.statut = if pause_en_cours < PAUSE_EN_COURS_S { "pausing" } else { "pause" };
            s.etat_machine = "PAUSED";
            s.buse = ((s.buse.0 - pause_en_cours * 1.1).max(22.5), 0.0);
        } else if s.statut == "ready" {
            p.travail = None;
        }
        s
    }

    fn noter(&self, entree: String) {
        self.pilotage.lock().expect("pilotage").journal.push(entree);
    }

    /// Lance un travail si l'imprimante est libre.
    fn lancer(&self, fichier: &str, nivellement: bool) -> Result<(), &'static str> {
        let occupee = self.instantane().statut != "ready";
        let t = self.temps();
        let mut p = self.pilotage.lock().expect("pilotage");
        if occupee {
            return Err("Printer is busy");
        }
        if !p.fichiers.iter().any(|f| f == fichier) {
            return Err("File not exist");
        }
        let mut impression = Impression { fichier: fichier.to_string(), ..self.config.impression.clone() };
        if nivellement {
            impression.chauffe_s += NIVELLEMENT_S;
        }
        p.travail = Some(Travail { impression, debut: t, pause_cumulee: 0.0, pause_depuis: None, reprise_fin: None, annule_a: None });
        Ok(())
    }
}

/// Simulateur en cours d'exécution ; s'arrête quand il est détruit.
pub struct Simulateur {
    pub adresse_tcp: SocketAddr,
    pub adresse_http: SocketAddr,
    taches: Vec<tokio::task::JoinHandle<()>>,
    etat: Arc<Etat>,
}

impl Drop for Simulateur {
    fn drop(&mut self) {
        for t in &self.taches {
            t.abort();
        }
    }
}

impl Simulateur {
    /// Commandes de pilotage reçues, dans l'ordre (pour vérifier ce que Takumi a envoyé).
    pub fn journal(&self) -> Vec<String> {
        self.etat.pilotage.lock().expect("pilotage").journal.clone()
    }

    /// Fichiers présents sur l'imprimante simulée (du plus ancien au plus récent).
    pub fn fichiers(&self) -> Vec<String> {
        self.etat.pilotage.lock().expect("pilotage").fichiers.clone()
    }

    /// Démarre les serveurs TCP et HTTP sur les adresses données (port 0 = port libre).
    pub async fn demarrer(
        config: Configuration,
        tcp: SocketAddr,
        http: SocketAddr,
    ) -> std::io::Result<Self> {
        let travail = (config.scenario == Scenario::Impression).then(|| Travail {
            impression: config.impression.clone(),
            debut: 0.0,
            pause_cumulee: 0.0,
            pause_depuis: None,
            reprise_fin: None,
            annule_a: None,
        });
        let fichiers = vec!["Cube d'essai.gcode".to_string(), config.impression.fichier.clone()];
        let pilotage = Mutex::new(Pilotage { fichiers, eclairage: true, travail, fin_validee: false, journal: Vec::new() });
        let etat = Arc::new(Etat { config, debut: Instant::now(), pilotage });
        let etat_public = etat.clone();
        let ecoute_tcp = TcpListener::bind(tcp).await?;
        let ecoute_http = TcpListener::bind(http).await?;
        let adresse_tcp = ecoute_tcp.local_addr()?;
        let adresse_http = ecoute_http.local_addr()?;
        let e1 = etat.clone();
        let t1 = tokio::spawn(async move {
            while let Ok((s, _)) = ecoute_tcp.accept().await {
                tokio::spawn(session_tcp(s, e1.clone()));
            }
        });
        let t2 = tokio::spawn(async move {
            while let Ok((s, _)) = ecoute_http.accept().await {
                tokio::spawn(session_http(s, etat.clone()));
            }
        });
        Ok(Self { adresse_tcp, adresse_http, taches: vec![t1, t2], etat: etat_public })
    }
}

async fn session_tcp(socket: TcpStream, etat: Arc<Etat>) {
    let (lecture, mut ecriture) = socket.into_split();
    let mut lignes = BufReader::new(lecture).lines();
    let mut servies = 0usize;
    while let Ok(Some(ligne)) = lignes.next_line().await {
        let s = etat.instantane();
        let Some(reponse) = modele::reponse_tcp(&ligne, &s) else { continue };
        let a_envoyer = match etat.config.scenario {
            Scenario::Muette => continue,
            Scenario::Incomplete => {
                // En-tête et première ligne seulement : jamais de « ok ».
                reponse.split_inclusive("\r\n").take(2).collect::<String>()
            }
            Scenario::Coupure if servies >= etat.config.reponses_avant_coupure => return,
            _ => reponse,
        };
        if ecriture.write_all(a_envoyer.as_bytes()).await.is_err() {
            return;
        }
        servies += 1;
    }
}

/// Requête HTTP reçue.
struct Requete {
    chemin: String,
    entetes: Vec<(String, String)>,
    corps: Vec<u8>,
}

impl Requete {
    fn entete(&self, nom: &str) -> Option<&str> {
        self.entetes.iter().find(|(k, _)| k.eq_ignore_ascii_case(nom)).map(|(_, v)| v.as_str())
    }
}

/// Serveur HTTP/1.1 minimal : une requête `POST` par connexion (JSON ou multipart).
async fn session_http(socket: TcpStream, etat: Arc<Etat>) {
    let mut flux = BufReader::new(socket);
    let mut ligne = String::new();
    let mut premiere = String::new();
    let mut entetes = Vec::new();
    loop {
        ligne.clear();
        match tokio::time::timeout(Duration::from_secs(5), flux.read_line(&mut ligne)).await {
            Ok(Ok(n)) if n > 0 => {}
            _ => return,
        }
        let l = ligne.trim_end();
        if premiere.is_empty() {
            premiere = l.to_string();
            continue;
        }
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            entetes.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let mut req = Requete { chemin: premiere.split_whitespace().nth(1).unwrap_or("").to_string(), entetes, corps: Vec::new() };
    let longueur: usize = req.entete("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if longueur > TAILLE_MAX_FICHIER {
        return;
    }
    if req.entete("expect").is_some_and(|v| v.eq_ignore_ascii_case("100-continue"))
        && flux.get_mut().write_all(b"HTTP/1.1 100 Continue\r\n\r\n").await.is_err()
    {
        return;
    }
    req.corps = vec![0u8; longueur];
    if flux.read_exact(&mut req.corps).await.is_err() {
        return;
    }
    let (statut, reponse) = traiter_http(&req, &etat);
    let texte = reponse.to_string();
    let message = format!(
        "HTTP/1.1 {statut}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{texte}",
        texte.len()
    );
    let _ = flux.get_mut().write_all(message.as_bytes()).await;
}

fn succes() -> Value {
    json!({"code": 0, "message": "Success"})
}

/// Refus synthétique (codes et messages non relevés sur l'imprimante réelle).
fn refus(message: &str) -> Value {
    json!({"code": 2, "message": message})
}

/// Nom du fichier d'un corps multipart (`filename="…"`).
fn nom_multipart(corps: &[u8]) -> Option<String> {
    let entete = &corps[..corps.len().min(4096)];
    let texte = String::from_utf8_lossy(entete);
    let debut = texte.find("filename=\"")? + 10;
    let fin = texte[debut..].find('"')? + debut;
    Some(texte[debut..fin].to_string()).filter(|n| !n.is_empty())
}

fn traiter_http(req: &Requete, etat: &Etat) -> (&'static str, Value) {
    let c = &etat.config;
    let json_req: Value = serde_json::from_slice(&req.corps).unwrap_or(Value::Null);
    // /uploadGcode porte les identifiants dans les en-têtes, les autres dans le corps JSON.
    let (sn, code) = if req.chemin == "/uploadGcode" {
        (req.entete("serialNumber").map(String::from), req.entete("checkCode").map(String::from))
    } else {
        (json_req["serialNumber"].as_str().map(String::from), json_req["checkCode"].as_str().map(String::from))
    };
    let autorise = sn.as_deref() == Some(c.numero_serie.as_str()) && code.as_deref() == Some(c.code_acces.as_str());
    let connu = matches!(
        req.chemin.as_str(),
        "/checkCode" | "/detail" | "/product" | "/control" | "/printGcode" | "/uploadGcode" | "/gcodeList" | "/gcodeThumb"
    );
    if connu && !autorise {
        return ("200 OK", json!({"code": 1, "message": "Access code is different"}));
    }
    match req.chemin.as_str() {
        "/checkCode" => ("200 OK", succes()),
        "/product" => ("200 OK", serde_json::from_str(modele::PRODUIT).expect("donnée valide")),
        "/detail" => {
            let mut v = modele::detail(&etat.instantane());
            let allume = etat.pilotage.lock().expect("pilotage").eclairage;
            v["detail"]["lightStatus"] = json!(if allume { "open" } else { "close" });
            ("200 OK", v)
        }
        "/gcodeList" => {
            let mut l = etat.pilotage.lock().expect("pilotage").fichiers.clone();
            l.reverse();
            ("200 OK", json!({"code": 0, "message": "Success", "gcodeList": l}))
        }
        "/gcodeThumb" => {
            use base64::Engine;
            let nom = json_req["fileName"].as_str().unwrap_or("");
            if etat.pilotage.lock().expect("pilotage").fichiers.iter().any(|f| f == nom) {
                let image = base64::engine::general_purpose::STANDARD.encode(modele::MINIATURE_PNG);
                ("200 OK", json!({"code": 0, "message": "Success", "imageData": image}))
            } else {
                ("200 OK", refus("File not exist"))
            }
        }
        "/control" => {
            let cmd = json_req["payload"]["cmd"].as_str().unwrap_or("").to_string();
            let args = &json_req["payload"]["args"];
            etat.noter(format!("{cmd} {args}"));
            let t = etat.temps();
            let actif = etat.instantane().statut;
            let mut p = etat.pilotage.lock().expect("pilotage");
            match (cmd.as_str(), args["action"].as_str()) {
                ("lightControl_cmd", _) => p.eclairage = args["status"] == "open",
                ("jobCtl_cmd", Some("pause")) if actif == "printing" => {
                    if let Some(tr) = p.travail.as_mut() {
                        tr.pause_depuis = Some(t);
                    }
                }
                ("jobCtl_cmd", Some("continue")) if actif == "pause" || actif == "pausing" => {
                    if let Some(tr) = p.travail.as_mut()
                        && tr.pause_depuis.is_some()
                    {
                        tr.reprise_fin = Some(t + REPRISE_S);
                    }
                }
                ("jobCtl_cmd", Some("cancel")) if matches!(actif, "printing" | "pause" | "pausing" | "heating") => {
                    if let Some(tr) = p.travail.as_mut() {
                        tr.annule_a = Some(t);
                    }
                }
                ("stateCtrl_cmd", Some("setClearPlatform")) if matches!(actif, "completed" | "cancel") => {
                    p.travail = None;
                    p.fin_validee = true;
                }
                ("stateCtrl_cmd", Some("setClearPlatform")) => {}
                ("jobCtl_cmd", Some("pause" | "continue" | "cancel")) => {
                    // Comme la machine réelle (selon ff-5mp-api-ts) : réponse positive même sans effet.
                }
                _ => return ("200 OK", refus("Unknown command")),
            }
            ("200 OK", succes())
        }
        "/printGcode" => {
            let fichier = json_req["fileName"].as_str().unwrap_or("").to_string();
            let nivellement = json_req["levelingBeforePrint"].as_bool().unwrap_or(false);
            etat.noter(format!("printGcode {fichier} nivellement={nivellement}"));
            match etat.lancer(&fichier, nivellement) {
                Ok(()) => ("200 OK", succes()),
                Err(m) => ("200 OK", refus(m)),
            }
        }
        "/uploadGcode" => {
            let Some(nom) = nom_multipart(&req.corps) else { return ("200 OK", refus("No file")) };
            let imprimer = req.entete("printNow") == Some("true");
            let nivellement = req.entete("levelingBeforePrint") == Some("true");
            etat.noter(format!("uploadGcode {nom} taille={} printNow={imprimer} nivellement={nivellement}", req.entete("fileSize").unwrap_or("?")));
            {
                let mut p = etat.pilotage.lock().expect("pilotage");
                p.fichiers.retain(|f| f != &nom);
                p.fichiers.push(nom.clone());
            }
            if imprimer && let Err(m) = etat.lancer(&nom, nivellement) {
                return ("200 OK", refus(m));
            }
            ("200 OK", succes())
        }
        _ => ("404 Not Found", json!({"code": -1, "message": "non simulé"})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use takumi_printer::Erreur;
    use takumi_printer::flashforge::ClientTcp;
    use takumi_printer::flashforge::reponses::EtatMachine;

    async fn simulateur(scenario: Scenario, vitesse: f64) -> Simulateur {
        let config = Configuration { scenario, vitesse, ..Default::default() };
        let local: SocketAddr = "127.0.0.1:0".parse().unwrap();
        Simulateur::demarrer(config, local, local).await.unwrap()
    }

    async fn client(s: &Simulateur, delai_ms: u64) -> ClientTcp {
        ClientTcp::connecter("127.0.0.1", s.adresse_tcp.port(), Duration::from_millis(delai_ms))
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn client_tcp_sur_simulateur_au_repos() {
        let s = simulateur(Scenario::Repos, 1.0).await;
        let c = client(&s, 2000).await;
        assert_eq!(c.identification().await.unwrap().firmware.as_deref(), Some("v5.2.1"));
        assert_eq!(c.etat().await.unwrap().etat_machine, Some(EtatMachine::Prete));
        assert_eq!(c.temperatures().await.unwrap().plateau.unwrap().actuelle, 21.4);
    }

    #[tokio::test]
    async fn impression_acceleree() {
        // 1 s réelle ≈ 1000 s simulées : chauffe terminée, impression en cours.
        let s = simulateur(Scenario::Impression, 1000.0).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let c = client(&s, 2000).await;
        let e = c.etat().await.unwrap();
        assert_eq!(e.etat_machine, Some(EtatMachine::ImpressionEnCours));
        assert_eq!(e.fichier_courant.as_deref(), Some("cube-simulation.gcode.3mf"));
        assert!(c.temperatures().await.unwrap().extrudeuses[0].1.actuelle > 200.0);
        assert!(c.progression().await.unwrap().couche.unwrap().0 > 0);
    }

    #[tokio::test]
    async fn coupure_incomplete_et_muette() {
        let s = simulateur(Scenario::Coupure, 1.0).await;
        let c = client(&s, 2000).await;
        for _ in 0..3 {
            c.temperatures().await.unwrap();
        }
        assert!(matches!(c.temperatures().await, Err(Erreur::ConnexionFermee)));

        let s = simulateur(Scenario::Incomplete, 1.0).await;
        let c = client(&s, 300).await;
        assert!(matches!(c.etat().await, Err(Erreur::DelaiDepasse(_))));

        let s = simulateur(Scenario::Muette, 1.0).await;
        let c = client(&s, 300).await;
        assert!(matches!(c.identification().await, Err(Erreur::DelaiDepasse(_))));
    }

    async fn post(adresse: SocketAddr, chemin: &str, corps: &str) -> String {
        let mut s = TcpStream::connect(adresse).await.unwrap();
        let req = format!(
            "POST {chemin} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{corps}",
            corps.len()
        );
        s.write_all(req.as_bytes()).await.unwrap();
        let mut r = String::new();
        s.read_to_string(&mut r).await.unwrap();
        r.split_once("\r\n\r\n").unwrap().1.to_string()
    }

    #[tokio::test]
    async fn http_authentification_et_detail() {
        let s = simulateur(Scenario::Erreur, 1.0).await;
        let refus = post(s.adresse_http, "/detail", r#"{"serialNumber":"SNADV50000001","checkCode":"faux"}"#).await;
        assert!(refus.contains("Access code is different"));
        let ok = post(s.adresse_http, "/detail", r#"{"serialNumber":"SNADV50000001","checkCode":"0000abcd"}"#).await;
        let v: Value = serde_json::from_str(&ok).unwrap();
        assert_eq!(v["code"], 0);
        assert_eq!(v["detail"]["status"], "error");
        assert_eq!(v["detail"]["errorCode"], "SIMULATION");
        assert_eq!(v["detail"]["nozzleModel"], "0.4mm");
    }

    fn client_http(s: &Simulateur) -> takumi_printer::flashforge::ClientHttp {
        use takumi_printer::flashforge::{ClientHttp, Identifiants};
        let id = Identifiants { numero_serie: "SNADV50000001".into(), code_acces: "0000abcd".into() };
        ClientHttp::nouveau("127.0.0.1", s.adresse_http.port(), id, Duration::from_secs(2)).unwrap()
    }

    async fn statut(c: &takumi_printer::flashforge::ClientHttp) -> String {
        c.detail().await.unwrap().status.unwrap_or_default()
    }

    #[tokio::test]
    async fn pilotage_complet_par_le_client_http() {
        use takumi_printer::modele::{Action, OptionsEnvoi};
        // 100× : pausing dure 20 ms, l'annulation 50 ms.
        let s = simulateur(Scenario::Repos, 100.0).await;
        let c = client_http(&s);

        // Fichiers et miniatures (lecture).
        let fichiers = c.fichiers().await.unwrap();
        assert_eq!(fichiers[0], "cube-simulation.gcode.3mf");
        assert!(c.miniature(&fichiers[0]).await.unwrap().unwrap().starts_with(b"\x89PNG"));
        assert_eq!(c.miniature("absent.gcode").await.unwrap(), None);

        // Envoi sans impression.
        c.envoyer("piece.gcode.3mf", b"G28\n".to_vec(), OptionsEnvoi::default(), Duration::from_secs(5)).await.unwrap();
        assert_eq!(c.fichiers().await.unwrap()[0], "piece.gcode.3mf");
        assert_eq!(statut(&c).await, "ready");

        // Éclairage.
        c.executer(&Action::Eclairage(false)).await.unwrap();
        assert_eq!(c.detail().await.unwrap().light_status.as_deref(), Some("close"));

        // Impression, pause, reprise, annulation.
        c.executer(&Action::Imprimer { fichier: "piece.gcode.3mf".into(), nivellement: true }).await.unwrap();
        assert_eq!(statut(&c).await, "printing");
        let occupe = c.executer(&Action::Imprimer { fichier: "piece.gcode.3mf".into(), nivellement: false }).await;
        assert!(matches!(occupe, Err(Erreur::Refus { .. })), "{occupe:?}");
        // Avec nivellement, la préparation dure 270 s simulées : on attend la première couche.
        tokio::time::sleep(Duration::from_millis(2800)).await;
        assert!(c.detail().await.unwrap().print_progress.unwrap() > 0.0);
        c.executer(&Action::Pause).await.unwrap();
        assert_eq!(statut(&c).await, "pausing");
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert_eq!(statut(&c).await, "pause");
        assert_eq!(c.detail().await.unwrap().right_target_temp, Some(0.0), "chauffe de la buse coupée");
        let p1 = c.detail().await.unwrap().print_progress.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(c.detail().await.unwrap().print_progress.unwrap(), p1, "la progression est figée en pause");
        c.executer(&Action::Reprise).await.unwrap();
        assert_eq!(statut(&c).await, "heating");
        tokio::time::sleep(Duration::from_millis(250)).await; // 20 s simulées de réchauffage
        assert_eq!(statut(&c).await, "printing");
        assert!(c.detail().await.unwrap().print_progress.unwrap() >= p1);
        c.executer(&Action::Annulation).await.unwrap();
        assert_eq!(statut(&c).await, "cancel");
        tokio::time::sleep(Duration::from_millis(120)).await;
        assert_eq!(statut(&c).await, "ready");

        let j = s.journal();
        assert!(j[0].starts_with("uploadGcode piece.gcode.3mf taille=4 printNow=false"), "{j:?}");
        assert!(j.iter().any(|l| l.starts_with("printGcode piece.gcode.3mf nivellement=true")));
        assert!(j.iter().any(|l| l.contains("\"action\":\"cancel\"")));
    }

    #[tokio::test]
    async fn envoi_avec_impression_immediate_et_code_refuse() {
        use takumi_printer::flashforge::{ClientHttp, Identifiants};
        use takumi_printer::modele::{Action, OptionsEnvoi};
        let s = simulateur(Scenario::Repos, 1.0).await;
        let c = client_http(&s);
        let o = OptionsEnvoi { imprimer: true, nivellement: false };
        c.envoyer("direct.gcode", b"G1\n".to_vec(), o, Duration::from_secs(5)).await.unwrap();
        assert_eq!(statut(&c).await, "printing");

        let faux = Identifiants { numero_serie: "SNADV50000001".into(), code_acces: "mauvais0".into() };
        let c = ClientHttp::nouveau("127.0.0.1", s.adresse_http.port(), faux, Duration::from_secs(2)).unwrap();
        assert!(matches!(c.executer(&Action::Pause).await, Err(Erreur::CodeAccesRefuse)));
        assert!(matches!(c.envoyer("x.gcode", vec![1], o, Duration::from_secs(5)).await, Err(Erreur::CodeAccesRefuse)));
        assert_eq!(s.journal().len(), 1, "une commande refusée n'est pas exécutée");
    }

}
