//! `takumi-simulateur` : simulateur d'Adventurer 5M en lecture seule, pour le développement.

use std::net::SocketAddr;
use std::process::ExitCode;

use takumi_simulateur::{Configuration, Scenario, Simulateur};

const AIDE: &str = "\
takumi-simulateur — Adventurer 5M simulée (lecture seule)

Utilisation :
  takumi-simulateur [--scenario NOM] [--vitesse X] [--tcp ADRESSE] [--http ADRESSE]

Scénarios : repos (réponses réelles), impression, terminee, erreur, coupure, incomplete, muette
Défauts   : --scenario repos --vitesse 1 --tcp 127.0.0.1:18899 --http 127.0.0.1:18898
Code d'accès HTTP factice : 0000abcd (numéro de série SNADV50000001)
";

fn lire() -> Result<(Configuration, SocketAddr, SocketAddr), String> {
    let mut config = Configuration::default();
    let mut tcp: SocketAddr = "127.0.0.1:18899".parse().unwrap();
    let mut http: SocketAddr = "127.0.0.1:18898".parse().unwrap();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut v = || args.next().ok_or(format!("valeur manquante après {a}"));
        match a.as_str() {
            "--scenario" => {
                let n = v()?;
                config.scenario = Scenario::depuis_nom(&n).ok_or(format!("scénario inconnu : {n}"))?;
            }
            "--vitesse" => {
                config.vitesse = v()?
                    .parse::<f64>()
                    .ok()
                    .filter(|x| *x > 0.0 && x.is_finite())
                    .ok_or("vitesse invalide")?
            }
            "--tcp" => tcp = v()?.parse().map_err(|_| "adresse TCP invalide")?,
            "--http" => http = v()?.parse().map_err(|_| "adresse HTTP invalide")?,
            "--help" | "-h" => return Err(String::new()),
            autre => return Err(format!("option inconnue : {autre}")),
        }
    }
    Ok((config, tcp, http))
}

#[tokio::main]
async fn main() -> ExitCode {
    let (config, tcp, http) = match lire() {
        Ok(v) => v,
        Err(e) if e.is_empty() => {
            print!("{AIDE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("takumi-simulateur : {e}\n\n{AIDE}");
            return ExitCode::from(2);
        }
    };
    let scenario = config.scenario;
    let sim = match Simulateur::demarrer(config, tcp, http).await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("takumi-simulateur : démarrage impossible : {e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "Simulateur prêt — scénario {scenario:?} — TCP {} — HTTP {} (Ctrl+C pour arrêter)",
        sim.adresse_tcp, sim.adresse_http
    );
    let _ = tokio::signal::ctrl_c().await;
    ExitCode::SUCCESS
}
