//! `takumi-cli` : outil de diagnostic en lecture seule (prototype).
//!
//! L'adresse de l'imprimante vient de `--ip` ou de la variable `TAKUMI_IMPRIMANTE`.

use std::net::Ipv4Addr;
use std::process::ExitCode;
use std::time::Duration;

use takumi_printer::flashforge::reponses::Temperature;
use takumi_printer::flashforge::{ClientTcp, CommandeLecture, PORT_TCP, decouvrir};

const AIDE: &str = "\
takumi-cli — diagnostic (lectures sans effet) et pilotage confirmé de l'imprimante

Utilisation :
  takumi-cli decouvrir [--duree S] [--diffusion 192.168.1.255]
  takumi-cli <commande> [--ip ADRESSE] [--port 8899] [--brut]
  takumi-cli surveiller [--ip ADRESSE] [--intervalle S]

Commandes :
  decouvrir    cherche les imprimantes du réseau local (UDP 48899 et 19000)
  info         modèle, firmware, numéro de série, volume (M115)
  temp         températures de la buse et du plateau (M105)
  etat         état de la machine (M119)
  position     position des axes (M114)
  progression  progression de l'impression (M27)
  tout         les cinq lectures ci-dessus
  surveiller   températures, état et progression à intervalle régulier (Ctrl+C pour arrêter)
  detail       état complet par l'API HTTP (code d'accès : variable TAKUMI_CODE_ACCES)
  fichiers     fichiers enregistrés sur l'imprimante (lecture seule)

