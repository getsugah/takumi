// SPDX-License-Identifier: AGPL-3.0-or-later
#include "geometrie_trajets.h"

#include <QtGui/QVector3D>
#include <algorithm>
#include <cstring>

namespace {
constexpr int OCTETS_PAR_SOMMET = 6 * sizeof(float);
}

GeometrieTrajets::GeometrieTrajets(QQuick3DObject* parent)
    : QQuick3DGeometry(parent)
{
    reconstruire();
}

void GeometrieTrajets::setDonnees(const QByteArray& d)
{
    m_donnees = d;
    Q_EMIT donneesChanged();
    reconstruire();
}

void GeometrieTrajets::setDebut(int d)
{
    if (d == m_debut)
        return;
    m_debut = d;
    Q_EMIT debutChanged();
    reconstruire();
}

void GeometrieTrajets::setFin(int f)
{
    if (f == m_fin)
        return;
    m_fin = f;
    Q_EMIT finChanged();
    reconstruire();
}

void GeometrieTrajets::reconstruire()
{
    clear();
    const int total = m_donnees.size() / OCTETS_PAR_SOMMET;
    const int debut = std::clamp(m_debut, 0, total);
    const int fin = std::clamp(m_fin, debut, total);
    setStride(OCTETS_PAR_SOMMET);
    setPrimitiveType(QQuick3DGeometry::PrimitiveType::Triangles);
    addAttribute(QQuick3DGeometry::Attribute::PositionSemantic, 0, QQuick3DGeometry::Attribute::F32Type);
    addAttribute(QQuick3DGeometry::Attribute::NormalSemantic, 3 * sizeof(float), QQuick3DGeometry::Attribute::F32Type);
    const QByteArray plage = m_donnees.mid(qsizetype(debut) * OCTETS_PAR_SOMMET, qsizetype(fin - debut) * OCTETS_PAR_SOMMET);
    setVertexData(plage);
    if (fin > debut) {
        QVector3D mini(1e9f, 1e9f, 1e9f), maxi(-1e9f, -1e9f, -1e9f);
        const char* p = plage.constData();
        for (int i = 0; i < fin - debut; ++i) {
            float v[3];
            std::memcpy(v, p + qsizetype(i) * OCTETS_PAR_SOMMET, sizeof v);
            mini = QVector3D(std::min(mini.x(), v[0]), std::min(mini.y(), v[1]), std::min(mini.z(), v[2]));
            maxi = QVector3D(std::max(maxi.x(), v[0]), std::max(maxi.y(), v[1]), std::max(maxi.z(), v[2]));
        }
        setBounds(mini, maxi);
    }
    update();
}
