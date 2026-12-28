import QtQuick
import QtQuick.Layouts
import org.takumi

// Message d'information, de conseil, d'avertissement ou d'erreur.
Rectangle {
    id: a
    property var alerte: ({})
    // Bouton facultatif sous le texte (ex. « Effacer et réessayer »).
    property string action: ""
    property string actionInfobulle: ""
    signal actionCliquee()
    readonly property string niveau: alerte.niveau || "information"
    readonly property var libelles: ({ information: "Information", conseil: "Conseil", avertissement: "Avertissement", erreur: "Erreur" })

    color: Theme.fondNiveau(niveau)
    radius: Theme.rayonPetit
    implicitHeight: contenu.implicitHeight + 24
    Accessible.role: Accessible.AlertMessage
    Accessible.name: (libelles[niveau] || "") + " : " + (alerte.titre || "") + ". " + (alerte.texte || "")

    Rectangle {
        width: 4
        anchors { left: parent.left; top: parent.top; bottom: parent.bottom; margins: 8 }
        radius: 2
        color: Theme.couleurNiveau(a.niveau)
    }
    ColumnLayout {
        id: contenu
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
        anchors.leftMargin: 22
        anchors.rightMargin: 14
        spacing: 3
        RowLayout {
            spacing: 6
            Text {
                text: a.alerte.titre || ""
                color: Theme.couleurNiveau(a.niveau)
                font.pixelSize: Theme.tailleTexte
                font.weight: Font.DemiBold
            }
            AideBouton { cle: a.alerte.aide || ""; implicitWidth: 15; implicitHeight: 15 }
        }
        Text {
            text: a.alerte.texte || ""
            color: Theme.texte
            font.pixelSize: Theme.taillePetit + 1
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
        Bouton {
            visible: a.action !== ""
            Layout.topMargin: 4
            texte: a.action
            infobulle: a.actionInfobulle
            onClique: a.actionCliquee()
        }
    }
}
