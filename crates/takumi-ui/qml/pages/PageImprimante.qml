import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import org.takumi

ScrollView {
    id: page
    property var tableau
    contentWidth: availableWidth
    clip: true
    readonly property bool ancien: tableau.connexion.donnees_anciennes
    readonly property var travail: tableau.travail
    property bool diagnosticOuvert: false
    readonly property bool connectee: tableau.connexion.code === "connectee" && !tableau.connexion.donnees_anciennes
    readonly property string statutCode: tableau.statut ? tableau.statut.code : ""
    readonly property var commande: JSON.parse(Takumi.commande)
    readonly property var listeFichiers: JSON.parse(Takumi.fichiers)
    readonly property bool libre: connectee && !tableau.erreur && ["prete", "terminee", "annulee"].indexOf(statutCode) >= 0
    readonly property var verificationsImpression: [
        "Le plateau est vide et propre",
        "Le bon filament est chargé",
        "Rien ne gêne les mouvements de la tête et du plateau"
    ]
    property string actionEnAttente: ""
    property string fichierEnAttente: ""
    property string urlEnAttente: ""
    property bool imprimerEnAttente: false

    onConnecteeChanged: if (connectee && listeFichiers.fichiers.length === 0 && !listeFichiers.en_cours) Takumi.chargerFichiers()

    DialogueConfirmation {
        id: confirmation
        onConfirme: {
            if (page.urlEnAttente !== "")
                Takumi.envoyerConfirme(page.urlEnAttente, page.imprimerEnAttente, confirmation.nivellement)
            else
                Takumi.executerConfirme(page.actionEnAttente, page.fichierEnAttente, confirmation.nivellement)
            page.urlEnAttente = ""
        }
    }

    function demander(code, fichier) {
        actionEnAttente = code
        fichierEnAttente = fichier || ""
        urlEnAttente = ""
        switch (code) {
        case "pause":
            confirmation.ouvrir("Mettre l'impression en pause ?",
                "La tête s'écarte de l'objet et monte. L'Adventurer 5M coupe la chauffe de la buse (le plateau reste chaud) ; à la reprise, elle la réchauffe environ 20 s avant de continuer. Une légère marque peut apparaître à la couche de reprise.", "Mettre en pause")
            break
        case "reprise":
            confirmation.ouvrir("Reprendre l'impression ?",
                "La buse est réchauffée (environ 20 s), puis l'imprimante revient à l'objet et continue là où elle s'était arrêtée, sans nettoyage de la buse.", "Reprendre",
                ["Rien n'a été déplacé sur le plateau",
                 "Aucun fil de plastique ne pend de la buse (sinon, retirez-le avec une pince, sans toucher la buse ni l'objet)"])
            break
        case "annulation":
            confirmation.ouvrir("Annuler l'impression ?",
                "L'impression s'arrête définitivement et ne pourra pas être reprise. L'objet commencé restera sur le plateau.", "Annuler l'impression", [], false, true)
            break
        case "valider_fin":
            confirmation.ouvrir("Valider la fin d'impression ?",
                "Équivaut au bouton du message de fin sur l'écran de l'imprimante : elle redevient prête pour une nouvelle impression.", "Valider",
                ["L'objet imprimé a été retiré du plateau"])
            break
        case "imprimer":
            confirmation.ouvrir("Imprimer « " + fichier + " » ?",
                "L'imprimante va chauffer, se déplacer puis imprimer ce fichier.", "Lancer l'impression", page.verificationsImpression, true)
            break
        default:
            Takumi.executerConfirme(code, "", false) // éclairage : sans risque, pas de confirmation
        }
    }

    FileDialog {
        id: choixFichier
        title: "Choisir un fichier découpé (G-code ou 3MF)"
        nameFilters: ["Fichiers d'impression (*.gcode *.gx *.g *.3mf)", "Tous les fichiers (*)"]
        onAccepted: {
            page.urlEnAttente = selectedFile.toString()
            var nom = decodeURIComponent(page.urlEnAttente.split("/").pop())
            if (page.imprimerEnAttente)
                confirmation.ouvrir("Envoyer et imprimer « " + nom + " » ?",
                    "Le fichier est transféré sur l'imprimante, puis l'impression démarre : chauffe, mouvements, impression.",
                    "Envoyer et imprimer", page.verificationsImpression, true)
            else
                confirmation.ouvrir("Envoyer « " + nom + " » ?",
                    "Le fichier est copié dans la mémoire de l'imprimante, sans lancer d'impression.", "Envoyer")
        }
    }

    ColumnLayout {
        width: page.availableWidth
        spacing: Theme.espace

        RowLayout {
            Layout.margins: Theme.marge
            Layout.bottomMargin: 0
            spacing: 12
            ColumnLayout {
                spacing: 4
                Text { text: "Imprimante"; color: Theme.texte; font.pixelSize: Theme.tailleTitre; font.weight: Font.DemiBold }
                Text {
                    text: page.tableau.imprimante.configuree ? (page.tableau.imprimante.modele || "") : "Aucune imprimante connectée — voir Accueil."
                    color: Theme.texteDoux
                    font.pixelSize: Theme.tailleTexte
                }
            }
            Item { Layout.fillWidth: true }
            ColumnLayout {
                spacing: 2
                BadgeEtat {
                    Layout.alignment: Qt.AlignRight
                    texte: page.tableau.connexion.libelle
                    ton: page.tableau.connexion.code === "connectee" ? "succes" : (page.tableau.connexion.code === "code_refuse" ? "erreur" : (page.tableau.connexion.code === "connexion" ? "neutre" : "attention"))
                }
                RowLayout {
                    Layout.alignment: Qt.AlignRight
                    spacing: 4
                    Text {
                        text: page.tableau.connexion.anciennete ? "Mis à jour " + page.tableau.connexion.anciennete : ""
                        color: page.ancien ? Theme.attention : Theme.texteDiscret
                        font.pixelSize: Theme.taillePetit
                    }
                    AideBouton { cle: "anciennete"; implicitWidth: 15; implicitHeight: 15 }
                }
            }
        }

        Repeater {
            model: page.tableau.alertes
            delegate: Alerte {
                required property var modelData
                alerte: modelData
                Layout.fillWidth: true
                Layout.leftMargin: Theme.marge
                Layout.rightMargin: Theme.marge
            }
        }

        GridLayout {
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            columns: page.availableWidth > 1000 ? 2 : 1
            columnSpacing: Theme.espace
            rowSpacing: Theme.espace

            Carte {
                titre: "Commandes"
                Layout.fillWidth: true
                Layout.columnSpan: parent.columns
                visible: page.tableau.imprimante.configuree
                RowLayout {
                    spacing: 10
                    Bouton {
                        texte: "Pause"
                        actif: page.connectee && page.statutCode === "impression" && !page.commande.en_cours
                        onClique: page.demander("pause")
                    }
                    Bouton {
                        texte: "Reprendre"
                        actif: page.connectee && page.statutCode === "en_pause" && !page.commande.en_cours
                        onClique: page.demander("reprise")
                    }
                    Bouton {
                        texte: "Annuler l'impression"
                        actif: page.connectee && page.tableau.statut !== null && page.tableau.statut.travail && !page.commande.en_cours
                        onClique: page.demander("annulation")
                    }
                    Bouton {
                        visible: page.statutCode === "terminee" || page.statutCode === "annulee"
                        texte: "Valider la fin"
                        infobulle: "Valide à distance le message de fin affiché sur l'écran de l'imprimante"
                        actif: page.connectee && !page.commande.en_cours
                        onClique: page.demander("valider_fin")
                    }
                    Item { Layout.preferredWidth: 16 }
                    Bouton {
                        texte: page.tableau.eclairage ? "Éteindre la lumière" : "Allumer la lumière"
                        actif: page.connectee && page.tableau.eclairage !== null && !page.commande.en_cours
                        onClique: page.demander(page.tableau.eclairage ? "eclairage_eteint" : "eclairage_allume")
                    }
                    AideBouton { cle: "eclairage" }
                    Item { Layout.fillWidth: true }
                }
                RowLayout {
                    visible: page.commande.message !== ""
                    Layout.fillWidth: true
                    spacing: 10
                    Text {
                        text: page.commande.message
                        color: page.commande.en_cours ? Theme.texteDoux : (page.commande.succes ? Theme.succes : Theme.erreur)
                        font.pixelSize: Theme.taillePetit + 1
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    Bouton {
                        visible: !page.commande.en_cours && !page.commande.succes
                        texte: "Effacer et réessayer"
                        infobulle: "Après avoir corrigé le problème (message validé sur l'écran de l'imprimante…) : reconnecte l'imprimante et relit son état"
                        onClique: Takumi.actualiser()
                    }
                }
                Text {
                    visible: !page.connectee
                    text: "Les commandes sont disponibles quand l'imprimante est connectée et ses informations à jour."
                    color: Theme.texteDiscret
                    font.pixelSize: Theme.taillePetit
                }
            }

            Carte {
                titre: "Températures"
                Layout.fillWidth: true
                Layout.columnSpan: parent.columns
                RowLayout {
                    spacing: 48
                    Temperature { libelle: "Buse"; aide: "temperature_buse"; mesure: page.tableau.buse; couleur: Theme.accent; ancien: page.ancien }
                    Temperature { libelle: "Plateau"; aide: "temperature_plateau"; mesure: page.tableau.plateau; couleur: Theme.indigo; ancien: page.ancien }
                    ColumnLayout {
                        Layout.alignment: Qt.AlignBottom
                        spacing: 4
                        RowLayout {
                            spacing: 6
                            Text { text: "Traits pleins : mesures · pointillés : consignes"; color: Theme.texteDiscret; font.pixelSize: Theme.taillePetit }
                            AideBouton { cle: "consigne"; implicitWidth: 15; implicitHeight: 15 }
                        }
                    }
                }
                GraphiqueTemperatures {
                    points: page.tableau.temperatures
                    Layout.fillWidth: true
                    Layout.preferredHeight: 190
                }
            }

            Carte {
                titre: "Impression"
                Layout.preferredWidth: 1
                aide: "progression"
                Layout.fillWidth: true
                // Même hauteur que « Machine », sur la même ligne.
                Layout.fillHeight: true
                Text {
                    visible: page.travail === null
                    text: page.tableau.statut ? "Aucune impression en cours." : "État de l'impression indisponible."
                    color: Theme.texteDoux
                    font.pixelSize: Theme.tailleTexte
                }
                ColumnLayout {
                    visible: page.travail !== null
                    Layout.fillWidth: true
                    spacing: 12
                    Valeur { libelle: "Fichier"; valeur: page.travail ? page.travail.fichier : null; Layout.fillWidth: true; ancien: page.ancien }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        Rectangle {
                            Layout.fillWidth: true
                            height: 10
                            radius: 5
                            color: Theme.surfaceAlt
                            Rectangle {
                                height: parent.height
                                radius: 5
                                color: Theme.accent
                                width: page.travail && page.travail.progression_pct !== null ? parent.width * page.travail.progression_pct / 100 : 0
                                Behavior on width { NumberAnimation { duration: 400; easing.type: Easing.OutCubic } }
                            }
                        }
                        Text {
                            text: page.travail && page.travail.progression_pct !== null ? page.travail.progression_pct.toLocaleString(Qt.locale("fr_FR"), "f", 1) + " %" : "—"
                            color: Theme.texte
                            font.pixelSize: Theme.tailleSousTitre
                            font.weight: Font.DemiBold
                        }
                    }
                    GridLayout {
                        columns: 3
                        columnSpacing: 32
                        rowSpacing: 12
                        Valeur { libelle: "Couche"; aide: "couche"; ancien: page.ancien
                            valeur: page.travail && page.travail.couche !== null ? page.travail.couche + (page.travail.couches_total !== null ? " / " + page.travail.couches_total : "") : null }
                        Valeur { libelle: "Temps écoulé"; aide: "duree_ecoulee"; valeur: page.travail ? page.travail.ecoule : null; ancien: page.ancien }
                        Valeur { libelle: "Temps restant"; aide: "temps_restant"; valeur: page.travail ? page.travail.restant : null; ancien: page.ancien }
                    }
                }
            }

            Carte {
                titre: "Machine"
                Layout.preferredWidth: 1
                Layout.fillWidth: true
                Layout.fillHeight: true
                GridLayout {
                    columns: 2
                    columnSpacing: 32
                    rowSpacing: 12
                    Layout.fillWidth: true
                    Valeur { libelle: "État"; aide: "statut"; valeur: page.tableau.statut ? page.tableau.statut.libelle : null; ancien: page.ancien }
                    Valeur { libelle: "Erreur signalée"; aide: "code_erreur"; valeur: page.tableau.statut ? (page.tableau.erreur || "Aucune") : null; ancien: page.ancien }
                    Valeur { libelle: "Position"; aide: "position"; valeur: page.tableau.position; ancien: page.ancien }
                    Valeur { libelle: "Éclairage (état mémorisé)"; aide: "eclairage"; valeur: page.tableau.eclairage === null ? null : (page.tableau.eclairage ? "Allumé" : "Éteint"); ancien: page.ancien }
                    Valeur { libelle: "Espace libre (unité supposée : Go)"; aide: "espace_libre"; valeur: page.tableau.espace_libre; ancien: page.ancien }
                    Valeur { libelle: "Buse installée"; aide: "buse_diametre"; valeur: page.tableau.imprimante.buse_mm !== null ? page.tableau.imprimante.buse_mm.toLocaleString(Qt.locale("fr_FR"), "f", 1) + " mm" : null }
                }
            }

            Carte {
                titre: "Identité"
                Layout.fillWidth: true
                Layout.columnSpan: parent.columns
                GridLayout {
                    // Cinq valeurs sur une ligne quand la place le permet, en colonnes égales.
                    columns: page.availableWidth > 1000 ? 5 : 2
                    columnSpacing: 32
                    rowSpacing: 12
                    Layout.fillWidth: true
                    Valeur { libelle: "Modèle"; valeur: page.tableau.imprimante.modele; Layout.fillWidth: true; Layout.preferredWidth: 1 }
                    Valeur { libelle: "Firmware"; valeur: page.tableau.imprimante.firmware; Layout.fillWidth: true; Layout.preferredWidth: 1 }
                    Valeur { libelle: "Adresse IP"; aide: "adresse_ip"; valeur: page.tableau.imprimante.adresse; Layout.fillWidth: true; Layout.preferredWidth: 1 }
                    Valeur { libelle: "Numéro de série"; valeur: page.tableau.imprimante.numero_serie; Layout.fillWidth: true; Layout.preferredWidth: 1 }
                    Valeur { libelle: "Volume d'impression"; valeur: page.tableau.imprimante.volume; Layout.fillWidth: true; Layout.preferredWidth: 1 }
                }
            }

            Carte {
                titre: "Fichiers de l'imprimante"
                Layout.fillWidth: true
                Layout.columnSpan: parent.columns
                visible: page.tableau.imprimante.configuree
                RowLayout {
                    spacing: 10
                    Bouton {
                        texte: "Envoyer un fichier…"
                        actif: page.connectee && !page.commande.en_cours
                        onClique: { page.imprimerEnAttente = false; choixFichier.open() }
                    }
                    Bouton {
                        texte: "Envoyer et imprimer…"
                        principal: true
                        actif: page.libre && !page.commande.en_cours
                        onClique: { page.imprimerEnAttente = true; choixFichier.open() }
                    }
                    Bouton {
                        texte: page.listeFichiers.en_cours ? "Lecture…" : "Actualiser"
                        actif: page.connectee && !page.listeFichiers.en_cours
                        onClique: Takumi.chargerFichiers()
                    }
                    Item { Layout.fillWidth: true }
                }
                Text {
                    visible: page.listeFichiers.erreur !== null
                    text: page.listeFichiers.erreur || ""
                    color: Theme.erreur
                    font.pixelSize: Theme.taillePetit + 1
                }
                Text {
                    visible: !page.listeFichiers.en_cours && page.listeFichiers.erreur === null && page.listeFichiers.fichiers.length === 0
                    text: "Aucun fichier lu pour l'instant."
                    color: Theme.texteDoux
                    font.pixelSize: Theme.tailleTexte
                }
                Flow {
                    id: grilleFichiers
                    Layout.fillWidth: true
                    spacing: 12
                    // Colonnes d'au moins 168 px, élargies pour occuper toute la largeur.
                    readonly property int colonnes: Math.max(1, Math.min(Math.floor((width + spacing) / (168 + spacing)),
                                                                        Math.max(1, page.listeFichiers.fichiers.length)))
                    readonly property real largeurCarte: Math.min(240, Math.floor((width - (colonnes - 1) * spacing) / colonnes))
                    Repeater {
                        model: page.listeFichiers.fichiers
                        delegate: Rectangle {
                            required property var modelData
                            width: grilleFichiers.largeurCarte
                            height: 214
                            radius: Theme.rayonPetit
                            color: Theme.surfaceAlt
                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: 10
                                spacing: 6
                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 110
                                    radius: 6
                                    color: Theme.surface
                                    Image {
                                        anchors.fill: parent
                                        anchors.margins: 4
                                        source: modelData.miniature
                                        fillMode: Image.PreserveAspectFit
                                        visible: modelData.miniature !== ""
                                    }
                                    Text {
                                        anchors.centerIn: parent
                                        visible: modelData.miniature === ""
                                        text: "Pas d'aperçu"
                                        color: Theme.texteDiscret
                                        font.pixelSize: Theme.taillePetit
                                    }
                                }
                                // Zone de deux lignes, quelle que soit la longueur du nom : boutons
                                // alignés d'une carte à l'autre.
                                Item {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: Math.ceil(mesure.lineSpacing * 2) + 2
                                    FontMetrics { id: mesure; font: nomFichier.font }
                                    Text {
                                        id: nomFichier
                                        width: parent.width
                                        // Coupure possible après « _ », « . » et « - » (espace sans
                                        // largeur) : les noms de fichiers ont souvent peu d'espaces.
                                        text: modelData.nom.replace(/([_.\-])/g, "$1\u200B")
                                        color: Theme.texte
                                        font.pixelSize: Theme.taillePetit
                                        wrapMode: Text.Wrap
                                        maximumLineCount: 2
                                        elide: Text.ElideRight
                                        ToolTip.visible: survolNom.hovered && nomFichier.truncated
                                        ToolTip.text: modelData.nom
                                        HoverHandler { id: survolNom }
                                    }
                                }
                                Item { Layout.fillHeight: true }
                                Bouton {
                                    texte: "Imprimer…"
                                    Layout.fillWidth: true
                                    actif: page.libre && !page.commande.en_cours
                                    onClique: page.demander("imprimer", modelData.nom)
                                }
                            }
                        }
                    }
                }
            }

            Carte {
                titre: "Diagnostic avancé"
                Layout.fillWidth: true
                Layout.columnSpan: parent.columns
                RowLayout {
                    spacing: 10
                    Text {
                        text: "Valeurs brutes transmises par l'imprimante, pour les utilisateurs expérimentés."
                        color: Theme.texteDoux
                        font.pixelSize: Theme.taillePetit + 1
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    Bouton { texte: page.diagnosticOuvert ? "Masquer" : "Afficher"; onClique: page.diagnosticOuvert = !page.diagnosticOuvert }
                }
                GridLayout {
                    visible: page.diagnosticOuvert
                    columns: 2
                    columnSpacing: 24
                    rowSpacing: 3
                    Layout.fillWidth: true
                    Repeater {
                        model: page.diagnosticOuvert ? page.tableau.diagnostic : []
                        delegate: Text {
                            required property var modelData
                            required property int index
                            text: modelData[0] + " = " + modelData[1]
                            color: Theme.texteDoux
                            font.pixelSize: Theme.taillePetit
                            font.family: "monospace"
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                        }
                    }
                }
            }
        }
        Item { Layout.preferredHeight: Theme.marge }
    }
}
