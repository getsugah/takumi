use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() {
    let fichiers = [
        "qml/Main.qml",
        "qml/composants/AideBouton.qml",
        "qml/composants/Alerte.qml",
        "qml/composants/BadgeEtat.qml",
        "qml/composants/Bouton.qml",
        "qml/composants/Carte.qml",
        "qml/composants/DeplacementVue.qml",
        "qml/composants/DialogueConfirmation.qml",
        "qml/composants/ElementNavigation.qml",
        "qml/composants/GraphiqueTemperatures.qml",
        "qml/composants/Temperature.qml",
        "qml/composants/Valeur.qml",
        "qml/composants/VueJumeau.qml",
        "qml/composants/VuePlateau.qml",
        "qml/pages/AssistantAjout.qml",
        "qml/pages/PageAccueil.qml",
        "qml/pages/PageFilaments.qml",
        "qml/pages/PageHistorique.qml",
        "qml/pages/PageImprimante.qml",
        "qml/pages/PageJumeau.qml",
        "qml/pages/PageParametres.qml",
        "qml/pages/PagePreparer.qml",
    ];
    for f in fichiers.iter().chain(["qml/Theme.qml"].iter()) {
        println!("cargo:rerun-if-changed={f}");
    }
    let module = QmlModule::new("org.takumi")
        .qml_file(QmlFile::from("qml/Theme.qml").singleton(true))
        .qml_files(fichiers);
    CxxQtBuilder::new_qml_module(module)
        .qt_module("Quick")
        .qt_module("QuickControls2")
        .qt_module("Quick3D")
        .files(["src/pont.rs"])
        .cpp_files(["src/geometrie_trajets.h", "src/geometrie_trajets.cpp"])
        .build();
    // Quick 3D est demandé avant la bibliothèque C++ générée qui l'utilise : avec
    // `--as-needed` (Fedora), il serait écarté. Redemandé ici, après elle.
    println!("cargo:rustc-link-lib=dylib=Qt6Quick3D");
}
