// Page « Préparer » : modèles sur le plateau, réglages du mode Simple, découpage, aperçu des
// couches et envoi à l'imprimante.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import org.takumi

Item {
    id: page
    property var tableau: ({})
    property var prep: ({})
    readonly property var objets: prep.objets || []
    readonly property var reglages: prep.reglages || ({})
    readonly property var decoupe: prep.decoupe || ({ etat: "aucune" })
    readonly property bool moteurDisponible: !!prep.moteur && prep.moteur.disponible
    readonly property bool enCours: decoupe.etat === "en_cours"
    readonly property bool resultat: decoupe.etat === "terminee"
    readonly property var probleme: (prep.problemes || []).length > 0 ? prep.problemes[0] : null
    readonly property bool connectee: !!tableau.connexion && tableau.connexion.code === "connectee" && !tableau.connexion.donnees_anciennes
    readonly property string statutCode: tableau.statut ? tableau.statut.code : ""
    readonly property bool imprimanteLibre: connectee && !tableau.erreur && ["prete", "terminee", "annulee"].indexOf(statutCode) >= 0
    readonly property var commande: JSON.parse(Takumi.commande)
    property int selection: -1
    readonly property var objetSelectionne: {
        for (var i = 0; i < objets.length; i++) if (objets[i].id === selection) return objets[i]
        return null
    }
    property bool imprimerEnAttente: false

    function envoyerReglages(modif) {
        var r = JSON.parse(JSON.stringify(page.reglages))
        for (var k in modif) r[k] = modif[k]
        Takumi.definirReglages(JSON.stringify(r))
    }
    function indiceDe(liste, id) {
        for (var i = 0; i < liste.length; i++) if (liste[i].id === id) return i
        return -1
    }

    // Durée du découpage en cours
    property int secondes: 0
    Timer { interval: 1000; repeat: true; running: page.enCours; onTriggered: page.secondes++ }
    onEnCoursChanged: if (enCours) secondes = 0

    FileDialog {
        id: choixModeles
        title: "Ajouter des modèles 3D"
        fileMode: FileDialog.OpenFiles
        nameFilters: ["Modèles 3D (*.stl *.STL *.3mf *.3MF *.obj *.OBJ)", "Tous les fichiers (*)"]
        onAccepted: Takumi.importerModeles(selectedFiles.map(function (u) { return u.toString() }).join("\n"))
    }
    FileDialog {
        id: choixDecoupe
        title: "Ouvrir un fichier déjà découpé"
        nameFilters: ["Fichiers d'impression (*.gcode *.3mf)", "Tous les fichiers (*)"]
        onAccepted: Takumi.ouvrirDecoupe(selectedFile.toString())
    }
    FileDialog {
        id: choixEnregistrement
        title: "Enregistrer le fichier découpé"
        fileMode: FileDialog.SaveFile
        currentFile: "file:///" + (page.resultat ? page.decoupe.resultat.nom : "")
        nameFilters: ["Fichier d'impression (*.gcode.3mf)"]
        onAccepted: Takumi.enregistrerResultat(selectedFile.toString())
    }

    DialogueConfirmation {
        id: confirmation
        onConfirme: Takumi.envoyerConfirme(page.decoupe.resultat.chemin, page.imprimerEnAttente, confirmation.nivellement)
    }
    function demanderEnvoi(imprimer) {
        imprimerEnAttente = imprimer
        var nom = decoupe.resultat.nom
        if (imprimer)
            confirmation.ouvrir("Envoyer et imprimer « " + nom + " » ?",
                "Le fichier est transféré sur l'imprimante, puis l'impression démarre : chauffe, mouvements, impression.",
                "Envoyer et imprimer",
                ["Le plateau est vide et propre", "Le bon filament est chargé (" + (filamentChoisi ? filamentChoisi.nom : "voir les réglages") + ")", "Rien ne gêne les mouvements de la tête et du plateau"], true)
        else
            confirmation.ouvrir("Envoyer « " + nom + " » ?", "Le fichier est copié dans la mémoire de l'imprimante, sans lancer d'impression.", "Envoyer")
    }
    readonly property var filamentChoisi: {
        var f = prep.filaments || []
        var i = indiceDe(f, reglages.filament)
        return i >= 0 ? f[i] : null
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Theme.marge
        spacing: Theme.espace

        // En-tête
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 4
                Layout.fillWidth: true
                RowLayout {
                    spacing: 8
                    Text { text: "Préparer"; color: Theme.texte; font.pixelSize: Theme.tailleTitre; font.weight: Font.DemiBold }
                    AideBouton { cle: "decoupage" }
                }
                Text {
                    text: page.resultat
                        ? (page.decoupe.resultat.ouvert ? "Fichier découpé ouvert depuis l'ordinateur." : "Découpage terminé : vérifiez l'aperçu des couches, puis envoyez le fichier.")
                        : page.objets.length === 0 ? "Ajoutez un modèle 3D (STL, 3MF ou OBJ) pour commencer."
                        : "Glissez les objets sur le plateau, réglez l'impression, puis découpez."
                    color: Theme.texteDoux
                    font.pixelSize: Theme.tailleTexte
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }
            Bouton {
                visible: !page.resultat
                texte: page.prep.import_en_cours ? "Lecture…" : "Ajouter des modèles…"
                principal: page.objets.length === 0
                actif: !page.prep.import_en_cours && !page.enCours
                infobulle: "Ajouter des fichiers STL, 3MF ou OBJ sur le plateau"
                onClique: choixModeles.open()
            }
            Bouton {
                visible: !page.resultat
                texte: "Ouvrir un fichier découpé…"
                actif: !page.prep.import_en_cours && !page.enCours
                infobulle: "Afficher et envoyer un G-code ou un 3MF déjà découpé"
                onClique: choixDecoupe.open()
            }
            Bouton {
                visible: page.resultat
                texte: page.decoupe.resultat && page.decoupe.resultat.ouvert ? "Fermer" : "Revenir au plateau"
                infobulle: "Revenir aux objets et aux réglages"
                onClique: Takumi.fermerResultat()
            }
        }

        Alerte {
            Layout.fillWidth: true
            visible: !!page.prep.moteur && !page.moteurDisponible
            alerte: ({ niveau: "attention", titre: "Découpage indisponible", texte: (page.prep.moteur ? page.prep.moteur.message : "") + ". Commande : sudo apt install takumi-orca", aide: null })
        }
        Alerte {
            Layout.fillWidth: true
            visible: !!page.prep.message
            alerte: ({ niveau: (page.prep.message || "").indexOf("Fichier enregistré") === 0 ? "information" : "attention", titre: (page.prep.message || "").indexOf("Fichier enregistré") === 0 ? "Enregistré" : "Fichiers non lus", texte: page.prep.message || "", aide: null })
        }
        Alerte {
            Layout.fillWidth: true
            visible: page.decoupe.etat === "erreur"
            alerte: ({ niveau: "erreur", titre: "Découpage impossible", texte: page.decoupe.message || "", aide: null })
        }
        Alerte {
            Layout.fillWidth: true
            visible: page.commande.message !== "" && (page.commande.en_cours || page.resultat)
            alerte: ({ niveau: page.commande.en_cours ? "information" : (page.commande.succes ? "succes" : "erreur"), titre: page.commande.en_cours ? "En cours" : (page.commande.succes ? "Terminé" : "Échec"), texte: page.commande.message, aide: null })
            action: page.commande.en_cours || page.commande.succes ? "" : "Effacer et réessayer"
            actionInfobulle: "Après avoir corrigé le problème (message validé sur l'écran de l'imprimante…) : reconnecte l'imprimante et relit son état"
            onActionCliquee: Takumi.actualiser()
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Theme.espace

            // Vue 3D : plateau ou aperçu des couches
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: Theme.rayon
                color: Theme.surfaceAlt
                border.color: Theme.bordure
                clip: true

                VuePlateau {
                    anchors.fill: parent
                    anchors.margins: 1
                    visible: !page.resultat
                    objets: page.objets
                    selection: page.selection
                    onSelectionner: (id) => page.selection = id
                }
                Text {
                    anchors.centerIn: parent
                    visible: !page.resultat && page.objets.length === 0
                    text: "Plateau vide"
                    color: Theme.texteDiscret
                    font.pixelSize: Theme.tailleSousTitre
                }

                VueJumeau {
                    id: apercu
                    anchors.fill: parent
                    anchors.margins: 1
                    anchors.bottomMargin: 56
                    visible: page.resultat && !!page.prep.apercu
                    donnees: Takumi.apercuDonnees
                    readonly property var a: page.prep.apercu || ({ debuts: [0], min: [0, 0, 0], max: [0, 0, 0] })
                    readonly property int nCouches: Math.max(1, a.debuts.length - 1)
                    readonly property int couche: Math.min(curseur.value, nCouches) - 1
                    jumeau: ({
                        phase: "apercu",
                        min: a.min, max: a.max,
                        imprime: a.debuts[Math.max(0, couche)],
                        courant: a.debuts[Math.min(a.debuts.length - 1, couche + 1)],
                        total: a.debuts[a.debuts.length - 1]
                    })
                }
                RowLayout {
                    visible: apercu.visible
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.margins: 14
                    spacing: 12
                    Text { text: "Couche"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 }
                    Slider {
                        id: curseur
                        Layout.fillWidth: true
                        from: 1
                        to: apercu.nCouches
                        stepSize: 1
                        value: to
                        // Nouveau fichier : afficher l'objet entier (dernière couche).
                        onToChanged: value = to
                    }
                    Text {
                        text: Math.round(curseur.value) + " / " + apercu.nCouches
                        color: Theme.texte
                        font.pixelSize: Theme.tailleTexte
                        font.features: { "tnum": 1 }
                        Layout.preferredWidth: 80
                        horizontalAlignment: Text.AlignRight
                    }
                }
            }

            // Panneau latéral
            ScrollView {
                Layout.preferredWidth: 360
                Layout.fillHeight: true
                contentWidth: availableWidth
                clip: true

                ColumnLayout {
                    width: parent.width
                    spacing: Theme.espace

                    // ---------- Résultat ----------
                    Carte {
                        visible: page.resultat
                        titre: "Fichier découpé"
                        Layout.fillWidth: true
                        Text {
                            text: page.resultat ? page.decoupe.resultat.nom : ""
                            color: Theme.texte
                            font.pixelSize: Theme.tailleTexte
                            wrapMode: Text.WrapAnywhere
                            Layout.fillWidth: true
                        }
                        GridLayout {
                            columns: 2
                            columnSpacing: 24
                            rowSpacing: 10
                            Layout.fillWidth: true
                            Valeur { libelle: "Durée estimée"; aide: "temps_restant"; valeur: page.resultat ? page.decoupe.resultat.duree : null }
                            Valeur { libelle: "Couches"; valeur: page.resultat && page.decoupe.resultat.couches !== null ? String(page.decoupe.resultat.couches) : null }
                            Valeur { libelle: "Filament"; valeur: page.resultat ? page.decoupe.resultat.filament : null; Layout.columnSpan: 2 }
                        }
                        Alerte {
                            Layout.fillWidth: true
                            visible: !!page.prep.manque
                            alerte: ({ niveau: "attention", titre: "Filament insuffisant", texte: page.prep.manque || "", aide: null })
                        }
                        Repeater {
                            model: page.resultat ? page.decoupe.resultat.avertissements : []
                            Alerte {
                                required property var modelData
                                Layout.fillWidth: true
                                alerte: ({ niveau: "attention", titre: "À vérifier avant d'imprimer", texte: modelData, aide: null })
                            }
                        }
                        Text {
                            visible: page.resultat && !!page.prep.apercu && page.prep.apercu.simplifie
                            text: "Aperçu allégé : remplissage intérieur non dessiné."
                            color: Theme.texteDoux
                            font.pixelSize: Theme.taillePetit
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        Text {
                            visible: !page.imprimanteLibre
                            text: !page.connectee ? "Imprimante non connectée : l'envoi sera possible quand elle sera joignable."
                                  : (page.tableau.erreur ? "L'imprimante signale une erreur (code « " + page.tableau.erreur + " ») : validez le message sur son écran, puis actualisez."
                                  : "L'imprimante est occupée : l'envoi sera possible à la fin de l'opération en cours.")
                            color: Theme.attention
                            font.pixelSize: Theme.taillePetit + 1
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        Text {
                            visible: page.imprimanteLibre && (page.statutCode === "terminee" || page.statutCode === "annulee")
                            text: "L'imprimante affiche le message de fin de l'impression précédente : Takumi le validera avant de lancer celle-ci."
                            color: Theme.texteDoux
                            font.pixelSize: Theme.taillePetit + 1
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        Bouton {
                            visible: !page.imprimanteLibre && !page.commande.en_cours
                            texte: "Actualiser l'imprimante"
                            infobulle: "Reconnecte l'imprimante et relit son état (après avoir validé un message sur son écran, par exemple)"
                            onClique: Takumi.actualiser()
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 8
                            Bouton {
                                Layout.fillWidth: true
                                texte: "Envoyer et imprimer…"
                                principal: true
                                actif: page.imprimanteLibre && !page.commande.en_cours
                                onClique: page.demanderEnvoi(true)
                            }
                            Bouton {
                                Layout.fillWidth: true
                                texte: "Envoyer sans imprimer…"
                                actif: page.imprimanteLibre && !page.commande.en_cours
                                onClique: page.demanderEnvoi(false)
                            }
                            Bouton {
                                Layout.fillWidth: true
                                visible: page.resultat && !page.decoupe.resultat.ouvert
                                texte: "Enregistrer sur l'ordinateur…"
                                onClique: choixEnregistrement.open()
                            }
                        }
                    }

                    // ---------- Objets ----------
                    Carte {
                        visible: !page.resultat
                        titre: "Objets (" + page.objets.length + ")"
                        Layout.fillWidth: true
                        Text {
                            visible: page.objets.length === 0
                            text: "Aucun objet."
                            color: Theme.texteDoux
                            font.pixelSize: Theme.tailleTexte
                        }
                        Repeater {
                            model: page.objets
                            Rectangle {
                                required property var modelData
                                Layout.fillWidth: true
                                implicitHeight: ligneObjet.implicitHeight + 12
                                radius: Theme.rayonPetit
                                color: page.selection === modelData.id ? Theme.accentFond : (survolObjet.hovered ? Theme.surfaceAlt : "transparent")
                                HoverHandler { id: survolObjet }
                                TapHandler { onTapped: page.selection = parent.modelData.id }
                                RowLayout {
                                    id: ligneObjet
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.leftMargin: 10
                                    anchors.rightMargin: 10
                                    spacing: 8
                                    Rectangle { width: 8; height: 8; radius: 4; color: modelData.hors ? Theme.erreur : (page.selection === modelData.id ? "#D9772B" : Theme.texteDiscret) }
                                    Text {
                                        text: modelData.nom
                                        color: Theme.texte
                                        font.pixelSize: Theme.tailleTexte
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }
                                    Text { text: modelData.dimensions; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit }
                                }
                            }
                        }
                        RowLayout {
                            visible: page.objets.length > 0
                            spacing: 8
                            Bouton { texte: "Disposer"; actif: !page.enCours; infobulle: "Ranger automatiquement les objets au centre du plateau"; onClique: Takumi.disposerObjets() }
                            Bouton { texte: "Tout retirer"; actif: !page.enCours; onClique: { page.selection = -1; Takumi.viderPlateau() } }
                        }
                    }

                    // ---------- Objet sélectionné ----------
                    Carte {
                        visible: !page.resultat && page.objetSelectionne !== null
                        titre: page.objetSelectionne ? page.objetSelectionne.nom : ""
                        Layout.fillWidth: true
                        Text {
                            text: page.objetSelectionne ? page.objetSelectionne.dimensions + " · " + page.objetSelectionne.triangles.toLocaleString(Qt.locale("fr_FR"), "f", 0) + " triangles" : ""
                            color: Theme.texteDoux
                            font.pixelSize: Theme.taillePetit + 1
                        }
                        Text { text: "Rotation (90° par clic)"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit }
                        GridLayout {
                            columns: 4
                            columnSpacing: 6
                            rowSpacing: 6
                            Repeater {
                                model: [["x", "Basculer vers l'avant ou l'arrière"], ["y", "Basculer sur le côté"], ["z", "Pivoter sur le plateau"]]
                                Bouton {
                                    required property var modelData
                                    texte: modelData[0].toUpperCase() + " +90°"
                                    infobulle: modelData[1]
                                    actif: !page.enCours
                                    onClique: Takumi.tournerObjet(page.selection, modelData[0], 90)
                                }
                            }
                            Bouton { texte: "Z +15°"; infobulle: "Pivoter légèrement sur le plateau"; actif: !page.enCours; onClique: Takumi.tournerObjet(page.selection, "z", 15) }
                        }
                        RowLayout {
                            spacing: 8
                            Text { text: "Échelle"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 }
                            SpinBox {
                                id: echelle
                                from: 1
                                to: 1000
                                editable: true
                                value: page.objetSelectionne ? Math.round(page.objetSelectionne.echelle) : 100
                                textFromValue: function (v) { return v + " %" }
                                valueFromText: function (t) { return parseInt(t) || 100 }
                                onValueModified: Takumi.echelleObjet(page.selection, value)
                                enabled: !page.enCours
                            }
                        }
                        RowLayout {
                            spacing: 8
                            Bouton { texte: "Rotation d'origine"; actif: !page.enCours; onClique: Takumi.reinitialiserRotation(page.selection) }
                            Bouton { texte: "Dupliquer"; actif: !page.enCours; onClique: Takumi.dupliquerObjet(page.selection) }
                            Bouton { texte: "Retirer"; actif: !page.enCours; onClique: { var id = page.selection; page.selection = -1; Takumi.retirerObjet(id) } }
                        }
                    }

                    // ---------- Réglages ----------
                    Carte {
                        visible: !page.resultat
                        titre: "Réglages"
                        Layout.fillWidth: true
                        enabled: page.moteurDisponible && !page.enCours

                        RowLayout { spacing: 6; Text { text: "Qualité"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 } AideBouton { cle: "qualite" } }
                        ComboBox {
                            Layout.fillWidth: true
                            model: page.prep.qualites || []
                            textRole: "nom"
                            currentIndex: page.indiceDe(page.prep.qualites || [], page.reglages.qualite)
                            onActivated: (i) => page.envoyerReglages({ qualite: page.prep.qualites[i].id })
                        }
                        RowLayout { spacing: 6; Text { text: "Filament"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 } AideBouton { cle: "filament_profil" } }
                        ComboBox {
                            Layout.fillWidth: true
                            model: page.prep.filaments || []
                            textRole: "nom"
                            currentIndex: page.indiceDe(page.prep.filaments || [], page.reglages.filament)
                            onActivated: (i) => page.envoyerReglages({ filament: page.prep.filaments[i].id })
                        }
                        Text {
                            visible: page.filamentChoisi !== null
                            text: page.filamentChoisi ? page.filamentChoisi.matiere + " · buse " + page.filamentChoisi.buse_c + " °C · plateau " + page.filamentChoisi.plateau_c + " °C" + (page.filamentChoisi.bobine ? " · d'après " + page.filamentChoisi.base : "") : ""
                            color: Theme.texteDoux
                            font.pixelSize: Theme.taillePetit
                        }
                        RowLayout {
                            spacing: 6
                            Text { text: "Remplissage"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 }
                            AideBouton { cle: "remplissage" }
                            Item { Layout.fillWidth: true }
                            Text { text: Math.round(remplissage.value) + " %"; color: Theme.texte; font.pixelSize: Theme.tailleTexte }
                        }
                        Slider {
                            id: remplissage
                            Layout.fillWidth: true
                            from: 0
                            to: 100
                            stepSize: 5
                            value: page.reglages.remplissage !== undefined ? page.reglages.remplissage : 15
                            onPressedChanged: if (!pressed) page.envoyerReglages({ remplissage: Math.round(value) })
                        }
                        RowLayout { spacing: 6; Text { text: "Supports"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 } AideBouton { cle: "supports" } }
                        ComboBox {
                            Layout.fillWidth: true
                            readonly property var codes: ["aucun", "auto", "arbre"]
                            model: ["Aucun", "Automatiques", "Arborescents (faciles à retirer)"]
                            currentIndex: Math.max(0, codes.indexOf(page.reglages.supports))
                            onActivated: (i) => page.envoyerReglages({ supports: codes[i] })
                        }
                        RowLayout {
                            spacing: 6
                            CheckBox {
                                text: "Bordure (meilleure adhérence)"
                                checked: !!page.reglages.bordure
                                onToggled: page.envoyerReglages({ bordure: checked })
                            }
                            AideBouton { cle: "bordure" }
                        }
                        RowLayout {
                            spacing: 6
                            CheckBox {
                                text: "Première couche lente (meilleure adhérence)"
                                checked: page.reglages.premiere_couche_lente !== false
                                onToggled: page.envoyerReglages({ premiere_couche_lente: checked })
                            }
                            AideBouton { cle: "premiere_couche" }
                        }
                        Text {
                            visible: !!page.prep.moteur && page.moteurDisponible
                            text: "Profils Flashforge Adventurer 5M, buse 0,4 mm · moteur OrcaSlicer " + (page.prep.moteur ? page.prep.moteur.orca : "")
                            color: Theme.texteDiscret
                            font.pixelSize: Theme.taillePetit
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                    }

                    // ---------- Découper ----------
                    Carte {
                        visible: !page.resultat
                        titre: "Découpage"
                        Layout.fillWidth: true
                        Text {
                            visible: page.probleme !== null && page.objets.length > 0
                            text: page.probleme ? page.probleme.message : ""
                            color: Theme.attention
                            font.pixelSize: Theme.taillePetit + 1
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        RowLayout {
                            visible: page.enCours
                            spacing: 10
                            BusyIndicator { running: page.enCours; implicitWidth: 28; implicitHeight: 28 }
                            Text { text: "Découpage en cours… " + page.secondes + " s"; color: Theme.texte; font.pixelSize: Theme.tailleTexte }
                        }
                        RowLayout {
                            spacing: 8
                            Bouton {
                                visible: !page.enCours
                                Layout.fillWidth: true
                                texte: "Découper"
                                principal: true
                                actif: page.moteurDisponible && page.probleme === null
                                infobulle: "Calculer le fichier d'impression avec ces réglages"
                                onClique: Takumi.decouper()
                            }
                            Bouton { visible: page.enCours; texte: "Annuler"; onClique: Takumi.annulerDecoupe() }
                        }
                    }
                }
            }
        }
    }
}
