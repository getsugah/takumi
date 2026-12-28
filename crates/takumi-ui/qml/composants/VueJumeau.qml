// Scène 3D du jumeau : plateau 220 × 220 mm, couches imprimées, couche en cours, reste à
// imprimer en transparence et position de la buse. Repère : (x, z, −y) de l'imprimante.
import QtQuick
import QtQuick3D
import QtQuick3D.Helpers
import org.takumi

Item {
    id: racine
    property var jumeau: ({})
    // Maillage affiché : jumeau de l'impression par défaut, aperçu d'un découpage sinon.
    property var donnees: Takumi.jumeauDonnees
    readonly property bool avecModele: jumeau.phase !== undefined && jumeau.phase !== "aucun"
    readonly property real cx: avecModele ? (jumeau.min[0] + jumeau.max[0]) / 2 : 0
    readonly property real cy: avecModele ? (jumeau.min[1] + jumeau.max[1]) / 2 : 0
    readonly property real hauteur: avecModele ? jumeau.max[2] : 0
    readonly property real taille: avecModele ? Math.max(jumeau.max[0] - jumeau.min[0], jumeau.max[1] - jumeau.min[1], hauteur, 20) : 220

    function recentrer() {
        origine.position = Qt.binding(function () { return Qt.vector3d(racine.cx, racine.hauteur / 2, -racine.cy) })
        origine.eulerRotation = Qt.vector3d(-35, 30, 0)
        camera.position = Qt.vector3d(0, 0, racine.taille * 2.2 + 40)
    }
    onTailleChanged: recentrer()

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
            position: Qt.vector3d(racine.cx, racine.hauteur / 2, -racine.cy)
            eulerRotation: Qt.vector3d(-35, 30, 0)
            PerspectiveCamera {
                id: camera
                position: Qt.vector3d(0, 0, racine.taille * 2.2 + 40)
                clipNear: 1
                clipFar: 5000
            }
        }

        DirectionalLight { eulerRotation: Qt.vector3d(-50, 35, 0); brightness: 1.0; ambientColor: Qt.rgba(0.35, 0.35, 0.37, 1) }
        DirectionalLight { eulerRotation: Qt.vector3d(-20, -140, 0); brightness: 0.45 }

        // Plateau (220 × 220 mm, origine au centre comme l'Adventurer 5M)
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

        // Couches imprimées
        Model {
            visible: racine.avecModele
            geometry: GeometrieTrajets { donnees: racine.donnees; debut: 0; fin: racine.jumeau.imprime || 0 }
            materials: PrincipledMaterial { baseColor: "#D9772B"; roughness: 0.55; cullMode: Material.NoCulling }
        }
        // Couche en cours
        Model {
            visible: racine.avecModele
            geometry: GeometrieTrajets { donnees: racine.donnees; debut: racine.jumeau.imprime || 0; fin: racine.jumeau.courant || 0 }
            materials: PrincipledMaterial { baseColor: "#FFC24D"; emissiveFactor: Qt.vector3d(0.35, 0.25, 0.05); roughness: 0.4; cullMode: Material.NoCulling }
        }
        // Reste à imprimer
        Model {
            visible: racine.avecModele
            geometry: GeometrieTrajets { donnees: racine.donnees; debut: racine.jumeau.courant || 0; fin: racine.jumeau.total || 0 }
            materials: PrincipledMaterial {
                baseColor: Theme.sombre ? "#9AA3AD" : "#5F6B78"
                opacity: 0.09
                alphaMode: PrincipledMaterial.Blend
                depthDrawMode: Material.NeverDepthDraw
                cullMode: Material.NoCulling
            }
        }
    }

    // Buse, dessinée par-dessus la scène (vue superposée, même caméra) : sinon les couches
    // transparentes du reste à imprimer, empilées, la masquent.
    View3D {
        anchors.fill: vue
        environment: SceneEnvironment { backgroundMode: SceneEnvironment.Transparent; antialiasingMode: SceneEnvironment.MSAA }
        camera: cameraBuse
        PerspectiveCamera {
            id: cameraBuse
            position: camera.scenePosition
            rotation: camera.sceneRotation
            fieldOfView: camera.fieldOfView
            clipNear: camera.clipNear
            clipFar: camera.clipFar
        }
        DirectionalLight { eulerRotation: Qt.vector3d(-50, 35, 0); ambientColor: Qt.rgba(0.4, 0.4, 0.42, 1) }
        Model {
            readonly property var p: racine.jumeau.buse || [0, 0, 0]
            visible: !!racine.jumeau.buse && ["impression", "pause", "preparation"].indexOf(racine.jumeau.phase) >= 0
            // Cône primitif : base en y = 0, pointe en y = 100 ; retourné, pointe sur la buse.
            source: "#Cone"
            position: Qt.vector3d(p[0], p[1] + 10, p[2])
            eulerRotation: Qt.vector3d(180, 0, 0)
            scale: Qt.vector3d(0.07, 0.1, 0.07)
            materials: PrincipledMaterial { baseColor: Theme.indigo; metalness: 0.3; roughness: 0.35; cullMode: Material.NoCulling }
        }
    }

    OrbitCameraController {
        anchors.fill: vue
        origin: origine
        camera: camera
        panEnabled: false
    }
    DeplacementVue {
        anchors.fill: vue
        origine: origine
        camera: camera
        onRecentrage: racine.recentrer()
    }
}