Commandes qui agissent sur l'imprimante (option --confirme obligatoire ; conditions
préalables vérifiées, effet observé ; jamais pendant les tests automatisés) :
  eclairage oui|non
  pause | reprise | annuler | valider-fin (message de fin d'impression)
  imprimer FICHIER [--nivellement]        fichier déjà présent sur l'imprimante
  envoyer CHEMIN [--imprimer] [--nivellement]

Options :
  --ip ADRESSE     adresse de l'imprimante (sinon variable TAKUMI_IMPRIMANTE)
  --brut           affiche la réponse brute de l'imprimante
  --sn NUMERO      numéro de série (detail) ; sinon celui de l'imprimante enregistrée dans
                   Takumi à cette adresse, sinon lu par TCP (M115)
  --delai S        délai de réponse en secondes (défaut 5)
";

struct Options {
    commande: String,
    ip: Option<String>,
    port: u16,
    numero_serie: Option<String>,
    brut: bool,
    confirme: bool,
    nivellement: bool,
    imprimer: bool,
    argument: Option<String>,
    delai: Duration,
    duree: Duration,
    intervalle: Duration,
    diffusions: Vec<Ipv4Addr>,
}

fn secondes(v: &str) -> Result<Duration, String> {
    v.parse::<f64>()
        .ok()
        .filter(|s| *s > 0.0 && s.is_finite())
        .map(Duration::from_secs_f64)
        .ok_or_else(|| format!("durée invalide : {v}"))
}

fn lire_options() -> Result<Options, String> {
    let mut args = std::env::args().skip(1);
    let commande = args.next().ok_or("commande manquante")?;
    let mut o = Options {
        commande,
        ip: std::env::var("TAKUMI_IMPRIMANTE").ok().filter(|v| !v.is_empty()),
        port: PORT_TCP,
        numero_serie: None,
        confirme: false,
        nivellement: false,
        imprimer: false,
        argument: None,
        brut: false,
        delai: Duration::from_secs(5),
        duree: Duration::from_secs(3),
        intervalle: Duration::from_secs(5),
        diffusions: Vec::new(),
    };
    while let Some(a) = args.next() {
        let mut valeur = || args.next().ok_or(format!("valeur manquante après {a}"));
        match a.as_str() {
            "--ip" => o.ip = Some(valeur()?),
            "--port" => o.port = valeur()?.parse().map_err(|_| "port invalide")?,
            "--sn" => o.numero_serie = Some(valeur()?),
            "--brut" => o.brut = true,
            "--confirme" => o.confirme = true,
            "--nivellement" => o.nivellement = true,
            "--imprimer" => o.imprimer = true,
            "--delai" => o.delai = secondes(&valeur()?)?,
            "--duree" => o.duree = secondes(&valeur()?)?,
            "--intervalle" => o.intervalle = secondes(&valeur()?)?,
            "--diffusion" => o
                .diffusions
                .push(valeur()?.parse().map_err(|_| "adresse de diffusion invalide")?),
            autre if !autre.starts_with("--") && o.argument.is_none() => o.argument = Some(autre.to_string()),
            autre => return Err(format!("option inconnue : {autre}")),
        }
    }
    Ok(o)
}

fn temp(t: &Temperature) -> String {
    if t.consigne > 0.0 {
        format!("{:.1} °C (consigne {:.0} °C)", t.actuelle, t.consigne)
    } else {
        format!("{:.1} °C (pas de chauffe)", t.actuelle)
    }
}

fn paires(p: &[(String, String)]) -> String {
    p.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ")
}

async fn afficher(c: &ClientTcp, cmd: CommandeLecture, brut: bool) -> Result<(), String> {
    use takumi_printer::flashforge::reponses as r;
    let texte = c.envoyer(cmd).await.map_err(|e| e.to_string())?;
    if brut {
        print!("{texte}");
        return Ok(());
    }
    let e = |x: takumi_printer::Erreur| x.to_string();
    match cmd {
        CommandeLecture::Identification => {
            let i = r::identification(&texte).map_err(e)?;
            let o = |v: &Option<String>| v.clone().unwrap_or_else(|| "?".into());
            println!("Modèle         : {}", o(&i.type_machine));
            println!("Nom            : {}", o(&i.nom));
            println!("Firmware       : {}", o(&i.firmware));
            println!("Numéro de série: {}", o(&i.numero_serie));
            if let Some((x, y, z)) = i.volume_mm {
                println!("Volume         : {x} × {y} × {z} mm");
            }
            if let Some(n) = i.nombre_outils {
                println!("Extrudeuses    : {n}");
            }
            println!("Adresse MAC    : {}", o(&i.adresse_mac));
        }
        CommandeLecture::Temperatures => {
            let t = r::temperatures(&texte).map_err(e)?;
            for (n, m) in &t.extrudeuses {
                println!("Buse T{n}        : {}", temp(m));
            }
            if let Some(p) = &t.plateau {
                println!("Plateau        : {}", temp(p));
            }
        }
        CommandeLecture::Etat => {
            let s = r::etat(&texte).map_err(e)?;
            let etat = s.etat_machine.as_ref().map(|m| m.libelle().to_string());
            println!("État           : {}", etat.unwrap_or_else(|| "?".into()));
            println!("Déplacement    : {}", s.mode_deplacement.unwrap_or_else(|| "?".into()));
            if let Some(l) = s.eclairage {
                println!("Éclairage      : {}", if l { "allumé" } else { "éteint" });
            }
            println!("Fichier        : {}", s.fichier_courant.unwrap_or_else(|| "aucun".into()));
            println!("Butées (brut)  : {}", paires(&s.butees));
            println!("Indic. (brut)  : {}", paires(&s.indicateurs));
        }
        CommandeLecture::Position => {
            let p = r::position(&texte).map_err(e)?;
            let axes: Vec<String> = p.axes.iter().map(|(k, v)| format!("{k}={v:.3}")).collect();
            println!("Position       : {}", axes.join(" "));
        }
        CommandeLecture::Progression => {
            let p = r::progression(&texte).map_err(e)?;
            if let Some((a, b)) = p.sd {
                println!("Avancement SD  : {a}/{b} (valeurs brutes)");
            }
            if let Some((a, b)) = p.couche {
                println!("Couche         : {a}/{b}");
            }
        }
    }
    Ok(())
}

async fn executer(o: Options) -> Result<(), String> {
    if o.commande == "decouvrir" {
        let liste = decouvrir(o.duree, &o.diffusions).await.map_err(|e| e.to_string())?;
        if liste.is_empty() {
            println!("Aucune imprimante trouvée. Vérifiez qu'elle est allumée et sur le même réseau.");
        }
        for i in liste {
            println!(
                "{}  {}  série {}  firmware {}  ports {}/{}  produit 0x{:04X}",
                i.adresse,
                i.nom,
                i.numero_serie,
                i.firmware.as_deref().unwrap_or("?"),
                i.port_commande,
                i.port_evenements,
                i.id_produit
            );
        }
        return Ok(());
    }

    if o.commande == "detail" {
        return detail(&o).await;
    }
    if matches!(o.commande.as_str(), "fichiers" | "eclairage" | "pause" | "reprise" | "annuler" | "valider-fin" | "imprimer" | "envoyer") {
        return pilotage(&o).await;
    }

    let lectures: Vec<CommandeLecture> = match o.commande.as_str() {
        "info" => vec![CommandeLecture::Identification],
        "temp" => vec![CommandeLecture::Temperatures],
        "etat" => vec![CommandeLecture::Etat],
        "position" => vec![CommandeLecture::Position],
        "progression" => vec![CommandeLecture::Progression],
        "tout" => vec![
            CommandeLecture::Identification,
            CommandeLecture::Temperatures,
            CommandeLecture::Etat,
            CommandeLecture::Position,
            CommandeLecture::Progression,
        ],
        "surveiller" => vec![
            CommandeLecture::Temperatures,
            CommandeLecture::Etat,
            CommandeLecture::Progression,
        ],
        autre => return Err(format!("commande inconnue : {autre}")),
    };
    let ip = o
        .ip
        .as_deref()
        .ok_or("adresse de l'imprimante manquante : --ip ADRESSE ou TAKUMI_IMPRIMANTE")?;
    let client = ClientTcp::connecter(ip, o.port, o.delai)
        .await
        .map_err(|e| e.to_string())?;

    if o.commande != "surveiller" {
        for (n, cmd) in lectures.iter().enumerate() {
            if n > 0 {
                println!();
            }
            afficher(&client, *cmd, o.brut).await?;
        }
        return Ok(());
    }

    let mut horloge = tokio::time::interval(o.intervalle);
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => return Ok(()),
            _ = horloge.tick() => {
                println!("— {} —", client.adresse());
                for cmd in &lectures {
                    afficher(&client, *cmd, o.brut).await?;
                }
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let o = match lire_options() {
        Ok(o) => o,
        Err(e) => {
            if std::env::args().nth(1).is_some_and(|a| a == "--help" || a == "-h" || a == "aide") {
                print!("{AIDE}");
                return ExitCode::SUCCESS;
            }
            eprintln!("takumi-cli : {e}\n\n{AIDE}");
            return ExitCode::from(2);
        }
    };
    if matches!(o.commande.as_str(), "--help" | "-h" | "aide") {
        print!("{AIDE}");
        return ExitCode::SUCCESS;
    }
    match executer(o).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("takumi-cli : {e}");
            ExitCode::FAILURE
        }
    }
}

