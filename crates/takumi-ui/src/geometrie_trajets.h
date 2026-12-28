// SPDX-License-Identifier: AGPL-3.0-or-later
// Géométrie Qt Quick 3D des trajets d'extrusion : tampon préparé côté Rust (takumi-gcode),
// position + normale en f32, triangles non indexés. Seule la plage [debut, fin) est dessinée.
#pragma once

#include <QtCore/QByteArray>
#include <QtQml/QQmlEngine>
#include <QtQuick3D/QQuick3DGeometry>

class GeometrieTrajets : public QQuick3DGeometry
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QByteArray donnees READ donnees WRITE setDonnees NOTIFY donneesChanged)
    Q_PROPERTY(int debut READ debut WRITE setDebut NOTIFY debutChanged)
    Q_PROPERTY(int fin READ fin WRITE setFin NOTIFY finChanged)

public:
    explicit GeometrieTrajets(QQuick3DObject* parent = nullptr);

    QByteArray donnees() const { return m_donnees; }
    int debut() const { return m_debut; }
    int fin() const { return m_fin; }
    void setDonnees(const QByteArray& d);
    void setDebut(int d);
    void setFin(int f);

Q_SIGNALS:
    void donneesChanged();
    void debutChanged();
    void finChanged();

private:
    void reconstruire();

    QByteArray m_donnees;
    int m_debut = 0;
    int m_fin = 0;
};
