import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Window
import org.takumi

ApplicationWindow {
    id: fenetre
    width: 1240
    height: 820
    minimumWidth: 900
    minimumHeight: 600
    visible: true
    title: "Takumi"
    color: Theme.fond

    // Modèle de présentation calculé par le cœur (voir takumi_core::presentation).
    readonly property var tableau: JSON.parse(Takumi.tableau)
    readonly property var historique: JSON.parse(Takumi.historique)
    property int page: 0

    readonly property var sections: [
        { texte: "Accueil", symbole: "⌂", disponible: true },
        { texte: "Préparer", symbole: "◇", disponible: true },
        { texte: "Imprimante", symbole: "▣", disponible: true },
        { texte: "Vue 3D", symbole: "◉", disponible: true },
        { texte: "Filaments", symbole: "◎", disponible: true },
        { texte: "Historique", symbole: "≡", disponible: true },
        { texte: "Paramètres", symbole: "⚙", disponible: true }
    ]

    function allerA(nom) {
        for (var i = 0; i < sections.length; i++) if (sections[i].texte === nom) page = i
    }

    Binding { target: Theme; property: "choix"; value: Takumi.theme }

    Component.onCompleted: Takumi.demarrer()

    // Palette des contrôles Qt standard (SpinBox, champs, infobulles) accordée au thème.
    palette.window: Theme.fond
    palette.windowText: Theme.texte
    palette.base: Theme.surface
    palette.alternateBase: Theme.surfaceAlt
    palette.text: Theme.texte
    palette.button: Theme.surfaceAlt
    palette.buttonText: Theme.texte
    palette.mid: Theme.bordure
    palette.highlight: Theme.indigo
    palette.highlightedText: "#FFFFFF"
    palette.toolTipBase: Theme.surface
    palette.toolTipText: Theme.texte
    palette.placeholderText: Theme.texteDiscret

    Rectangle {
        id: contenuPrincipal
        anchors.fill: parent
        color: Theme.fond

    RowLayout {
        anchors.fill: parent
        spacing: 0

        // Barre latérale
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 220
            color: Theme.barreLaterale

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 16
                spacing: 4

                RowLayout {
                    Layout.bottomMargin: 20
                    Layout.topMargin: 6
                    Layout.leftMargin: 6
                    spacing: 10
                    Rectangle {
                        width: 36; height: 36; radius: 9
                        color: Theme.accent
                        Text { anchors.centerIn: parent; text: "匠"; color: "#FFFFFF"; font.pixelSize: 20 }
                    }
                    ColumnLayout {
                        spacing: 0
                        Text { text: "Takumi"; color: Theme.texte; font.pixelSize: 18; font.weight: Font.DemiBold }
                        Text { text: "Impression 3D"; color: Theme.texteDoux; font.pixelSize: 11 }
                    }
                }

                Repeater {
                    model: fenetre.sections
                    delegate: ElementNavigation {
                        required property var modelData
                        required property int index
                        texte: modelData.texte
                        symbole: modelData.symbole
                        disponible: modelData.disponible
                        selectionne: fenetre.page === index
                        onChoisi: fenetre.page = index
                    }
                }

                Item { Layout.fillHeight: true }

                // Résumé de l'imprimante
                Rectangle {
                    Layout.fillWidth: true
                    visible: fenetre.tableau.imprimante.configuree
                    implicitHeight: resume.implicitHeight + 20
                    radius: Theme.rayonPetit
                    color: Theme.surface
                    border.color: Theme.bordure
                    ColumnLayout {
                        id: resume
                        anchors.fill: parent
                        anchors.margins: 10
                        spacing: 4
                        Text {
                            text: fenetre.tableau.imprimante.nom || ""
                            color: Theme.texte
                            font.pixelSize: Theme.taillePetit + 1
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        BadgeEtat {
                            // Libellé court : la barre latérale est étroite.
                            texte: (fenetre.tableau.statut && fenetre.tableau.connexion.code === "connectee"
                                ? fenetre.tableau.statut.libelle : fenetre.tableau.connexion.libelle).split(" (")[0]
                            ton: fenetre.tableau.connexion.code === "connectee"
                                ? (fenetre.tableau.erreur ? "erreur" : (fenetre.tableau.statut && fenetre.tableau.statut.travail ? "accent" : "succes"))
                                : (fenetre.tableau.connexion.code === "connexion" ? "neutre" : (fenetre.tableau.connexion.code === "code_refuse" ? "erreur" : "attention"))
                        }
                    }
                }
            }
        }

        // Contenu
        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: fenetre.page

            PageAccueil { tableau: fenetre.tableau; historique: fenetre.historique; onNaviguer: (nom) => fenetre.allerA(nom) }
            PagePreparer { tableau: fenetre.tableau; prep: JSON.parse(Takumi.preparation) }
            PageImprimante { tableau: fenetre.tableau }
            PageJumeau { jumeau: JSON.parse(Takumi.jumeau); ouverture: JSON.parse(Takumi.jumeauOuverture) }
            PageFilaments { inventaire: JSON.parse(Takumi.filaments); prep: JSON.parse(Takumi.preparation) }
            PageHistorique { historique: fenetre.historique }
            PageParametres { tableau: fenetre.tableau }
        }
    }
    }

    // Erreur bloquante au démarrage
    Rectangle {
        anchors.fill: parent
        visible: Takumi.erreurDemarrage !== ""
        color: Theme.fond
        Text {
            anchors.centerIn: parent
            width: parent.width * 0.6
            text: Takumi.erreurDemarrage
            color: Theme.erreur
            wrapMode: Text.WordWrap
            font.pixelSize: Theme.tailleSousTitre
        }
    }

    // Mode capture (tests d'interface sous Weston sans écran) : TAKUMI_CAPTURE=<dossier>.
    Timer {
        id: minuterieCapture
        property int etape: 0
        readonly property var pages: [0, 1, 2, 3, 4, 5, 6]
        interval: 2500
        running: Takumi.capture !== ""
        repeat: true
        onTriggered: {
            var dossier = Takumi.capture
            if (etape >= pages.length * 2) { Qt.quit(); return }
            var sombre = etape >= pages.length
            Takumi.definirTheme(sombre ? "sombre" : "clair")
            var indice = pages[etape % pages.length]
            fenetre.page = indice
            var nom = dossier + "/" + (sombre ? "sombre" : "clair") + "-" + indice + "-" + fenetre.sections[indice].texte + ".png"
            etape++
            Qt.callLater(function () {
                contenuPrincipal.grabToImage(function (r) { r.saveToFile(nom) })
            })
        }
    }
}
