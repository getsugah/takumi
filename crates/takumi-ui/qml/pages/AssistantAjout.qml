import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import org.takumi

// Assistant d'ajout : recherche sur le réseau ou adresse saisie, puis code d'accès.
// Seules des lectures sont faites pour vérifier l'imprimante.
Carte {
    id: assistant
    titre: "Connecter une imprimante"
    signal termine()

    readonly property var etat: JSON.parse(Takumi.assistant)
    readonly property var resultats: JSON.parse(Takumi.decouverte)

    Connections {
        target: Takumi
        function onAssistantChanged() { if (assistant.etat.succes) assistant.termine() }
    }

    Text {
        text: "Takumi communique directement avec votre imprimante sur le réseau local, sans compte en ligne."
        color: Theme.texteDoux
        font.pixelSize: Theme.tailleTexte
        wrapMode: Text.WordWrap
        Layout.fillWidth: true
    }

    // Étape 1 : trouver l'imprimante
    RowLayout {
        Layout.topMargin: 6
        spacing: 8
        Text { text: "1. Trouver l'imprimante"; color: Theme.texte; font.pixelSize: Theme.tailleTexte + 1; font.weight: Font.DemiBold }
        AideBouton { cle: "adresse_ip" }
    }
    RowLayout {
        spacing: 10
        Bouton {
            texte: Takumi.decouverteEnCours ? "Recherche en cours…" : "Rechercher sur le réseau"
            actif: !Takumi.decouverteEnCours
            onClique: Takumi.lancerDecouverte()
        }
        Text {
            text: "ou saisissez son adresse IP ci-dessous."
            color: Theme.texteDoux
            font.pixelSize: Theme.taillePetit + 1
        }
    }
    Repeater {
        model: assistant.resultats.imprimantes || []
        delegate: Rectangle {
            required property var modelData
            Layout.fillWidth: true
            // Hauteur d'après le contenu : le bouton est plus haut qu'une ligne de texte.
            implicitHeight: ligne.implicitHeight + 16
            radius: Theme.rayonPetit
            color: champAdresse.text === modelData.adresse ? Theme.indigoFond : Theme.surfaceAlt
            border.color: champAdresse.text === modelData.adresse ? Theme.indigo : "transparent"
            RowLayout {
                id: ligne
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                anchors.leftMargin: 12
                anchors.rightMargin: 8
                spacing: 12
                Text { text: modelData.adresse; color: Theme.texte; font.pixelSize: Theme.tailleTexte; font.weight: Font.DemiBold }
                Text {
                    text: "N° de série " + modelData.numero_serie + (modelData.firmware ? " · firmware " + modelData.firmware : "")
                    color: Theme.texteDoux
                    font.pixelSize: Theme.taillePetit
                    Layout.fillWidth: true
                }
                Text { visible: modelData.deja_enregistree; text: "Déjà enregistrée"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit }
                Bouton { texte: "Choisir"; onClique: champAdresse.text = modelData.adresse }
            }
        }
    }
    Text {
        visible: !Takumi.decouverteEnCours && assistant.resultats.imprimantes !== undefined && assistant.resultats.imprimantes.length === 0
        text: assistant.resultats.erreur
            ? "La recherche a échoué : " + assistant.resultats.erreur
            : "Aucune imprimante n'a répondu. Vérifiez qu'elle est allumée et connectée au même réseau, ou saisissez son adresse IP (menu réseau de l'imprimante)."
        color: Theme.attention
        font.pixelSize: Theme.taillePetit + 1
        wrapMode: Text.WordWrap
        Layout.fillWidth: true
    }
    ColumnLayout {
        spacing: 4
        Text { text: "Adresse IP"; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit }
        TextField {
            id: champAdresse
            placeholderText: "par exemple 192.168.1.79"
            Layout.preferredWidth: 280
            color: Theme.texte
            placeholderTextColor: Theme.texteDiscret
            background: Rectangle { radius: Theme.rayonPetit; color: Theme.surface; border.color: champAdresse.activeFocus ? Theme.indigo : Theme.bordure; border.width: champAdresse.activeFocus ? 2 : 1 }
            Accessible.name: "Adresse IP de l'imprimante"
        }
    }

    // Étape 2 : code d'accès
    RowLayout {
        Layout.topMargin: 10
        spacing: 8
        Text { text: "2. Code d'accès"; color: Theme.texte; font.pixelSize: Theme.tailleTexte + 1; font.weight: Font.DemiBold }
        AideBouton { cle: "code_acces" }
    }
    Text {
        text: "Sur l'écran de l'imprimante, ouvrez les réglages réseau : le code de 8 caractères apparaît sous le nom « Printer ID ». Selon le firmware, il faut d'abord activer le mode réseau local uniquement."
        color: Theme.texteDoux
        font.pixelSize: Theme.taillePetit + 1
        wrapMode: Text.WordWrap
        Layout.fillWidth: true
    }
    RowLayout {
        spacing: 6
        Text { text: "En savoir plus sur le mode réseau local"; color: Theme.indigo; font.pixelSize: Theme.taillePetit }
        AideBouton { cle: "mode_lan"; implicitWidth: 15; implicitHeight: 15 }
    }
    TextField {
        id: champCode
        placeholderText: "Printer ID, par exemple a1b2c3d4"
        echoMode: TextInput.Password
        Layout.preferredWidth: 280
        color: Theme.texte
        placeholderTextColor: Theme.texteDiscret
        background: Rectangle { radius: Theme.rayonPetit; color: Theme.surface; border.color: champCode.activeFocus ? Theme.indigo : Theme.bordure; border.width: champCode.activeFocus ? 2 : 1 }
        Accessible.name: "Code d'accès de l'imprimante"
        onAccepted: boutonConnecter.clique()
    }

    RowLayout {
        Layout.topMargin: 8
        spacing: 12
        Bouton {
            id: boutonConnecter
            texte: assistant.etat.en_cours ? "Vérification…" : "Connecter"
            principal: true
            actif: !assistant.etat.en_cours
            onClique: Takumi.ajouterImprimante(champAdresse.text, champCode.text)
        }
        Text {
            text: assistant.etat.message
            visible: text !== ""
            color: assistant.etat.succes ? Theme.succes : (assistant.etat.en_cours ? Theme.texteDoux : Theme.erreur)
            font.pixelSize: Theme.taillePetit + 1
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
    }
    Text {
        text: "La vérification ne fait que lire l'identité de l'imprimante : aucun mouvement, aucune chauffe. Le code est conservé sur cet ordinateur, dans un fichier lisible par vous seul."
        color: Theme.texteDiscret
        font.pixelSize: Theme.taillePetit
        wrapMode: Text.WordWrap
        Layout.fillWidth: true
    }
}
