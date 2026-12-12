/****************************************************************************
** Generated QML type registration code
**
** WARNING! All changes made in this file will be lost!
*****************************************************************************/

#include <QtQml/qqml.h>
#include <QtQml/qqmlmoduleregistration.h>

#if __has_include(<DaemonClient.h>)
#  include <DaemonClient.h>
#endif


#if !defined(QT_STATIC)
#define Q_QMLTYPE_EXPORT Q_DECL_EXPORT
#else
#define Q_QMLTYPE_EXPORT
#endif
Q_QMLTYPE_EXPORT void qml_register_types_KProton()
{
    QT_WARNING_PUSH QT_WARNING_DISABLE_DEPRECATED
    qmlRegisterTypesAndRevisions<DaemonClient>("KProton", 1);
    QT_WARNING_POP
    qmlRegisterModule("KProton", 1, 0);
}

static const QQmlModuleRegistration kProtonRegistration("KProton", qml_register_types_KProton);
