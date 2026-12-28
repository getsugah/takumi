//! Découverte des imprimantes Flashforge par UDP.
//!
//! Un datagramme **vide** envoyé en diffusion sur le port 48899, ou en multidiffusion vers
//! `225.0.0.9:19000`, déclenche une réponse de 320 octets (validé sur Adventurer 5M, firmware
//! v5.2.1). Disposition (entiers gros-boutistes) :
//!
//! | Décalage | Taille | Contenu                                   | Statut                |
//! |----------|--------|-------------------------------------------|-----------------------|
//! | 0x00     | 0x84   | nom (UTF-8, terminé par NUL)              | validé                |
//! | 0x84     | 2      | port de commande (8899)                   | validé                |
//! | 0x86     | 2      | identifiant fabricant (0x2B71)            | valeur observée       |
//! | 0x88     | 2      | identifiant produit (0x0023)              | valeur observée       |
//! | 0x8A     | 2      | code d'état (0 au repos)                  | signification à établir |
//! | 0x8C     | 2      | type de produit (0x5A02)                  | valeur observée       |
//! | 0x8E     | 2      | port d'événements / HTTP (8898)           | validé                |
//! | 0x92     | 128    | numéro de série (terminé par NUL)         | validé                |
//! | 0x118    | ≤ 32   | version du firmware (« 5.2.1 »)           | observé, absent d'ff-api |

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::time::{Instant, timeout_at};

use crate::erreur::{Erreur, Resultat};

pub const PORT_DIFFUSION: u16 = 48899;
pub const PORT_MULTIDIFFUSION: u16 = 19000;
pub const ADRESSE_MULTIDIFFUSION: Ipv4Addr = Ipv4Addr::new(225, 0, 0, 9);
/// Taille minimale d'une réponse au format actuel (jusqu'à la fin du numéro de série).
pub const TAILLE_MIN: usize = 0x92 + 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImprimanteDecouverte {
    pub adresse: IpAddr,
    pub nom: String,
    pub port_commande: u16,
    pub port_evenements: u16,
    pub id_fabricant: u16,
    pub id_produit: u16,
    pub type_produit: u16,
    /// Valeur brute (0 observé au repos).
    pub code_etat: u16,
    pub numero_serie: String,
    pub firmware: Option<String>,
}

fn chaine(octets: &[u8]) -> String {
    let fin = octets.iter().position(|&o| o == 0).unwrap_or(octets.len());
    String::from_utf8_lossy(&octets[..fin]).trim().to_string()
}

fn mot(p: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([p[i], p[i + 1]])
}

/// Analyse une réponse de découverte reçue de `adresse`.
pub fn analyser(paquet: &[u8], adresse: IpAddr) -> Resultat<ImprimanteDecouverte> {
    if paquet.len() < TAILLE_MIN {
        return Err(Erreur::PaquetTropCourt(paquet.len()));
    }
    let firmware = paquet
        .get(0x118..paquet.len().min(0x118 + 32))
        .map(chaine)
        .filter(|f| !f.is_empty() && f.chars().all(|c| c.is_ascii_digit() || c == '.'));
    Ok(ImprimanteDecouverte {
        adresse,
        nom: chaine(&paquet[..0x84]),
        port_commande: mot(paquet, 0x84),
        id_fabricant: mot(paquet, 0x86),
        id_produit: mot(paquet, 0x88),
        code_etat: mot(paquet, 0x8A),
        type_produit: mot(paquet, 0x8C),
        port_evenements: mot(paquet, 0x8E),
        numero_serie: chaine(&paquet[0x92..0x92 + 128]),
        firmware,
    })
}

/// Cherche les imprimantes pendant `duree`. `diffusions` complète la diffusion générale
/// (255.255.255.255) par les adresses de diffusion des réseaux locaux, par exemple 192.168.1.255.
/// Une imprimante qui répond plusieurs fois (diffusion et multidiffusion) n'apparaît qu'une fois.
pub async fn decouvrir(duree: Duration, diffusions: &[Ipv4Addr]) -> Resultat<Vec<ImprimanteDecouverte>> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
    socket.set_broadcast(true)?;
    let mut cibles: Vec<SocketAddr> = vec![
        (Ipv4Addr::BROADCAST, PORT_DIFFUSION).into(),
        (ADRESSE_MULTIDIFFUSION, PORT_MULTIDIFFUSION).into(),
    ];
    cibles.extend(diffusions.iter().map(|a| SocketAddr::from((*a, PORT_DIFFUSION))));
    for cible in &cibles {
        // Une route absente vers une cible ne doit pas empêcher les autres envois.
        let _ = socket.send_to(&[], cible).await;
    }

    let fin = Instant::now() + duree;
    let mut trouvees: BTreeMap<String, ImprimanteDecouverte> = BTreeMap::new();
    let mut tampon = [0u8; 2048];
    while let Ok(recu) = timeout_at(fin, socket.recv_from(&mut tampon)).await {
        let (n, source) = recu?;
        if let Ok(imprimante) = analyser(&tampon[..n], source.ip()) {
            let cle = if imprimante.numero_serie.is_empty() {
                source.ip().to_string()
            } else {
                imprimante.numero_serie.clone()
            };
            trouvees.entry(cle).or_insert(imprimante);
        }
    }
    Ok(trouvees.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyse_paquet_reel() {
        let paquet = include_bytes!("../../tests/donnees/decouverte.bin");
        assert_eq!(paquet.len(), 320);
        let i = analyser(paquet, "192.168.1.79".parse().unwrap()).unwrap();
        assert_eq!(i.nom, "SNADV50000001");
        assert_eq!(i.numero_serie, "SNADV50000001");
        assert_eq!(i.port_commande, 8899);
        assert_eq!(i.port_evenements, 8898);
        assert_eq!(i.id_fabricant, 0x2B71);
        assert_eq!(i.id_produit, 0x0023);
        assert_eq!(i.type_produit, 0x5A02);
        assert_eq!(i.code_etat, 0);
        assert_eq!(i.firmware.as_deref(), Some("5.2.1"));
    }

    #[test]
    fn rejette_paquet_court() {
        let r = analyser(&[0u8; 100], "10.0.0.1".parse().unwrap());
        assert!(matches!(r, Err(Erreur::PaquetTropCourt(100))));
    }

    #[test]
    fn paquet_minimal_sans_firmware() {
        let mut p = vec![0u8; TAILLE_MIN];
        p[..4].copy_from_slice(b"Test");
        p[0x84..0x86].copy_from_slice(&8899u16.to_be_bytes());
        let i = analyser(&p, "10.0.0.1".parse().unwrap()).unwrap();
        assert_eq!(i.nom, "Test");
        assert_eq!(i.port_commande, 8899);
        assert_eq!(i.firmware, None);
    }
}
