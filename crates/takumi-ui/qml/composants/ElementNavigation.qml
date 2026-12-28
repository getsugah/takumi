import QtQuick
import QtQuick.Layouts
import org.takumi

// Entrée de la barre latérale. Les sections pas encore développées sont affichées mais
// désactivées, avec la mention « Bientôt » : rien de fictif n'est proposé.
Rectangle {
    id: e
    property string texte: ""
    property string symbole: ""
    property bool selectionne: false
    property bool disponible: true
    signal choisi()

    Layout.fillWidth: true
    implicitHeight: 40
    radius: Theme.rayonPetit
    color: selectionne ? Theme.surface : (zone.containsMouse && disponible ? Qt.rgba(0, 0, 0, Theme.sombre ? 0.0 : 0.03) : "transparent")
    border.color: activeFocus ? Theme.indigo : (selectionne ? Theme.bordure : "transparent")
    border.width: activeFocus ? 2 : 1
    activeFocusOnTab: disponible

    Accessible.role: Accessible.PageTab
    Accessible.name: texte + (disponible ? "" : " (bientôt disponible)")
    Accessible.checked: selectionne

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 10
        spacing: 10
        Text {
            text: e.symbole
            color: e.selectionne ? Theme.accent : (e.disponible ? Theme.texteDoux : Theme.texteDiscret)
            font.pixelSize: 15
            Layout.preferredWidth: 18
            horizontalAlignment: Text.AlignHCenter
        }
        Text {
            text: e.texte
            color: e.disponible ? Theme.texte : Theme.texteDiscret
            font.pixelSize: Theme.tailleTexte
            font.weight: e.selectionne ? Font.DemiBold : Font.Normal
            Layout.fillWidth: true
        }
        Text {
            visible: !e.disponible
            text: "Bientôt"
            color: Theme.texteDiscret
            font.pixelSize: 10
        }
    }
    MouseArea {
        id: zone
        anchors.fill: parent
        hoverEnabled: true
        enabled: e.disponible
        cursorShape: Qt.PointingHandCursor
        onClicked: e.choisi()
    }
    Keys.onReturnPressed: if (disponible) choisi()
    Keys.onSpacePressed: if (disponible) choisi()
}
