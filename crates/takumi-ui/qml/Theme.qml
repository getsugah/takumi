pragma Singleton
import QtQuick

// Identité visuelle de Takumi : papier washi, encre sumi, vermillon (shu) et indigo (ai).
QtObject {
    // Choix de l'utilisateur : "systeme", "clair" ou "sombre".
    property string choix: "systeme"
    readonly property bool sombre: choix === "sombre"
        || (choix === "systeme" && Qt.styleHints.colorScheme === Qt.ColorScheme.Dark)

    readonly property color fond:          sombre ? "#141518" : "#F5F3EE"
    readonly property color surface:       sombre ? "#1E1F23" : "#FFFFFF"
    readonly property color surfaceAlt:    sombre ? "#27292E" : "#EFECE5"
    readonly property color barreLaterale: sombre ? "#18191C" : "#EBE7DF"
    readonly property color bordure:       sombre ? "#33353B" : "#E1DCD2"
    readonly property color texte:         sombre ? "#ECEAE4" : "#1D1C1A"
    readonly property color texteDoux:     sombre ? "#A3A09A" : "#6A665F"
    readonly property color texteDiscret:  sombre ? "#76736D" : "#9A958C"
    readonly property color accent:        sombre ? "#E5615A" : "#B62B2E"
    readonly property color accentFond:    sombre ? "#3B2624" : "#F6E3E1"
    readonly property color indigo:        sombre ? "#7FA3CC" : "#2E4C6D"
    readonly property color indigoFond:    sombre ? "#20303F" : "#E3EAF2"
    readonly property color succes:        sombre ? "#7DB37D" : "#3F6E43"
    readonly property color succesFond:    sombre ? "#21302A" : "#E4EEE2"
    readonly property color attention:     sombre ? "#E0A955" : "#9A5B0B"
    readonly property color attentionFond: sombre ? "#3A2F1E" : "#F8EBD6"
    readonly property color erreur:        sombre ? "#F07A6E" : "#A8201A"
    readonly property color erreurFond:    sombre ? "#40211F" : "#F8DEDB"
    readonly property color information:     sombre ? "#8EB4D6" : "#2F5F82"
    readonly property color informationFond: sombre ? "#1F2E3B" : "#E2ECF4"

    readonly property int rayon: 14
    readonly property int rayonPetit: 8
    readonly property int marge: 24
    readonly property int espace: 16

    readonly property int tailleTitre: 26
    readonly property int tailleSousTitre: 17
    readonly property int tailleTexte: 14
    readonly property int taillePetit: 12
    readonly property int tailleGrand: 34

    function couleurNiveau(niveau) {
        switch (niveau) {
        case "erreur": return erreur
        case "avertissement": return attention
        case "conseil": return succes
        default: return information
        }
    }
    function fondNiveau(niveau) {
        switch (niveau) {
        case "erreur": return erreurFond
        case "avertissement": return attentionFond
        case "conseil": return succesFond
        default: return informationFond
        }
    }
}
