import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import org.takumi

Item {
    id: page
    property var jumeau: ({})
    property var ouverture: ({ en_cours: false, erreur: null })

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Theme.marge
        spacing: Theme.espace

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 4
                Layout.fillWidth: true
                RowLayout {
                    spacing: 8
                    Text { text: "Vue 3D"; color: Theme.texte; font.pixelSize: Theme.tailleTitre; font.weight: Font.DemiBold }
                    AideBouton { cle: "jumeau" }
                }
                Text {
                    text: page.jumeau.message || ""
                    color: Theme.texteDoux
                    font.pixelSize: Theme.tailleTexte
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }
            Bouton {
                texte: page.ouverture.en_cours ? "Analyse…" : "Ouvrir un fichier…"
                actif: !page.ouverture.en_cours
                infobulle: "Ouvrir un G-code ou un 3MF découpé depuis l'ordinateur"
                onClique: dialogue.open()
            }
            Bouton {
                texte: "Fermer"
                visible: page.jumeau.source === "ouvert"
                infobulle: "Fermer ce fichier ; la vue suivra de nouveau les impressions envoyées par Takumi"
                onClique: Takumi.fermerJumeau()
            }
        }

        Alerte {
            Layout.fillWidth: true
            visible: !!page.ouverture.erreur
            alerte: ({ niveau: "erreur", titre: "Fichier non affiché", texte: page.ouverture.erreur || "", aide: null })
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: Theme.rayon
            color: Theme.surfaceAlt
            border.color: Theme.bordure
            clip: true

            VueJumeau {
                id: scene
                anchors.fill: parent
                anchors.margins: 1
                jumeau: page.jumeau
            }

            // Légende (seulement quand la vue suit une impression)
            Rectangle {
                visible: ["preparation", "impression", "pause"].indexOf(page.jumeau.phase) >= 0
                anchors.left: parent.left
                anchors.bottom: parent.bottom
                anchors.margins: 12
                radius: Theme.rayonPetit
                color: Theme.surface
                border.color: Theme.bordure
                implicitWidth: legende.implicitWidth + 20
                implicitHeight: legende.implicitHeight + 16
                ColumnLayout {
                    id: legende
                    anchors.centerIn: parent
                    spacing: 4
                    Repeater {
                        model: [
                            { couleur: "#D9772B", texte: "Imprimé" },
                            { couleur: "#FFC24D", texte: "Couche en cours" },
                            { couleur: "#9AA3AD", texte: "Reste à imprimer" },
                            { couleur: Theme.indigo, texte: "Buse" }
                        ]
                        RowLayout {
                            required property var modelData
                            spacing: 6
                            Rectangle { width: 12; height: 12; radius: 3; color: modelData.couleur }
                            Text { text: modelData.texte; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit }
                        }
                    }
                }
            }

            // Résumé
            Rectangle {
                visible: page.jumeau.phase !== "aucun"
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 12
                radius: Theme.rayonPetit
                color: Theme.surface
                border.color: Theme.bordure
                implicitWidth: Math.min(resume.implicitWidth + 20, parent.width / 2)
                implicitHeight: resume.implicitHeight + 16
                ColumnLayout {
                    id: resume
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 2
                    Text {
                        text: page.jumeau.fichier || ""
                        color: Theme.texte
                        font.pixelSize: Theme.taillePetit + 1
                        font.weight: Font.DemiBold
                        elide: Text.ElideMiddle
                        Layout.fillWidth: true
                    }
                    Text {
                        text: (page.jumeau.couche ? "Couche " + page.jumeau.couche + " / " : "") + (page.jumeau.couches || 0) + " couches"
                            + (page.jumeau.max ? " · " + page.jumeau.max[2].toFixed(1).replace(".", ",") + " mm de haut" : "")
                        color: Theme.texteDoux
                        font.pixelSize: Theme.taillePetit
                    }
                    Text {
                        text: page.jumeau.source === "ouvert" ? "Fichier ouvert depuis l'ordinateur" : "Copie conservée lors de l'envoi"
                        color: Theme.texteDiscret
                        font.pixelSize: Theme.taillePetit
                    }
                    Text {
                        visible: !!page.jumeau.simplifie
                        text: "Fichier très détaillé : remplissage intérieur non dessiné"
                        color: Theme.attention
                        font.pixelSize: Theme.taillePetit
                    }
                }
            }

            Text {
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.margins: 12
                text: "Faire glisser pour tourner · molette pour zoomer"
                color: Theme.texteDiscret
                font.pixelSize: Theme.taillePetit
            }
        }
    }

    FileDialog {
        id: dialogue
        title: "Ouvrir un fichier découpé"
        nameFilters: ["Fichiers découpés (*.gcode *.gx *.g *.3mf)", "Tous les fichiers (*)"]
        onAccepted: Takumi.ouvrirJumeau(selectedFile.toString())
    }
}
