// Thin client for the kprotond line-delimited JSON protocol (see crates/ipc).
#pragma once
#include <QJsonObject>
#include <QLocalSocket>
#include <QObject>
#include <QHash>
#include <QtQml/qqmlregistration.h>

class DaemonClient : public QObject {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(bool connected READ connected NOTIFY connectedChanged)
public:
    explicit DaemonClient(QObject *parent = nullptr);
    bool connected() const { return m_sock.state() == QLocalSocket::ConnectedState; }
    // method: ping | system_report | graphics_report | runtimes | games | perf_sample
    Q_INVOKABLE void request(const QString &method);
    Q_INVOKABLE void requestWith(const QString &method, const QVariantMap &params);
    Q_INVOKABLE void reconnect();
signals:
    void connectedChanged();
    void result(const QString &method, const QVariant &data);
    void error(const QString &method, const QString &message);
private:
    void onReadyRead();
    QLocalSocket m_sock;
    QByteArray m_buf;
    quint64 m_nextId = 1;
    QHash<quint64, QString> m_pending;
};
