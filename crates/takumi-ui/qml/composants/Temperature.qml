import QtQuick
import QtQuick.Layouts
import org.takumi

// Température réelle en grand, consigne en dessous.
ColumnLayout {
    id: t
    property string libelle: ""
    property var mesure: null     // { actuelle, consigne, texte, consigne_texte } ou null
    property string aide: ""
    property color couleur: Theme.accent
    property bool ancien: false
    spacing: 2

    RowLayout {
        spacing: 6
        Rectangle { width: 8; height: 8; radius: 4; color: t.couleur }
        Text { text: t.libelle; color: Theme.texteDoux; font.pixelSize: Theme.taillePetit }
        AideBouton { cle: t.aide; implicitWidth: 15; implicitHeight: 15 }
    }
    Text {
        text: t.mesure ? t.mesure.texte : "—"
        color: t.mesure ? (t.ancien ? Theme.texteDoux : Theme.texte) : Theme.texteDiscret
        font.pixelSize: Theme.tailleGrand
        font.weight: Font.Light
    }
    Text {
        text: !t.mesure ? "Indisponible"
            : (t.mesure.consigne_texte ? "Consigne " + t.mesure.consigne_texte : "Pas de chauffe demandée")
        color: Theme.texteDoux
        font.pixelSize: Theme.taillePetit
    }
}
