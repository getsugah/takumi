use std::time::Duration;

/// Erreurs de communication avec une imprimante.
#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    #[error("connexion impossible à {adresse} : {source}")]
    Connexion {
        adresse: String,
        #[source]
        source: std::io::Error,
    },

    #[error("erreur réseau : {0}")]
    Reseau(#[from] std::io::Error),

    #[error("l'imprimante n'a pas répondu dans le délai imparti ({0:?})")]
    DelaiDepasse(Duration),

    #[error("l'imprimante a fermé la connexion avant la fin de la réponse")]
    ConnexionFermee,

    #[error("réponse inattendue à {commande} : {recu:?}")]
    ReponseInattendue { commande: String, recu: String },

    #[error("réponse trop longue à {0} (limite de sécurité dépassée)")]
    ReponseTropLongue(String),

    #[error("champ « {champ} » illisible dans la réponse : {ligne:?}")]
    Analyse { champ: &'static str, ligne: String },

    #[error("paquet de découverte trop court ({0} octets)")]
    PaquetTropCourt(usize),

    #[error("erreur HTTP : {0}")]
    Http(String),

    #[error("code d'accès refusé par l'imprimante (vérifiez le « Printer ID » affiché sur son écran)")]
    CodeAccesRefuse,

    #[error("l'imprimante a refusé la requête (code {code}) : {message}")]
    Refus { code: i64, message: String },

    #[error("réponse JSON illisible : {0}")]
    Json(String),
}

impl Erreur {
    /// Vrai si l'erreur tient au réseau ou à l'imprimante injoignable (reconnexion utile),
    /// faux si elle demande une action de l'utilisateur (code d'accès) ou révèle un défaut.
    pub fn est_transitoire(&self) -> bool {
        matches!(
            self,
            Erreur::Connexion { .. }
                | Erreur::Reseau(_)
                | Erreur::DelaiDepasse(_)
                | Erreur::ConnexionFermee
                | Erreur::Http(_)
        )
    }
}

impl From<reqwest::Error> for Erreur {
    fn from(e: reqwest::Error) -> Self {
        // Le texte de reqwest peut contenir l'URL ; il ne contient jamais le corps (code d'accès).
        let mut texte = e.to_string();
        if let Some(source) = std::error::Error::source(&e) {
            texte = format!("{texte} ({source})");
        }
        if e.is_timeout() {
            return Erreur::Http(format!("délai dépassé : {texte}"));
        }
        Erreur::Http(texte)
    }
}

pub type Resultat<T> = Result<T, Erreur>;
