/// Erreurs du cœur de Takumi.
#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    #[error(transparent)]
    Imprimante(#[from] takumi_printer::Erreur),

    #[error("fichier {chemin} : {source}")]
    Fichier {
        chemin: String,
        #[source]
        source: std::io::Error,
    },

    #[error("configuration illisible ({chemin}) : {message}")]
    Configuration { chemin: String, message: String },

    #[error("base de données : {0}")]
    Base(#[from] rusqlite::Error),

    #[error("dossier personnel introuvable (variable HOME absente)")]
    DossierPersonnel,
}

pub type Resultat<T> = Result<T, Erreur>;
