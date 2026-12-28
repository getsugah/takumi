import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import org.takumi

// Bouton « ? » : info-bulle au survol (terme technique), explication complète au clic,
// à la touche Entrée ou à la barre d'espace. Accessible au clavier (Tab).
Rectangle {
    id: bouton
    property string cle: ""
    readonly property var entree: cle !== "" ? JSON.parse(Takumi.aide(cle)) : null

    implicitWidth: 18
    implicitHeight: 18
    radius: 9
    color: zone.containsMouse || activeFocus ? Theme.indigoFond : "transparent"
    border.color: activeFocus ? Theme.indigo : Theme.texteDiscret
    border.width: activeFocus ? 2 : 1
    activeFocusOnTab: entree !== null
    visible: entree !== null

    Accessible.role: Accessible.Button
    Accessible.name: entree ? "Aide : " + entree.libelle : ""
    Accessible.description: entree ? entree.explication : ""

    Text {
        anchors.centerIn: parent
        text: "?"
        color: bouton.activeFocus ? Theme.indigo : Theme.texteDoux
        font.pixelSize: 11
        font.weight: Font.DemiBold
    }

    MouseArea {
        id: zone
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: fenetre.open()
    }
    Keys.onReturnPressed: fenetre.open()
    Keys.onEnterPressed: fenetre.open()
    Keys.onSpacePressed: fenetre.open()

    ToolTip {
        visible: zone.containsMouse && !fenetre.visible && bouton.entree !== null
        delay: 400
        text: bouton.entree ? bouton.entree.libelle + " — " + bouton.entree.terme : ""
    }

    Popup {
        id: fenetre
        parent: Overlay.overlay
        x: Math.round((parent.width - width) / 2)
        y: Math.round((parent.height - height) / 2)
        width: Math.min(480, parent.width - 48)
        modal: true
        focus: true
        padding: 24
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: Rectangle { color: Theme.surface; radius: Theme.rayon; border.color: Theme.bordure }
        Overlay.modal: Rectangle { color: Theme.sombre ? "#99000000" : "#55000000" }

        contentItem: ColumnLayout {
            spacing: 10
            Text {
                text: bouton.entree ? bouton.entree.libelle : ""
                color: Theme.texte
                font.pixelSize: Theme.tailleSousTitre + 2
                font.weight: Font.DemiBold
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
            }
            Text {
                text: bouton.entree ? bouton.entree.terme : ""
                color: Theme.indigo
                font.pixelSize: Theme.taillePetit
                font.italic: true
                Layout.fillWidth: true
            }
            Repeater {
                model: bouton.entree ? [
                    { titre: "", texte: bouton.entree.explication },
                    { titre: "À quoi ça sert", texte: bouton.entree.utilite || "" },
                    { titre: "Quand s'en préoccuper", texte: bouton.entree.quand_agir || "" },
                    { titre: "Précautions", texte: bouton.entree.risques || "" },
                    { titre: "Valeur de référence", texte: bouton.entree.valeur_reference || "" }
                ].filter(function (s) { return s.texte !== "" }) : []
                delegate: ColumnLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: 2
                    Text {
                        visible: modelData.titre !== ""
                        text: modelData.titre
                        color: Theme.texteDoux
                        font.pixelSize: Theme.taillePetit
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: modelData.texte
                        color: Theme.texte
                        font.pixelSize: Theme.tailleTexte
                        wrapMode: Text.WordWrap
                        lineHeight: 1.25
                        Layout.fillWidth: true
                    }
                }
            }
            Bouton {
                texte: "Compris"
                Layout.alignment: Qt.AlignRight
                onClique: fenetre.close()
            }
        }
        onClosed: bouton.forceActiveFocus()
    }
}
