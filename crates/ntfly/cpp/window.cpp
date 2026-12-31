#include "window.h"

#include <QtCore/QRandomGenerator>
#include <QtGui/QGuiApplication>
#include <QtQuick/QQuickWindow>

void use_native_text()
{
    // Qt Quick draws text from small pictures of each letter, and halves these for fonts of more than 2000
    // letters, such as Adwaita Sans and Noto Sans, which shows. Between whole scales, its own way is better.
    const qreal scale = qGuiApp->devicePixelRatio();
    if (qFuzzyCompare(scale, qreal(qRound(scale))))
        QQuickWindow::setTextRenderType(QQuickWindow::NativeTextRendering);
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
