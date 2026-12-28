import QtQuick
import org.takumi

// Bouton sobre. `principal` : fond vermillon ; sinon contour discret.
Rectangle {
    id: bouton
    property string texte: ""
    property bool principal: false
    property bool actif: true
    property string infobulle: ""
    signal clique()

    implicitWidth: etiquette.implicitWidth + 32
    implicitHeight: 38
    radius: Theme.rayonPetit
    opacity: actif ? 1 : 0.45
    color: principal ? (zone.pressed ? Qt.darker(Theme.accent, 1.15) : Theme.accent)
                     : (zone.containsMouse && actif ? Theme.surfaceAlt : Theme.surface)
    border.color: principal ? "transparent" : (activeFocus ? Theme.indigo : Theme.bordure)
    border.width: activeFocus ? 2 : 1
    activeFocusOnTab: actif

    Accessible.role: Accessible.Button
    Accessible.name: texte
    Accessible.description: infobulle

    Text {
        id: etiquette
        anchors.centerIn: parent
        text: bouton.texte
        color: bouton.principal ? "#FFFFFF" : Theme.texte
        font.pixelSize: Theme.tailleTexte
        font.weight: Font.Medium
    }
    MouseArea {
        id: zone
        anchors.fill: parent
        hoverEnabled: true
        enabled: bouton.actif
        cursorShape: Qt.PointingHandCursor
        onClicked: bouton.clique()
    }
    Keys.onReturnPressed: if (actif) clique()
    Keys.onSpacePressed: if (actif) clique()
}