/// Commandes de pilotage et liste des fichiers, par le cœur (`takumi_core::pilotage`).
async fn pilotage(o: &Options) -> Result<(), String> {
    use takumi_core::pilotage::{Confirmation, Issue, Pilote};
    use takumi_core::surveillance::{EtatConnexion, Moniteur};
    use takumi_printer::flashforge::{ClientHttp, Connexion, Identifiants};
    use takumi_printer::modele::{Action, OptionsEnvoi};

    let ip = o.ip.as_deref().ok_or("adresse de l'imprimante manquante : --ip ADRESSE ou TAKUMI_IMPRIMANTE")?;
    let code = std::env::var("TAKUMI_CODE_ACCES")
        .ok()
        .filter(|c| !c.trim().is_empty())
        .ok_or("code d'accès manquant : variable TAKUMI_CODE_ACCES")?;
    let serie = numero_serie_connu(o, ip).ok_or("numéro de série inconnu : --sn NUMERO")?;
    let id = Identifiants { numero_serie: serie, code_acces: code.trim().into() };
    // TAKUMI_PORT_HTTP : essais contre le simulateur.
    let port_http = std::env::var("TAKUMI_PORT_HTTP").ok().and_then(|p| p.parse().ok()).unwrap_or(takumi_printer::flashforge::PORT_HTTP);
    let client = ClientHttp::nouveau(ip, port_http, id.clone(), o.delai).map_err(|e| e.to_string())?;
    if o.commande == "fichiers" {
        for f in client.fichiers().await.map_err(|e| e.to_string())? {
            let apercu = match client.miniature(&f).await {
                Ok(Some(png)) => format!("aperçu {} octets", png.len()),
                _ => "sans aperçu".into(),
            };
            println!("{f}  ({apercu})");
        }
        return Ok(());
    }
    let arg = o.argument.clone().unwrap_or_default();
    let action = match o.commande.as_str() {
        "eclairage" => Some(Action::Eclairage(match arg.as_str() {
            "oui" => true,
            "non" => false,
            _ => return Err("eclairage oui|non".into()),
        })),
        "pause" => Some(Action::Pause),
        "reprise" => Some(Action::Reprise),
        "annuler" => Some(Action::Annulation),
        "valider-fin" => Some(Action::ValiderFin),
        "imprimer" if !arg.is_empty() => Some(Action::Imprimer { fichier: arg.clone(), nivellement: o.nivellement }),
        "imprimer" => return Err("imprimer FICHIER".into()),
        _ => None, // envoyer
    };
    let libelle = match &action {
        Some(a) => a.libelle(),
        None if arg.is_empty() => return Err("envoyer CHEMIN".into()),
        None => {
            let nom = std::path::Path::new(&arg).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(arg.clone());
            format!("Envoyer « {nom} »{}", if o.imprimer { " et imprimer" } else { "" })
        }
    };
    if !o.confirme {
        return Err(format!("{libelle} : ajoutez --confirme pour confirmer cette action sur l'imprimante"));
    }
    let mut c = Connexion::nouvelle(ip, id);
    c.port_tcp = o.port;
    c.port_http = port_http;
    c.delai = o.delai;
    let mut m = Moniteur::demarrer(c, Default::default());
    tokio::time::timeout(Duration::from_secs(15), async {
        while m.vue.borrow().connexion != EtatConnexion::Connectee {
            let _ = m.vue.changed().await;
        }
    })
    .await
    .map_err(|_| "imprimante injoignable".to_string())?;
    let pilote = Pilote::nouveau(client, m.vue.clone(), m.reveil());
    let confirmation = Confirmation::par_l_utilisateur(format!("takumi-cli --confirme : {libelle}"));
    let issue = match action {
        Some(a) => pilote.executer(a, confirmation).await,
        None => {
            let options = OptionsEnvoi { imprimer: o.imprimer, nivellement: o.nivellement };
            pilote.envoyer(std::path::Path::new(&arg), options, confirmation).await
        }
    }
    .map_err(|e| format!("{libelle} : {e}"))?;
    match issue {
        Issue::Confirmee => println!("{libelle} : fait (effet observé)."),
        Issue::NonObservee => println!("{libelle} : commande acceptée, effet non observé dans le délai."),
    }
    Ok(())
}

