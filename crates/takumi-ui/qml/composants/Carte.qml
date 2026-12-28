import QtQuick
import QtQuick.Layouts
import org.takumi

// Carte : surface arrondie avec titre facultatif et aide pédagogique.
Rectangle {
    id: carte
    property string titre: ""
    property string aide: ""
    default property alias contenu: colonne.data
    property int remplissage: 20

    color: Theme.surface
    radius: Theme.rayon
    border.color: Theme.bordure
    border.width: 1
    implicitHeight: colonne.implicitHeight + 2 * remplissage
    implicitWidth: colonne.implicitWidth + 2 * remplissage

    ColumnLayout {
        id: colonne
        anchors.fill: parent
        anchors.margins: carte.remplissage
        spacing: 12

        RowLayout {
            visible: carte.titre !== ""
            Layout.fillWidth: true
            spacing: 6
            Text {
                text: carte.titre
                color: Theme.texte
                font.pixelSize: Theme.tailleSousTitre
                font.weight: Font.DemiBold
            }
            AideBouton { cle: carte.aide; visible: carte.aide !== "" }
            Item { Layout.fillWidth: true }
        }
    }
}
