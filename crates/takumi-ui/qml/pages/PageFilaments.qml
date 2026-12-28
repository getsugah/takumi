// Onglet « Filaments » : bobines (marque, matière, couleur, profil de découpage et températures
// de l'étiquette), bobine en place, restant estimé et consommation des impressions de Takumi.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import org.takumi

ScrollView {
    id: page
    property var inventaire: ({ bobines: [], active: null, journal: [] })
    property var prep: ({})
    contentWidth: availableWidth
    clip: true

    // Profils de découpage proposés comme base (hors bobines).
    readonly property var profils: (prep.filaments || []).filter(function (f) { return !f.bobine })
    readonly property var matieres: ["PLA", "PETG", "ABS", "ASA", "TPU", "PLA-CF", "PETG-CF", "PA-CF", "Autre"]
    readonly property var couleurs: ["#F4F4F2", "#1E1E1E", "#8A8D91", "#C62828", "#EF6C00", "#F9A825", "#2E7D32", "#1565C0", "#6A1B9A", "#AD1457", "#795548", "#C0A060"]

    function profil(id) {
        for (var i = 0; i < profils.length; i++) if (profils[i].id === id) return profils[i]
        return null
    }
    function nombre(v, d) { return Number(v).toLocaleString(Qt.locale("fr_FR"), "f", d === undefined ? 0 : d) }

    DialogueConfirmation {
        id: confirmationRetrait
        property int idBobine: 0
        onConfirme: Takumi.retirerBobine(idBobine)
    }

    // ---------- Fenêtre d'ajout ou de modification ----------
    Popup {
        id: editeur
        property var b: ({})
        property string erreur: ""
        parent: Overlay.overlay
        x: Math.round((parent.width - width) / 2)
        y: Math.round((parent.height - height) / 2)
        width: Math.min(560, parent.width - 48)
        height: Math.min(implicitHeight, parent.height - 48)
        modal: true
        focus: true
        padding: 24
        closePolicy: Popup.CloseOnEscape
        background: Rectangle { color: Theme.surface; radius: Theme.rayon; border.color: Theme.bordure }
        Overlay.modal: Rectangle { color: Theme.sombre ? "#99000000" : "#55000000" }

        function ouvrir(bobine) {
            var p0 = page.profil("Generic PLA @Flashforge") || page.profils[0] || { id: "", buse_c: 220, plateau_c: 50 }
            b = bobine ? JSON.parse(JSON.stringify(bobine)) : { id: 0, marque: "", nom: "", matiere: "PLA", couleur: "#1E1E1E", profil: p0.id, buse_c: null, plateau_c: null, poids_initial_g: 1000, restant_g: 1000, notes: "" }
            erreur = ""
            champMarque.text = b.marque
            champNom.text = b.nom
            choixMatiere.currentIndex = Math.max(0, page.matieres.indexOf(b.matiere))
            choixProfil.currentIndex = Math.max(0, page.profils.findIndex(function (f) { return f.id === b.profil }))
            caseTemperatures.checked = b.buse_c !== null || b.plateau_c !== null
            var base = page.profil(b.profil) || p0
            champBuse.value = b.buse_c !== null ? b.buse_c : (base.buse_c || 220)
            champPlateau.value = b.plateau_c !== null ? b.plateau_c : (base.plateau_c || 50)
            champPoids.value = Math.round(b.poids_initial_g)
            champRestant.value = Math.round(b.restant_g)
            champNotes.text = b.notes || ""
            open()
        }
        function valider() {
            var r = {
                id: b.id, marque: champMarque.text.trim(), nom: champNom.text.trim(),
                matiere: page.matieres[choixMatiere.currentIndex], couleur: b.couleur,
                profil: page.profils.length > 0 ? page.profils[choixProfil.currentIndex].id : b.profil,
                buse_c: caseTemperatures.checked ? champBuse.value : null,
                plateau_c: caseTemperatures.checked ? champPlateau.value : null,
                poids_initial_g: champPoids.value, restant_g: Math.min(champRestant.value, champPoids.value),
                notes: champNotes.text
            }
            var e = Takumi.enregistrerBobine(JSON.stringify(r))
            if (e === "") close(); else erreur = e
        }

        contentItem: Flickable {
            implicitHeight: formulaire.implicitHeight
            contentHeight: formulaire.implicitHeight
            clip: true
            ColumnLayout {
                id: formulaire
                width: parent.width
                spacing: 10
                Text { text: editeur.b.id ? "Modifier la bobine" : "Nouvelle bobine"; color: Theme.texte; font.pixelSize: Theme.tailleSousTitre; font.weight: Font.DemiBold }
                GridLayout {
                    columns: 2
                    columnSpacing: 12
                    rowSpacing: 6
                    Layout.fillWidth: true
                    Text { text: "Marque"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 }
                    Text { text: "Nom (facultatif)"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 }
                    TextField { id: champMarque; placeholderText: "DEEPLEE"; Layout.fillWidth: true }
                    TextField { id: champNom; placeholderText: "PLA+ rapide noir"; Layout.fillWidth: true }
                    Text { text: "Matière"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 }
                    RowLayout { spacing: 6; Text { text: "Profil de découpage"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 } AideBouton { cle: "filament_profil" } }
                    ComboBox { id: choixMatiere; model: page.matieres; Layout.fillWidth: true }
                    ComboBox {
                        id: choixProfil
                        model: page.profils
                        textRole: "nom"
                        Layout.fillWidth: true
                        onActivated: (i) => {
                            if (!caseTemperatures.checked) {
                                champBuse.value = page.profils[i].buse_c || 220
                                champPlateau.value = page.profils[i].plateau_c || 50
                            }
                        }
                    }
                }
                Text {
                    text: "Pour un filament rapide (« haute vitesse », « HS », « rapid »), choisissez un profil HS PLA ; sinon le profil générique de la même matière."
                    color: Theme.texteDiscret
                    font.pixelSize: Theme.taillePetit
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
                Text { text: "Couleur"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 }
                Flow {
                    Layout.fillWidth: true
                    spacing: 6
                    Repeater {
                        model: page.couleurs
                        Rectangle {
                            required property string modelData
                            width: 26; height: 26; radius: 13
                            color: modelData
                            border.width: editeur.b.couleur === modelData ? 3 : 1
                            border.color: editeur.b.couleur === modelData ? Theme.accent : Theme.bordure
                            TapHandler { onTapped: { var c = JSON.parse(JSON.stringify(editeur.b)); c.couleur = parent.modelData; editeur.b = c } }
                        }
                    }
                }
                CheckBox { id: caseTemperatures; text: "Températures de l'étiquette (sinon celles du profil)" }
                GridLayout {
                    visible: caseTemperatures.checked
                    columns: 2
                    columnSpacing: 12
                    rowSpacing: 6
                    Text { text: "Buse (°C)"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 }
                    Text { text: "Plateau (°C)"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 }
                    SpinBox { id: champBuse; from: 150; to: 300; editable: true }
                    SpinBox { id: champPlateau; from: 0; to: 110; editable: true }
                }
                GridLayout {
                    columns: 2
                    columnSpacing: 12
                    rowSpacing: 6
                    Text { text: "Poids de filament neuf (g)"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 }
                    RowLayout { spacing: 6; Text { text: "Restant (g)"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1 } AideBouton { cle: "restant_estime" } }
                    SpinBox { id: champPoids; from: 1; to: 10000; stepSize: 50; editable: true }
                    SpinBox { id: champRestant; from: 0; to: 10000; stepSize: 10; editable: true }
                }
                TextField { id: champNotes; placeholderText: "Notes (lieu d'achat, séchage…)"; Layout.fillWidth: true }
                Text { visible: editeur.erreur !== ""; text: editeur.erreur; color: Theme.erreur; font.pixelSize: Theme.taillePetit + 1; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                RowLayout {
                    Layout.topMargin: 6
                    Layout.alignment: Qt.AlignRight
                    spacing: 8
                    Bouton { texte: "Annuler"; onClique: editeur.close() }
                    Bouton { texte: "Enregistrer"; principal: true; actif: page.profils.length > 0; onClique: editeur.valider() }
                }
            }
        }
    }

    ColumnLayout {
        width: page.availableWidth
        spacing: Theme.espace

        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: Theme.marge
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            spacing: 12
            ColumnLayout {
                spacing: 4
                Layout.fillWidth: true
                RowLayout {
                    spacing: 8
                    Text { text: "Filaments"; color: Theme.texte; font.pixelSize: Theme.tailleTitre; font.weight: Font.DemiBold }
                    AideBouton { cle: "bobines" }
                }
                Text {
                    text: "Vos bobines, la bobine en place dans l'imprimante et ce qu'il en reste."
                    color: Theme.texteDoux
                    font.pixelSize: Theme.tailleTexte
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }
            Bouton {
                texte: "Ajouter une bobine…"
                principal: page.inventaire.bobines.length === 0
                actif: page.profils.length > 0
                infobulle: page.profils.length > 0 ? "" : "Profils de découpage indisponibles (paquet takumi-orca)"
                onClique: editeur.ouvrir(null)
            }
        }

        Carte {
            visible: page.inventaire.bobines.length === 0
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            titre: "Aucune bobine"
            Text {
                text: "Ajoutez la bobine chargée dans l'imprimante : sa marque, sa matière, le profil de découpage qui lui convient et, si vous les connaissez, les températures de son étiquette. Elle apparaîtra dans la liste des filaments de « Préparer », et Takumi décomptera ce que consomment les impressions qu'il lance."
                color: Theme.texteDoux
                font.pixelSize: Theme.tailleTexte
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }

        Flow {
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            spacing: Theme.espace
            Repeater {
                model: page.inventaire.bobines
                Rectangle {
                    id: carte
                    required property var modelData
                    readonly property var base: page.profil(modelData.profil)
                    width: 320
                    implicitHeight: colonne.implicitHeight + 36
                    radius: Theme.rayon
                    color: Theme.surface
                    border.color: modelData.active ? Theme.succes : Theme.bordure
                    border.width: modelData.active ? 2 : 1
                    ColumnLayout {
                        id: colonne
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 18
                        spacing: 8
                        RowLayout {
                            spacing: 12
                            Layout.fillWidth: true
                            Rectangle { width: 34; height: 34; radius: 17; color: carte.modelData.couleur; border.color: Theme.bordure }
                            ColumnLayout {
                                spacing: 2
                                Layout.fillWidth: true
                                Text { text: carte.modelData.libelle; color: Theme.texte; font.pixelSize: Theme.tailleTexte + 1; font.weight: Font.DemiBold; elide: Text.ElideRight; Layout.fillWidth: true }
                                Text { text: carte.modelData.matiere + " · profil " + (carte.base ? carte.base.nom : "inconnu"); color: Theme.texteDoux; font.pixelSize: Theme.taillePetit; elide: Text.ElideRight; Layout.fillWidth: true }
                            }
                            Rectangle {
                                visible: carte.modelData.active
                                radius: 10
                                color: Theme.succesFond
                                implicitWidth: badge.implicitWidth + 16
                                implicitHeight: badge.implicitHeight + 6
                                Text { id: badge; anchors.centerIn: parent; text: "En place"; color: Theme.succes; font.pixelSize: Theme.taillePetit; font.weight: Font.DemiBold }
                            }
                        }
                        Text {
                            text: "Buse " + (carte.modelData.buse_c !== null ? carte.modelData.buse_c : (carte.base ? carte.base.buse_c : "?")) + " °C · plateau "
                                  + (carte.modelData.plateau_c !== null ? carte.modelData.plateau_c : (carte.base ? carte.base.plateau_c : "?")) + " °C"
                                  + (carte.modelData.buse_c !== null || carte.modelData.plateau_c !== null ? " (étiquette)" : " (profil)")
                            color: Theme.texteDoux
                            font.pixelSize: Theme.taillePetit + 1
                        }
                        Rectangle {
                            Layout.fillWidth: true
                            height: 8
                            radius: 4
                            color: Theme.surfaceAlt
                            Rectangle {
                                height: parent.height
                                radius: 4
                                width: parent.width * Math.min(1, carte.modelData.pourcentage / 100)
                                color: carte.modelData.pourcentage < 10 ? Theme.erreur : (carte.modelData.pourcentage < 25 ? Theme.attention : Theme.indigo)
                            }
                        }
                        Text {
                            text: "≈ " + page.nombre(carte.modelData.restant_g) + " g sur " + page.nombre(carte.modelData.poids_initial_g) + " g (" + carte.modelData.pourcentage + " %)"
                            color: Theme.texte
                            font.pixelSize: Theme.taillePetit + 1
                        }
                        Text {
                            visible: carte.modelData.notes !== ""
                            text: carte.modelData.notes
                            color: Theme.texteDiscret
                            font.pixelSize: Theme.taillePetit
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        RowLayout {
                            spacing: 8
                            Bouton { visible: !carte.modelData.active; texte: "Mettre en place"; infobulle: "C'est la bobine chargée dans l'imprimante"; onClique: Takumi.activerBobine(carte.modelData.id) }
                            Bouton { texte: "Modifier…"; onClique: editeur.ouvrir(carte.modelData) }
                            Bouton {
                                texte: "Retirer"
                                onClique: {
                                    confirmationRetrait.idBobine = carte.modelData.id
                                    confirmationRetrait.ouvrir("Retirer « " + carte.modelData.libelle + " » ?", "La bobine disparaît de la liste (bobine terminée ou donnée). Son historique de consommation est conservé.", "Retirer", [], false, true)
                                }
                            }
                        }
                    }
                }
            }
        }

        Carte {
            visible: page.inventaire.journal.length > 0
            Layout.fillWidth: true
            Layout.leftMargin: Theme.marge
            Layout.rightMargin: Theme.marge
            Layout.bottomMargin: Theme.marge
            titre: "Consommation récente"
            Repeater {
                model: page.inventaire.journal.slice(0, 20)
                RowLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: 12
                    Text { text: new Date(modelData.date * 1000).toLocaleString(Qt.locale("fr_FR"), "dd/MM HH:mm"); color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1; Layout.preferredWidth: 90 }
                    Text { text: modelData.fichier; color: Theme.texte; font.pixelSize: Theme.taillePetit + 1; elide: Text.ElideRight; Layout.fillWidth: true }
                    Text { text: modelData.bobine_libelle; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit + 1; elide: Text.ElideRight; Layout.preferredWidth: 160 }
                    Text {
                        text: "− " + page.nombre(modelData.grammes, 1) + " g" + (modelData.issue === "annulee" ? " (annulée)" : "")
                        color: Theme.texte
                        font.pixelSize: Theme.taillePetit + 1
                        horizontalAlignment: Text.AlignRight
                        Layout.preferredWidth: 120
                    }
                }
            }
        }
        Item { Layout.preferredHeight: Theme.marge }
    }
}
