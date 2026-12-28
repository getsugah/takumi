import QtQuick
import QtQuick.Layouts
import org.takumi

// Libellé + valeur + aide. Une valeur absente s'affiche « Indisponible », jamais inventée.
ColumnLayout {
    id: v
    property string libelle: ""
    property var valeur: null
    property string aide: ""
    property bool ancien: false
    readonly property bool disponible: valeur !== null && valeur !== undefined && valeur !== ""
    spacing: 3

    RowLayout {
        spacing: 5
        Text {
            text: v.libelle
            color: Theme.texteDoux
            font.pixelSize: Theme.taillePetit
        }
        AideBouton { cle: v.aide; visible: v.aide !== ""; implicitWidth: 15; implicitHeight: 15 }
    }
    Text {
        text: v.disponible ? v.valeur : "Indisponible"
        color: v.disponible ? (v.ancien ? Theme.texteDoux : Theme.texte) : Theme.texteDiscret
        font.pixelSize: Theme.tailleTexte + 1
        font.italic: !v.disponible
        Layout.fillWidth: true
        elide: Text.ElideRight
    }
}
