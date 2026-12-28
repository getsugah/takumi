import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import org.takumi

ScrollView {
    id: page
    property var historique: []
    contentWidth: availableWidth
    clip: true

    ColumnLayout {
        width: page.availableWidth
        spacing: Theme.espace

        ColumnLayout {
            Layout.margins: Theme.marge
            Layout.bottomMargin: 0
            spacing: 4
            Text { text: "Historique"; color: Theme.texte; font.pixelSize: Theme.tailleTitre; font.weight: Font.DemiBold }
            Text {
                text: "Impressions observées par Takumi. Indiquez le résultat pour suivre vos progrès ; ces données restent sur cet ordinateur."
                color: Theme.texteDoux
                font.pixelSize: Theme.tailleTexte
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }

        Carte {
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            Layout.bottomMargin: Theme.marge

            Text {
                visible: page.historique.length === 0
                text: "Aucune impression pour l'instant. Lancez une impression depuis l'imprimante, OrcaSlicer ou Flash Studio : Takumi l'enregistrera ici."
                color: Theme.texteDoux
                font.pixelSize: Theme.tailleTexte
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }

            Repeater {
                model: page.historique
                delegate: ColumnLayout {
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true
                    spacing: 8
                    Rectangle { visible: index > 0; Layout.fillWidth: true; height: 1; color: Theme.bordure }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 14
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text {
                                text: modelData.fichier
                                color: Theme.texte
                                font.pixelSize: Theme.tailleTexte + 1
                                font.weight: Font.Medium
                                elide: Text.ElideMiddle
                                Layout.fillWidth: true
                            }
                            Text {
                                text: (modelData.debut_estime ? "Vers le " : "Le ")
                                    + Qt.formatDateTime(new Date(modelData.debut * 1000), "dd/MM/yyyy 'à' hh:mm")
                                    + (modelData.duree ? " · durée " + modelData.duree : "")
                                    + (modelData.debut_estime ? " · début estimé" : "")
                                color: Theme.texteDoux
                                font.pixelSize: Theme.taillePetit
                            }
                        }
                        BadgeEtat {
                            texte: modelData.statut
                            ton: modelData.en_cours ? "accent" : (modelData.statut === "Terminée" ? "succes" : (modelData.statut === "Erreur" ? "erreur" : "neutre"))
                        }
                        // Résultat déclaré par l'utilisateur
                        Row {
                            visible: !modelData.en_cours
                            spacing: 4
                            Repeater {
                                model: [
                                    { code: "reussie", texte: "Réussie", couleur: Theme.succes },
                                    { code: "partielle", texte: "Partielle", couleur: Theme.attention },
                                    { code: "ratee", texte: "Ratée", couleur: Theme.erreur }
                                ]
                                delegate: Rectangle {
                                    required property var modelData
                                    readonly property bool choisi: parent.parent.parent.modelData !== undefined
                                    property string resultat: page.historique[index] ? page.historique[index].resultat || "" : ""
                                    width: etiquette.implicitWidth + 18
                                    height: 28
                                    radius: 14
                                    color: resultat === modelData.code ? modelData.couleur : "transparent"
                                    border.color: resultat === modelData.code ? modelData.couleur : Theme.bordure
                                    activeFocusOnTab: true
                                    Accessible.role: Accessible.RadioButton
                                    Accessible.name: "Résultat : " + modelData.texte
                                    Accessible.checked: resultat === modelData.code
                                    Text {
                                        id: etiquette
                                        anchors.centerIn: parent
                                        text: modelData.texte
                                        color: parent.resultat === modelData.code ? "#FFFFFF" : Theme.texteDoux
                                        font.pixelSize: Theme.taillePetit
                                    }
                                    function basculer() {
                                        var id = page.historique[index].id
                                        Takumi.declarerResultat(id, resultat === modelData.code ? "" : modelData.code)
                                    }
                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: parent.basculer() }
                                    Keys.onSpacePressed: basculer()
                                    Keys.onReturnPressed: basculer()
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
