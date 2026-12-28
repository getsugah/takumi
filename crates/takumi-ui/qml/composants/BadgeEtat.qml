import QtQuick
import org.takumi

// Pastille d'état (connexion ou statut de l'imprimante).
Rectangle {
    id: badge
    property string texte: ""
    property string ton: "neutre"   // neutre, succes, information, attention, erreur, accent
    readonly property color couleur: ton === "succes" ? Theme.succes
        : ton === "information" ? Theme.information
        : ton === "attention" ? Theme.attention
        : ton === "erreur" ? Theme.erreur
        : ton === "accent" ? Theme.accent : Theme.texteDoux
    readonly property color fondCouleur: ton === "succes" ? Theme.succesFond
        : ton === "information" ? Theme.informationFond
        : ton === "attention" ? Theme.attentionFond
        : ton === "erreur" ? Theme.erreurFond
        : ton === "accent" ? Theme.accentFond : Theme.surfaceAlt

    implicitWidth: rangee.implicitWidth + 20
    implicitHeight: 26
    radius: 13
    color: fondCouleur
    Accessible.role: Accessible.StaticText
    Accessible.name: texte

    Row {
        id: rangee
        anchors.centerIn: parent
        spacing: 7
        Rectangle {
            width: 7; height: 7; radius: 3.5
            anchors.verticalCenter: parent.verticalCenter
            color: badge.couleur
        }
        Text {
            text: badge.texte
            color: badge.couleur
            font.pixelSize: Theme.taillePetit
            font.weight: Font.DemiBold
        }
    }
}
