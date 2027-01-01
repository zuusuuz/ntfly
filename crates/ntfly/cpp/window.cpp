#include "window.h"

#include <QtCore/QRandomGenerator>
#include <QtCore/QSettings>
#include <QtCore/QSysInfo>
#include <QtGui/QGuiApplication>
#include <QtQuick/QQuickWindow>

#if defined(Q_OS_WIN)
#define NOMINMAX
#include <windows.h>
#elif defined(__GLIBC__)
#include <malloc.h>
#endif

/// In backend.rs.
extern "C" void ntfly_log_qt(const unsigned char *text, size_t length, bool ours);

void use_native_text()
{
    // Qt Quick draws text from small pictures of each letter, and halves these for fonts of more than 2000
    // letters, such as Adwaita Sans and Noto Sans, which shows. Between whole scales, its own way is better.
    const qreal scale = qGuiApp->devicePixelRatio();
    if (qFuzzyCompare(scale, qreal(qRound(scale))))
        QQuickWindow::setTextRenderType(QQuickWindow::NativeTextRendering);
}

void use_little_memory()
{
    // Small pictures share one large one, by default as large as a screen. The few in this window need far less.
    for (const char *name : { "QSG_ATLAS_WIDTH", "QSG_ATLAS_HEIGHT" })
        if (!qEnvironmentVariableIsSet(name))
            qputenv(name, "512");
}

void give_back_memory()
{
#if defined(Q_OS_WIN)
    HeapCompact(GetProcessHeap(), 0);
#elif defined(__GLIBC__)
    malloc_trim(0);
#endif
}

QString qt_version()
{
    return QString::fromLatin1(qVersion());
}

QString system_name()
{
#if defined(Q_OS_WIN)
    return QSysInfo::prettyProductName();
#else
    // In a Flatpak, Qt would name the runtime.
    const QSettings host(QStringLiteral("/run/host/os-release"), QSettings::IniFormat);
    return host.value(QStringLiteral("PRETTY_NAME"), QSysInfo::prettyProductName()).toString();
#endif
}

static QtMessageHandler usual_handler = nullptr;

static void log_qt_message(QtMsgType type, const QMessageLogContext &context, const QString &text)
{
    if (type != QtDebugMsg && type != QtInfoMsg) {
        const QByteArray bytes = text.toUtf8();
        const bool ours = context.category && qstrcmp(context.category, "qml") == 0;
        ntfly_log_qt(reinterpret_cast<const unsigned char *>(bytes.constData()), size_t(bytes.size()), ours);
    }
    usual_handler(type, context, text);
}

void log_qt_messages()
{
    usual_handler = qInstallMessageHandler(log_qt_message);
}

QString random_name()
{
    static constexpr char LETTERS[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    QString name;
    // The system's own source, which is made for passwords.
    for (int i = 0; i < 16; ++i)
        name += QLatin1Char(LETTERS[QRandomGenerator::system()->bounded(int(sizeof LETTERS) - 1)]);
    return name;
}
