import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import org.takumi

ScrollView {
    id: page
    property var tableau
    contentWidth: availableWidth
    clip: true
    property bool modification: false

    ColumnLayout {
        width: page.availableWidth
        spacing: Theme.espace

        Text {
            Layout.margins: Theme.marge
            Layout.bottomMargin: 0
            text: "Paramètres"
            color: Theme.texte
            font.pixelSize: Theme.tailleTitre
            font.weight: Font.DemiBold
        }

        Carte {
            titre: "Imprimante"
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            visible: page.tableau.imprimante.configuree

            GridLayout {
                columns: 3
                columnSpacing: 32
                rowSpacing: 12
                Valeur { libelle: "Nom"; valeur: page.tableau.imprimante.nom }
                Valeur { libelle: "Adresse IP"; aide: "adresse_ip"; valeur: page.tableau.imprimante.adresse }
                Valeur { libelle: "Numéro de série"; valeur: page.tableau.imprimante.numero_serie }
            }
            RowLayout {
                spacing: 10
                Bouton {
                    texte: page.modification ? "Annuler" : "Changer l'adresse ou le code d'accès"
                    onClique: { Takumi.reinitialiserAssistant(); page.modification = !page.modification }
                }
                Bouton {
                    id: retirer
                    property bool confirmer: false
                    texte: confirmer ? "Confirmer le retrait" : "Retirer l'imprimante"
                    onClique: {
                        if (confirmer) { Takumi.retirerImprimante(); confirmer = false }
                        else confirmer = true
                    }
                }
                Text {
                    visible: retirer.confirmer
                    text: "Le code d'accès sera effacé de cet ordinateur. L'historique est conservé."
                    color: Theme.attention
                    font.pixelSize: Theme.taillePetit
                }
            }
        }

        AssistantAjout {
            visible: !page.tableau.imprimante.configuree || page.modification
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            onTermine: page.modification = false
        }

        Carte {
            titre: "Surveillance"
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            Text {
                text: "Fréquence à laquelle Takumi interroge l'imprimante. Des valeurs trop basses n'apportent rien et sollicitent inutilement l'imprimante."
                color: Theme.texteDoux
                font.pixelSize: Theme.taillePetit + 1
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            RowLayout {
                spacing: 32
                ColumnLayout {
                    Text { text: "Pendant une impression (secondes)"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit }
                    SpinBox {
                        id: impression
                        from: 1; to: 60
                        value: Math.round(Takumi.intervalleImpression)
                        editable: true
                        Accessible.name: "Intervalle pendant une impression, en secondes"
                    }
                }
                ColumnLayout {
                    Text { text: "Au repos (secondes)"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit }
                    SpinBox {
                        id: repos
                        from: 2; to: 300
                        value: Math.round(Takumi.intervalleRepos)
                        editable: true
                        Accessible.name: "Intervalle au repos, en secondes"
                    }
                }
                Bouton {
                    Layout.alignment: Qt.AlignBottom
                    texte: "Appliquer"
                    actif: impression.value !== Math.round(Takumi.intervalleImpression) || repos.value !== Math.round(Takumi.intervalleRepos)
                    onClique: Takumi.definirIntervalles(impression.value, repos.value)
                }
            }
        }

        Carte {
            titre: "Notifications"
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            Text {
                text: "Takumi prévient par une notification du bureau : début de l'impression, fin, pause, erreur, connexion perdue pendant une impression. Takumi doit rester ouvert."
                color: Theme.texteDoux
                font.pixelSize: Theme.taillePetit + 1
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Row {
                spacing: 8
                Bouton {
                    texte: Takumi.notifications ? "Activées" : "Désactivées"
                    principal: Takumi.notifications
                    infobulle: "Activer ou désactiver les notifications de bureau"
                    onClique: Takumi.definirNotifications(!Takumi.notifications)
                }
                Bouton {
                    texte: "Tester"
                    actif: Takumi.notifications
                    onClique: Takumi.testerNotification()
                }
            }
        }

        Carte {
            titre: "Apparence"
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            Row {
                spacing: 8
                Repeater {
                    model: [ { code: "systeme", texte: "Comme le système" }, { code: "clair", texte: "Clair" }, { code: "sombre", texte: "Sombre" } ]
                    delegate: Bouton {
                        required property var modelData
                        texte: modelData.texte
                        principal: Takumi.theme === modelData.code
                        onClique: Takumi.definirTheme(modelData.code)
                    }
                }
            }
        }

        Carte {
            titre: "À propos"
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            Layout.bottomMargin: Theme.marge
            Text {
                text: "Takumi " + Takumi.version + " — logiciel libre sous licence GNU AGPL-3.0-or-later.\n"
                    + "Toutes les données restent sur cet ordinateur : aucune télémétrie, aucun compte en ligne.\n"
                    + "Données locales : " + Takumi.dossierDonnees
                color: Theme.texteDoux
                font.pixelSize: Theme.taillePetit + 1
                wrapMode: Text.WordWrap
                lineHeight: 1.3
                Layout.fillWidth: true
            }
        }
    }
}
