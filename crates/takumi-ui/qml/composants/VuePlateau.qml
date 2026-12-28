// Plateau de préparation en 3D : objets à imprimer, sélection d'un clic, déplacement en
// glissant. Repère de la scène : (x, z, −y) de l'imprimante, origine au centre du plateau.
import QtQuick
import QtQuick3D
import QtQuick3D.Helpers
import org.takumi

Item {
    id: racine
    property var objets: []
    property int selection: -1
    signal selectionner(int id)

    // Identifiants des objets : ne change que si la liste change (pas à chaque déplacement),
    // pour ne pas recréer les maillages.
    property var ids: []
    onObjetsChanged: {
        var n = objets.map(function (o) { return o.id })
        if (JSON.stringify(n) !== JSON.stringify(ids)) ids = n
    }
    function objetPar(id) {
        for (var i = 0; i < objets.length; i++) if (objets[i].id === id) return objets[i]
        return null
    }

    // Glissement en cours
    property int glisse: -1
    property real gx: 0
    property real gy: 0
    property real decalageX: 0
    property real decalageY: 0

    // Point du plateau (z = 0 de l'imprimante) sous le pointeur.
    function surPlateau(x, y) {
        var a = vue.mapTo3DScene(Qt.vector3d(x, y, 0))
        var b = vue.mapTo3DScene(Qt.vector3d(x, y, 100))
        var dy = b.y - a.y
        if (Math.abs(dy) < 1e-6) return null
        var t = -a.y / dy
        return { x: a.x + t * (b.x - a.x), y: -(a.z + t * (b.z - a.z)) }
    }

    function horsPlateau(o, x, y) {
        var e = o.etendue
        return x + e.min_x < -110.05 || x + e.max_x > 110.05 || y + e.min_y < -110.05 || y + e.max_y > 110.05 || e.hauteur > 220.05
    }

    View3D {
        id: vue
        anchors.fill: parent
        environment: SceneEnvironment {
            clearColor: Theme.surfaceAlt
            backgroundMode: SceneEnvironment.Color
            antialiasingMode: SceneEnvironment.MSAA
            antialiasingQuality: SceneEnvironment.High
        }

        Node {
            id: origine
            position: Qt.vector3d(0, 20, 0)
            eulerRotation: Qt.vector3d(-38, 25, 0)
            PerspectiveCamera {
                id: camera
                position: Qt.vector3d(0, 0, 430)
                clipNear: 1
                clipFar: 5000
            }
        }

        DirectionalLight { eulerRotation: Qt.vector3d(-50, 35, 0); brightness: 1.0; ambientColor: Qt.rgba(0.35, 0.35, 0.37, 1) }
        DirectionalLight { eulerRotation: Qt.vector3d(-20, -140, 0); brightness: 0.45 }

        Model {
            source: "#Rectangle"
            eulerRotation.x: -90
            scale: Qt.vector3d(2.2, 2.2, 1)
            position.y: -0.05
            materials: PrincipledMaterial { baseColor: Theme.sombre ? "#3A3C42" : "#C9C5BD"; roughness: 0.9 }
        }
        Repeater3D {
            model: 11
            Model {
                required property int index
                source: "#Cube"
                position: Qt.vector3d(-110 + index * 22, 0.01, 0)
                scale: Qt.vector3d(0.002, 0.0002, 2.2)
                materials: PrincipledMaterial { baseColor: Theme.sombre ? "#4A4D55" : "#B3AEA5"; lighting: PrincipledMaterial.NoLighting }
            }
        }
        Repeater3D {
            model: 11
            Model {
                required property int index
                source: "#Cube"
                position: Qt.vector3d(0, 0.01, -110 + index * 22)
                scale: Qt.vector3d(2.2, 0.0002, 0.002)
                materials: PrincipledMaterial { baseColor: Theme.sombre ? "#4A4D55" : "#B3AEA5"; lighting: PrincipledMaterial.NoLighting }
            }
        }

        Repeater3D {
            model: racine.ids
            Node {
                id: noeud
                required property var modelData
                readonly property var o: racine.objetPar(modelData)
                readonly property bool enGlissement: racine.glisse === modelData
                readonly property real px: o ? (enGlissement ? racine.gx : o.x) : 0
                readonly property real py: o ? (enGlissement ? racine.gy : o.y) : 0
                readonly property bool hors: o ? racine.horsPlateau(o, px, py) : false
                readonly property real s: o ? o.echelle / 100 : 1
                visible: o !== null
                position: Qt.vector3d(px, o ? o.dz : 0, -py)
                rotation: o ? Qt.quaternion(o.q[0], o.q[1], o.q[2], o.q[3]) : Qt.quaternion(1, 0, 0, 0)
                scale: Qt.vector3d(s, s, s)
                Model {
                    property int idObjet: noeud.modelData
                    pickable: true
                    geometry: GeometrieTrajets { donnees: Takumi.maillageObjet(noeud.modelData); debut: 0; fin: 2147483647 }
                    materials: PrincipledMaterial {
                        baseColor: noeud.hors ? Theme.erreur : (racine.selection === noeud.modelData ? "#D9772B" : (Theme.sombre ? "#8FA3B8" : "#6F8296"))
                        roughness: 0.6
                        cullMode: Material.NoCulling
                    }
                }
            }
        }
    }

    OrbitCameraController {
        anchors.fill: vue
        origin: origine
        camera: camera
        panEnabled: false
    }

    // Clic sur un objet : sélection et déplacement ; ailleurs, l'événement passe à la caméra.
    MouseArea {
        anchors.fill: vue
        acceptedButtons: Qt.LeftButton
        onPressed: (m) => {
            var r = vue.pick(m.x, m.y)
            if (r.objectHit && r.objectHit.idObjet !== undefined) {
                var id = r.objectHit.idObjet
                racine.selectionner(id)
                var o = racine.objetPar(id)
                var p = racine.surPlateau(m.x, m.y)
                if (o && p) {
                    racine.decalageX = o.x - p.x
                    racine.decalageY = o.y - p.y
                    racine.gx = o.x
                    racine.gy = o.y
                    racine.glisse = id
                }
                m.accepted = true
            } else {
                racine.selectionner(-1)
                m.accepted = false
            }
        }
        onPositionChanged: (m) => {
            if (racine.glisse < 0) return
            var p = racine.surPlateau(m.x, m.y)
            if (p) {
                racine.gx = Math.max(-200, Math.min(200, p.x + racine.decalageX))
                racine.gy = Math.max(-200, Math.min(200, p.y + racine.decalageY))
            }
        }
        onReleased: {
            if (racine.glisse < 0) return
            var id = racine.glisse
            var o = racine.objetPar(id)
            if (o && (Math.abs(o.x - racine.gx) > 0.01 || Math.abs(o.y - racine.gy) > 0.01))
                Takumi.deplacerObjet(id, racine.gx, racine.gy)
            racine.glisse = -1
        }
    }

    // Clic droit : déplacer la vue ; double clic droit : vue d'origine.
    DeplacementVue {
        anchors.fill: vue
        origine: origine
        camera: camera
        onRecentrage: {
            origine.position = Qt.vector3d(0, 20, 0)
            origine.eulerRotation = Qt.vector3d(-38, 25, 0)
            camera.position = Qt.vector3d(0, 0, 430)
        }
    }
}
