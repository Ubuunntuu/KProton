#include "DaemonClient.h"
#include <QJsonDocument>
#include <QCoreApplication>
#include <QFileInfo>
#include <QProcess>
#include <QStandardPaths>
#include <QTimer>
#include <cstdio>

static constexpr int kProtocolVersion = 1;
static constexpr qsizetype kMaxFrame = 1 << 20;
static const bool kDebug = !qEnvironmentVariableIsEmpty("KPROTON_IPC_DEBUG");

DaemonClient::DaemonClient(QObject *parent) : QObject(parent) {
    // Use connected()/disconnected(), NOT stateChanged: QLocalSocket emits
    // stateChanged(Connected) before the device is open, so a write issued from
    // that handler is silently dropped (seen when the daemon is autostarted).
    connect(&m_sock, &QLocalSocket::connected, this, [this] {
        if (kDebug) std::fprintf(stderr, "ipc connected\n");
        emit connectedChanged();
    });
    connect(&m_sock, &QLocalSocket::disconnected, this, [this] {
        if (kDebug) std::fprintf(stderr, "ipc disconnected\n");
        m_pending.clear();
        m_buf.clear();
        emit connectedChanged();
    });
    connect(&m_sock, &QLocalSocket::readyRead, this, &DaemonClient::onReadyRead);
    // First failure to connect: start the per-user daemon once, then retry.
    connect(&m_sock, &QLocalSocket::errorOccurred, this, [this](QLocalSocket::LocalSocketError) {
        if (!m_autostartTried && qEnvironmentVariableIsEmpty("KPROTON_NO_AUTOSTART")) { m_autostartTried = true; startDaemon(); }
    });
    reconnect();
}

void DaemonClient::reconnect() {
    const QString rt = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    m_sock.abort();
    m_sock.connectToServer(rt + QStringLiteral("/kproton/kprotond.sock"));
}

void DaemonClient::startDaemon() {
    QString exe = QCoreApplication::applicationDirPath() + QStringLiteral("/kprotond");
    if (!QFileInfo(exe).isExecutable()) exe = QStandardPaths::findExecutable(QStringLiteral("kprotond"));
    if (exe.isEmpty()) { emit error(QString(), tr("kprotond not found")); return; }
    QProcess::startDetached(exe, {});
    QTimer::singleShot(700, this, &DaemonClient::reconnect);
}

void DaemonClient::request(const QString &method) { requestWith(method, {}); }

void DaemonClient::requestWith(const QString &method, const QVariantMap &params) {
    if (!connected() || !m_sock.isOpen()) { emit error(method, tr("kprotond is not running")); return; }
    const quint64 id = m_nextId++;
    m_pending.insert(id, method);
    QJsonObject o{{"v", kProtocolVersion}, {"id", qint64(id)}, {"method", method}};
    if (!params.isEmpty()) o.insert("params", QJsonObject::fromVariantMap(params));
    if (kDebug) std::fprintf(stderr, "ipc -> %lld %s\n", qint64(id), qPrintable(method));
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
        if (kDebug) std::fprintf(stderr, "ipc <- %lld %s %s\n", o.value("id").toInteger(), qPrintable(method), o.contains("ok") ? "ok" : "error");
        if (o.contains("ok")) emit result(method, o.value("ok").toObject().value("result").toVariant());
        else emit error(method, o.value("error").toObject().value("message").toString());
    }
}
