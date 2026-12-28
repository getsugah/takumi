import QtQuick
import org.takumi

// Graphique des températures mesurées (traits pleins) et des consignes (pointillés).
// `points` : [[secondes avant maintenant, buse, consigne buse, plateau, consigne plateau], …]
Canvas {
    id: g
    property var points: []
    property real fenetre: 30 * 60   // secondes affichées au maximum

    implicitHeight: 180
    onPointsChanged: requestPaint()
    onWidthChanged: requestPaint()
    Connections { target: Theme; function onSombreChanged() { g.requestPaint() } }

    Accessible.role: Accessible.Chart
    Accessible.name: "Historique des températures de la buse et du plateau"

    onPaint: {
        var ctx = getContext("2d")
        ctx.reset()
        var gauche = 40, bas = 22, haut = 8, droite = 8
        var l = width - gauche - droite, h = height - haut - bas
        if (l <= 0 || h <= 0) return

        var duree = 60
        var max = 50
        for (var i = 0; i < points.length; i++) {
            duree = Math.max(duree, -points[i][0])
            for (var k = 1; k < 5; k++) if (points[i][k] !== null) max = Math.max(max, points[i][k])
        }
        duree = Math.min(duree, fenetre)
        max = Math.ceil((max + 10) / 50) * 50

        function x(t) { return gauche + l * (1 + t / duree) }
        function y(v) { return haut + h * (1 - v / max) }

        ctx.font = "11px sans-serif"
        ctx.fillStyle = Theme.texteDiscret
        ctx.strokeStyle = Theme.bordure
        ctx.lineWidth = 1
        for (var v = 0; v <= max; v += 50) {
            ctx.beginPath(); ctx.moveTo(gauche, y(v)); ctx.lineTo(gauche + l, y(v)); ctx.stroke()
            ctx.fillText(v + "°", 4, y(v) + 4)
        }
        var minutes = Math.round(duree / 60)
        ctx.fillText(minutes > 0 ? "il y a " + minutes + " min" : "il y a " + Math.round(duree) + " s", gauche, height - 5)
        ctx.fillText("maintenant", gauche + l - 62, height - 5)

        function courbe(indice, couleur, pointille) {
            ctx.strokeStyle = couleur
            ctx.lineWidth = pointille ? 1.2 : 2
            ctx.setLineDash(pointille ? [4, 4] : [])
            ctx.beginPath()
            var commence = false
            for (var i = 0; i < points.length; i++) {
                var p = points[i]
                if (p[indice] === null || -p[0] > duree) { commence = false; continue }
                if (!commence) { ctx.moveTo(x(p[0]), y(p[indice])); commence = true }
                else ctx.lineTo(x(p[0]), y(p[indice]))
            }
            ctx.stroke()
            ctx.setLineDash([])
        }
        courbe(2, Theme.accent, true)
        courbe(4, Theme.indigo, true)
        courbe(1, Theme.accent, false)
        courbe(3, Theme.indigo, false)

        if (points.length < 2) {
            ctx.fillStyle = Theme.texteDoux
            ctx.font = "13px sans-serif"
            ctx.fillText("Le graphique se remplit au fil des mesures…", gauche + 12, haut + h / 2)
        }
    }
}
