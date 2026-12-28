import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import org.takumi

// Confirmation humaine obligatoire avant toute action sur l'imprimante.
// `verifications` : points à cocher avant que le bouton de confirmation soit actif.
Popup {
    id: d
    property string titre: ""
    property string texte: ""
    property string libelleConfirmer: "Confirmer"
    property bool dangereux: false
    property var verifications: []
    property bool optionNivellement: false
    property alias nivellement: caseNivellement.checked
    property int cochees: 0
    signal confirme()

    parent: Overlay.overlay
    x: Math.round((parent.width - width) / 2)
    y: Math.round((parent.height - height) / 2)
    width: Math.min(520, parent.width - 48)
    modal: true
    focus: true
    padding: 24
    closePolicy: Popup.CloseOnEscape
    background: Rectangle { color: Theme.surface; radius: Theme.rayon; border.color: Theme.bordure }
    Overlay.modal: Rectangle { color: Theme.sombre ? "#99000000" : "#55000000" }
    onAboutToShow: { cochees = 0; caseNivellement.checked = true }

    function ouvrir(titre_, texte_, confirmer_, verifications_, nivellement_, dangereux_) {
        titre = titre_
        texte = texte_
        libelleConfirmer = confirmer_
        verifications = verifications_ || []
        optionNivellement = nivellement_ || false
        dangereux = dangereux_ || false
        open()
    }

    contentItem: ColumnLayout {
        spacing: 12
        Text {
            text: d.titre
            color: Theme.texte
            font.pixelSize: Theme.tailleSousTitre + 2
            font.weight: Font.DemiBold
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
        Text {
            text: d.texte
            color: Theme.texte
            font.pixelSize: Theme.tailleTexte
            wrapMode: Text.WordWrap
            lineHeight: 1.25
            Layout.fillWidth: true
        }
        Repeater {
            model: d.verifications
            delegate: CheckBox {
                required property var modelData
                text: modelData
                font.pixelSize: Theme.tailleTexte
                checked: false
                onCheckedChanged: d.cochees += checked ? 1 : -1
                Layout.fillWidth: true
                contentItem: Text {
                    text: parent.text
                    color: Theme.texte
                    font: parent.font
                    wrapMode: Text.WordWrap
                    leftPadding: parent.indicator.width + 8
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
        RowLayout {
            visible: d.optionNivellement
            spacing: 6
            CheckBox {
                id: caseNivellement
                checked: true
                text: "Nivellement automatique avant l'impression"
                contentItem: Text {
                    text: parent.text
                    color: Theme.texte
                    font.pixelSize: Theme.tailleTexte
                    leftPadding: parent.indicator.width + 8
                    verticalAlignment: Text.AlignVCenter
                }
            }
            AideBouton { cle: "preparation" }
        }
        RowLayout {
            Layout.topMargin: 6
            Layout.alignment: Qt.AlignRight
            spacing: 10
            Bouton { texte: "Annuler"; onClique: d.close() }
            Bouton {
                texte: d.libelleConfirmer
                principal: true
                actif: d.cochees >= d.verifications.length
                infobulle: actif ? "" : "Cochez toutes les vérifications"
                onClique: { d.close(); d.confirme() }
            }
        }
    }
}
