//! Client du port TCP 8899 (protocole texte `~Mxxx`).
//!
//! Prototype en lecture seule : seules les commandes de [`CommandeLecture`] peuvent être envoyées.
//! Aucune session de contrôle (`~M601 S1`) n'est ouverte : les commandes de lecture ont été
//! validées sans elle.

use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::Mutex;
use tokio::time::timeout;

use super::reponses::{self, Etat, Identification, Position, Progression, Temperatures};
use crate::erreur::{Erreur, Resultat};

/// Port TCP du protocole texte Flashforge.
pub const PORT_TCP: u16 = 8899;

/// Taille maximale acceptée pour une réponse texte (protection contre un flux sans fin).
const TAILLE_MAX_REPONSE: usize = 64 * 1024;

/// Commandes autorisées par ce prototype. Toutes ont été testées sur l'Adventurer 5M
/// (firmware v5.2.1) et ne provoquent ni mouvement, ni chauffe, ni modification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandeLecture {
    /// `~M115` : modèle, firmware, numéro de série, volume.
    Identification,
    /// `~M105` : températures.
    Temperatures,
    /// `~M119` : état de la machine.
    Etat,
    /// `~M114` : position des axes.
    Position,
    /// `~M27` : progression de l'impression.
    Progression,
}

impl CommandeLecture {
    pub fn code(self) -> &'static str {
        match self {
            Self::Identification => "M115",
            Self::Temperatures => "M105",
            Self::Etat => "M119",
            Self::Position => "M114",
            Self::Progression => "M27",
        }
    }
}

struct Flux {
    lecture: BufReader<OwnedReadHalf>,
    ecriture: OwnedWriteHalf,
}

/// Connexion à une imprimante. Les commandes sont envoyées une par une (l'imprimante ne
/// numérote pas ses réponses).
pub struct ClientTcp {
    flux: Mutex<Flux>,
    delai: Duration,
    adresse: String,
}

impl ClientTcp {
    /// Se connecte à `hote:port`. `delai` s'applique à la connexion puis à chaque réponse.
    pub async fn connecter(hote: &str, port: u16, delai: Duration) -> Resultat<Self> {
        let adresse = format!("{hote}:{port}");
        let socket = timeout(delai, TcpStream::connect(&adresse))
            .await
            .map_err(|_| Erreur::DelaiDepasse(delai))?
            .map_err(|source| Erreur::Connexion {
                adresse: adresse.clone(),
                source,
            })?;
        socket.set_nodelay(true)?;
        let (lecture, ecriture) = socket.into_split();
        Ok(Self {
            flux: Mutex::new(Flux {
                lecture: BufReader::new(lecture),
                ecriture,
            }),
            delai,
            adresse,
        })
    }

    pub fn adresse(&self) -> &str {
        &self.adresse
    }

    /// Envoie une commande de lecture et renvoie la réponse brute (jusqu'à la ligne `ok`).
    pub async fn envoyer(&self, commande: CommandeLecture) -> Resultat<String> {
        let mut flux = self.flux.lock().await;
        let ligne = format!("~{}\r\n", commande.code());
        flux.ecriture.write_all(ligne.as_bytes()).await?;
        timeout(self.delai, lire_reponse(&mut flux.lecture, commande.code()))
            .await
            .map_err(|_| Erreur::DelaiDepasse(self.delai))?
    }

    pub async fn identification(&self) -> Resultat<Identification> {
        reponses::identification(&self.envoyer(CommandeLecture::Identification).await?)
    }

    pub async fn temperatures(&self) -> Resultat<Temperatures> {
        reponses::temperatures(&self.envoyer(CommandeLecture::Temperatures).await?)
    }

    pub async fn etat(&self) -> Resultat<Etat> {
        reponses::etat(&self.envoyer(CommandeLecture::Etat).await?)
    }

    pub async fn position(&self) -> Resultat<Position> {
        reponses::position(&self.envoyer(CommandeLecture::Position).await?)
    }

    pub async fn progression(&self) -> Resultat<Progression> {
        reponses::progression(&self.envoyer(CommandeLecture::Progression).await?)
    }
}

/// Lit les lignes jusqu'à `ok`. Les lignes précédant l'en-tête `CMD <code> Received.`
/// (restes d'une réponse antérieure) sont ignorées.
async fn lire_reponse(
    lecture: &mut BufReader<OwnedReadHalf>,
    code: &str,
) -> Resultat<String> {
    let entete = format!("CMD {code} Received.");
    let mut reponse = String::new();
    let mut tampon = Vec::new();
    let mut entete_vu = false;
    loop {
        tampon.clear();
        let n = lecture.read_until(b'\n', &mut tampon).await?;
        if n == 0 {
            return Err(Erreur::ConnexionFermee);
        }
        let ligne = String::from_utf8_lossy(&tampon);
        if !entete_vu {
            if ligne.trim() != entete {
                continue;
            }
            entete_vu = true;
        }
        reponse.push_str(&ligne);
        if reponse.len() > TAILLE_MAX_REPONSE {
            return Err(Erreur::ReponseTropLongue(code.to_string()));
        }
        if ligne.trim() == "ok" {
            return Ok(reponse);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    use tokio::net::TcpListener;

    /// Faux serveur : répond `reponse` à la première commande reçue et renvoie ce qu'il a lu.
    async fn serveur(reponse: &'static [u8]) -> (u16, tokio::task::JoinHandle<String>) {
        let ecoute = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = ecoute.local_addr().unwrap().port();
        let tache = tokio::spawn(async move {
            let (mut s, _) = ecoute.accept().await.unwrap();
            let mut recu = [0u8; 64];
            let n = s.read(&mut recu).await.unwrap();
            for morceau in reponse.chunks(7) {
                s.write_all(morceau).await.unwrap();
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            let recu = String::from_utf8_lossy(&recu[..n]).into_owned();
            // Garde la connexion ouverte : une fermeture ne doit pas masquer un délai dépassé.
            tokio::time::sleep(Duration::from_secs(1)).await;
            recu
        });
        (port, tache)
    }

    #[tokio::test]
    async fn lit_une_reponse_fragmentee() {
        let (port, tache) =
            serveur(b"CMD M105 Received.\r\nT0:22.5/0.0 T1:0.0/0.0 B:21.4/0.0\r\nok\r\n").await;
        let c = ClientTcp::connecter("127.0.0.1", port, Duration::from_secs(2)).await.unwrap();
        let t = c.temperatures().await.unwrap();
        assert_eq!(t.plateau.unwrap().actuelle, 21.4);
        assert_eq!(tache.await.unwrap(), "~M105\r\n");
    }

    #[tokio::test]
    async fn ignore_les_restes_avant_l_entete() {
        let (port, _t) = serveur(b"ok\r\nCMD M27 Received.\r\nSD printing byte 0/100\r\nLayer: 0/0\r\nok\r\n").await;
        let c = ClientTcp::connecter("127.0.0.1", port, Duration::from_secs(2)).await.unwrap();
        assert_eq!(c.progression().await.unwrap().couche, Some((0, 0)));
    }

    #[tokio::test]
    async fn delai_depasse_si_pas_de_ok() {
        let (port, _t) = serveur(b"CMD M119 Received.\r\nMachineStatus: READY\r\n").await;
        let c = ClientTcp::connecter("127.0.0.1", port, Duration::from_millis(300)).await.unwrap();
        assert!(matches!(c.etat().await, Err(Erreur::DelaiDepasse(_))));
    }
}
