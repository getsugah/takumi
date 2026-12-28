import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import org.takumi

ScrollView {
    id: page
    property var tableau
    property var historique: []
    signal naviguer(string nom)
    contentWidth: availableWidth
    clip: true

    readonly property bool configuree: tableau.imprimante.configuree
    readonly property bool connectee: tableau.connexion.code === "connectee" || tableau.connexion.donnees_anciennes

    ColumnLayout {
        width: page.availableWidth
        spacing: Theme.espace

        ColumnLayout {
            Layout.margins: Theme.marge
            Layout.bottomMargin: 0
            spacing: 4
            Text { text: "Accueil"; color: Theme.texte; font.pixelSize: Theme.tailleTitre; font.weight: Font.DemiBold }
            Text {
                text: page.configuree ? "Votre atelier d'impression 3D en un coup d'œil."
                                      : "Bienvenue ! Commençons par connecter votre imprimante."
                color: Theme.texteDoux
                font.pixelSize: Theme.tailleTexte
            }
        }

        // Première utilisation
        AssistantAjout {
            visible: !page.configuree
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
        }

        // Imprimante et impression en cours
        Carte {
            visible: page.configuree
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge

            RowLayout {
                Layout.fillWidth: true
                spacing: 12
                ColumnLayout {
                    spacing: 2
                    Text {
                        text: page.tableau.imprimante.nom || "Imprimante"
                        color: Theme.texte
                        font.pixelSize: 22
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: (page.tableau.imprimante.modele || "") + (page.tableau.imprimante.adresse ? " · " + page.tableau.imprimante.adresse : "")
                        color: Theme.texteDoux
                        font.pixelSize: Theme.taillePetit + 1
                    }
                }
                Item { Layout.fillWidth: true }
                BadgeEtat {
                    texte: page.tableau.statut && page.tableau.connexion.code === "connectee" ? page.tableau.statut.libelle : page.tableau.connexion.libelle
                    ton: page.tableau.connexion.code !== "connectee" ? (page.tableau.connexion.code === "code_refuse" ? "erreur" : "attention")
                        : (page.tableau.erreur ? "erreur" : (page.tableau.statut && page.tableau.statut.travail ? "accent" : "succes"))
                }
                AideBouton { cle: "statut" }
            }

            Text {
                visible: page.tableau.connexion.donnees_anciennes
                text: "Dernières informations reçues " + (page.tableau.connexion.anciennete || "")
                color: Theme.attention
                font.pixelSize: Theme.taillePetit
            }

            RowLayout {
                visible: page.connectee
                Layout.fillWidth: true
                Layout.topMargin: 8
                spacing: 40
                Temperature { libelle: "Buse"; aide: "temperature_buse"; mesure: page.tableau.buse; couleur: Theme.accent; ancien: page.tableau.connexion.donnees_anciennes }
                Temperature { libelle: "Plateau"; aide: "temperature_plateau"; mesure: page.tableau.plateau; couleur: Theme.indigo; ancien: page.tableau.connexion.donnees_anciennes }

                // Impression en cours
                ColumnLayout {
                    visible: page.tableau.travail !== null
                    Layout.fillWidth: true
                    spacing: 6
                    RowLayout {
                        spacing: 6
                        Text {
                            text: page.tableau.statut && page.tableau.statut.code === "preparation" ? "Préparation (chauffe, nivellement)" : "Impression en cours"
                            color: Theme.texteDoux
                            font.pixelSize: Theme.taillePetit
                        }
                        AideBouton {
                            cle: page.tableau.statut && page.tableau.statut.code === "preparation" ? "preparation" : "progression"
                            implicitWidth: 15; implicitHeight: 15
                        }
                    }
                    Text {
                        text: page.tableau.travail && page.tableau.travail.fichier ? page.tableau.travail.fichier : "Fichier inconnu"
                        color: Theme.texte
                        font.pixelSize: Theme.tailleTexte + 1
                        elide: Text.ElideMiddle
                        Layout.fillWidth: true
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        height: 8
                        radius: 4
                        color: Theme.surfaceAlt
                        Rectangle {
                            height: parent.height
                            radius: 4
                            color: Theme.accent
                            width: page.tableau.travail && page.tableau.travail.progression_pct !== null
                                ? parent.width * page.tableau.travail.progression_pct / 100 : 0
                            Behavior on width { NumberAnimation { duration: 400; easing.type: Easing.OutCubic } }
                        }
                    }
                    Text {
                        text: {
                            var t = page.tableau.travail
                            if (!t) return ""
                            var morceaux = []
                            if (t.progression_pct !== null) morceaux.push(t.progression_pct.toLocaleString(Qt.locale("fr_FR"), "f", 0) + " %")
                            if (t.restant) morceaux.push("reste " + t.restant)
                            if (t.couche !== null) morceaux.push("couche " + t.couche + (t.couches_total !== null ? "/" + t.couches_total : ""))
                            return morceaux.join(" · ")
                        }
                        color: Theme.texteDoux
                        font.pixelSize: Theme.taillePetit + 1
                    }
                }
                Item { visible: page.tableau.travail === null; Layout.fillWidth: true }
            }

            RowLayout {
                Layout.topMargin: 8
                spacing: 10
                Bouton {
                    texte: "Nouvelle impression"
                    principal: true
                    infobulle: "Préparer un modèle 3D (STL, 3MF ou OBJ) et l'envoyer à l'imprimante"
                    onClique: page.naviguer("Préparer")
                }
                Item { Layout.fillWidth: true }
                Bouton { texte: "Détails de l'imprimante"; onClique: page.naviguer("Imprimante") }
            }
        }

        // Actions nécessaires et conseils
        ColumnLayout {
            visible: page.configuree && page.tableau.alertes.length > 0
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            spacing: 8
            Text { text: "À noter"; color: Theme.texte; font.pixelSize: Theme.tailleSousTitre; font.weight: Font.DemiBold }
            Repeater {
                model: page.tableau.alertes
                delegate: Alerte { required property var modelData; alerte: modelData; Layout.fillWidth: true }
            }
        }

        // Impressions récentes
        Carte {
            visible: page.configuree
            titre: "Impressions récentes"
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            Layout.bottomMargin: Theme.marge

            Text {
                visible: page.historique.length === 0
                text: "Aucune impression enregistrée pour l'instant. Takumi note automatiquement les impressions qu'il observe."
                color: Theme.texteDoux
                font.pixelSize: Theme.tailleTexte
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Repeater {
                model: page.historique.slice(0, 3)
                delegate: RowLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: 12
                    Text {
                        text: modelData.fichier
                        color: Theme.texte
                        font.pixelSize: Theme.tailleTexte
                        elide: Text.ElideMiddle
                        Layout.fillWidth: true
                    }
                    Text {
                        text: Qt.formatDateTime(new Date(modelData.debut * 1000), "dd/MM/yyyy hh:mm")
                        color: Theme.texteDoux
                        font.pixelSize: Theme.taillePetit
                    }
                    BadgeEtat {
                        texte: modelData.statut
                        ton: modelData.en_cours ? "accent" : (modelData.statut === "Terminée" ? "succes" : (modelData.statut === "Erreur" ? "erreur" : "neutre"))
                    }
                }
            }
            Bouton {
                visible: page.historique.length > 0
                texte: "Tout l'historique"
                onClique: page.naviguer("Historique")
            }
        }
    }
}
