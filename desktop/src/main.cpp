#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QTimer>

int main(int argc, char *argv[]) {
    QGuiApplication app(argc, argv);
    app.setApplicationName("KProton Control Center");
    QQuickStyle::setStyle("Basic");
    QQmlApplicationEngine engine;
    QObject::connect(&engine, &QQmlApplicationEngine::objectCreationFailed, &app, [] { QCoreApplication::exit(1); }, Qt::QueuedConnection);
    const QStringList args = app.arguments();
    const qsizetype pg = args.indexOf("--page");
    if (pg >= 0 && pg + 1 < args.size()) engine.setInitialProperties({{"initialPage", args.at(pg + 1).toInt()}});
    engine.loadFromModule("KProton", "Main");

    // --screenshot <file.png>: render, wait for daemon replies, save, exit.
    // Used by UI tests (run with QT_QPA_PLATFORM=offscreen).
    const qsizetype i = args.indexOf("--screenshot");
    if (i >= 0 && i + 1 < args.size() && !engine.rootObjects().isEmpty()) {
        auto *win = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
        const QString out = args.at(i + 1);
        QTimer::singleShot(2500, &app, [win, out] { QCoreApplication::exit(win && win->grabWindow().save(out) ? 0 : 1); });
    }
    return app.exec();
}