/// Numéro de série sans interroger l'imprimante : option `--sn`, sinon imprimante enregistrée
/// dans la configuration de Takumi à cette adresse.
fn numero_serie_connu(o: &Options, ip: &str) -> Option<String> {
    if let Some(s) = &o.numero_serie {
        return Some(s.clone());
    }
    let emplacements = takumi_core::config::Emplacements::standard().ok()?;
    let config = takumi_core::config::Configuration::charger(&emplacements).ok()?;
    config.imprimantes.into_iter().find(|i| i.hote == ip).map(|i| i.numero_serie)
}

/// Commande `detail` : adaptateur complet (HTTP + TCP). Le code d'accès n'est jamais affiché.
async fn detail(o: &Options) -> Result<(), String> {
    use takumi_core::format;
    use takumi_printer::flashforge::{Adventurer5M, Connexion, Identifiants};

    let ip = o.ip.as_deref().ok_or("adresse de l'imprimante manquante : --ip ADRESSE ou TAKUMI_IMPRIMANTE")?;
    let code = std::env::var("TAKUMI_CODE_ACCES")
        .ok()
        .filter(|c| !c.trim().is_empty())
        .ok_or("code d'accès manquant : variable TAKUMI_CODE_ACCES (« Printer ID » de l'écran)")?;
    let serie = match numero_serie_connu(o, ip) {
        Some(s) => s,
        None => {
            // Imprimante inconnue : le numéro de série est lu par TCP (M115). Ce port peut ne pas
            // répondre pendant certaines opérations (nivellement) ; --sn évite cette lecture.
            let tcp = ClientTcp::connecter(ip, o.port, o.delai).await.map_err(|e| e.to_string())?;
            let s = tcp
                .identification()
                .await
                .map_err(|e| e.to_string())?
                .numero_serie
                .ok_or("numéro de série absent de la réponse M115")?;
            drop(tcp);
            s
        }
    };
    let mut c = Connexion::nouvelle(ip, Identifiants { numero_serie: serie, code_acces: code.trim().into() });
    c.port_tcp = o.port;
    c.delai = o.delai;
    let mut imp = Adventurer5M::nouvelle(c).map_err(|e| e.to_string())?;
    let (e, i) = imp.lire_etat().await.map_err(|e| e.to_string())?;
    let opt = |v: Option<String>| v.unwrap_or_else(|| "indisponible".into());
    println!("Modèle         : {}", opt(i.modele));
    println!("Firmware       : {}", opt(i.firmware));
    println!("Buse           : {}", opt(i.buse_mm.map(|b| format!("{b} mm"))));
    println!("État           : {}", opt(e.statut.as_ref().map(|s| s.libelle().to_string())));
    let t = |t: Option<takumi_printer::modele::Temperature>| {
        opt(t.map(|t| {
            if t.consigne > 0.0 {
                format!("{} (consigne {})", format::temperature(t.actuelle), format::temperature(t.consigne))
            } else {
                format!("{} (pas de chauffe)", format::temperature(t.actuelle))
            }
        }))
    };
    println!("Buse (temp.)   : {}", t(e.buse));
    println!("Plateau        : {}", t(e.plateau));
    if let Some(f) = &e.travail.fichier {
        println!("Fichier        : {f}");
    }
    if let Some(p) = e.travail.progression {
        println!("Progression    : {:.0} %", p * 100.0);
    }
    if let (Some(c), Some(n)) = (e.travail.couche, e.travail.couches_total) {
        println!("Couche         : {c}/{n}");
    }
    if let Some(s) = e.travail.temps_restant_s {
        println!("Temps restant  : {}", format::duree(s));
    }
    println!("Position       : {}", opt(e.position.map(|(x, y, z)| format!("X={x:.2} Y={y:.2} Z={z:.2}"))));
    println!("Éclairage      : {}", opt(e.eclairage.map(|l| if l { "allumé".into() } else { "éteint".into() })));
    println!("Erreur         : {}", e.code_erreur.unwrap_or_else(|| "aucune".into()));
    if o.brut {
        println!("\nChamps bruts :");
        for (k, v) in &e.brut {
            println!("  {k} = {v}");
        }
    }
    Ok(())
}
