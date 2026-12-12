#include "DaemonClient.h"
#include <QJsonDocument>
#include <QStandardPaths>

static constexpr int kProtocolVersion = 1;
static constexpr qsizetype kMaxFrame = 1 << 20;

DaemonClient::DaemonClient(QObject *parent) : QObject(parent) {
    connect(&m_sock, &QLocalSocket::stateChanged, this, &DaemonClient::connectedChanged);
    connect(&m_sock, &QLocalSocket::readyRead, this, &DaemonClient::onReadyRead);
    reconnect();
}

void DaemonClient::reconnect() {
    const QString rt = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    m_sock.abort();
    m_sock.connectToServer(rt + QStringLiteral("/kproton/kprotond.sock"));
}

void DaemonClient::request(const QString &method) { requestWith(method, {}); }

void DaemonClient::requestWith(const QString &method, const QVariantMap &params) {
    if (!connected()) { emit error(method, tr("kprotond is not running")); return; }
    const quint64 id = m_nextId++;
    m_pending.insert(id, method);
    QJsonObject o{{"v", kProtocolVersion}, {"id", qint64(id)}, {"method", method}};
    if (!params.isEmpty()) o.insert("params", QJsonObject::fromVariantMap(params));
    m_sock.write(QJsonDocument(o).toJson(QJsonDocument::Compact) + '\n');
}

void DaemonClient::onReadyRead() {
    m_buf += m_sock.readAll();
    if (m_buf.size() > kMaxFrame) { m_buf.clear(); m_sock.abort(); return; }
    qsizetype nl;
    while ((nl = m_buf.indexOf('\n')) >= 0) {
        const QByteArray line = m_buf.left(nl);
        m_buf.remove(0, nl + 1);
        const QJsonObject o = QJsonDocument::fromJson(line).object();
        const QString method = m_pending.take(quint64(o.value("id").toInteger()));
        if (o.contains("ok")) emit result(method, o.value("ok").toObject().value("result").toVariant());
        else emit error(method, o.value("error").toObject().value("message").toString());
    }
}
