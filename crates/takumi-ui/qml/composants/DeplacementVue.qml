// Déplacement d'une vue 3D au clic droit (glisser), double clic droit pour recentrer.
// Le clic gauche reste à la rotation (OrbitCameraController) et à la sélection.
import QtQuick
import QtQuick3D

Item {
    id: d
    required property Node origine
    required property PerspectiveCamera camera
    // Écart maximal du point visé par rapport au centre de la scène, en mm.
    property real limite: 400
    signal recentrage()

    property vector2d precedent: Qt.vector2d(0, 0)

    function borne(v) { return Math.max(-limite, Math.min(limite, v)) }

    DragHandler {
        target: null
        acceptedButtons: Qt.RightButton
        cursorShape: active ? Qt.ClosedHandCursor : Qt.ArrowCursor
        onActiveChanged: if (active) d.precedent = Qt.vector2d(centroid.position.x, centroid.position.y)
        onCentroidChanged: {
            if (!active)
                return
            var p = Qt.vector2d(centroid.position.x, centroid.position.y)
            var dx = p.x - d.precedent.x
            var dy = p.y - d.precedent.y
            d.precedent = p
            // Millimètres par pixel au niveau du point visé : le modèle suit le pointeur.
            var k = d.camera.position.z * 2 * Math.tan(d.camera.fieldOfView * Math.PI / 360) / Math.max(1, d.height)
            var o = d.origine
            var n = o.position.plus(o.right.times(-dx * k)).plus(o.up.times(dy * k))
            o.position = Qt.vector3d(d.borne(n.x), d.borne(n.y), d.borne(n.z))
        }
    }
    TapHandler {
        acceptedButtons: Qt.RightButton
        onDoubleTapped: d.recentrage()
    }
}
