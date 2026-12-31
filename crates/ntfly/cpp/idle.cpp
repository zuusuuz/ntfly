#include "idle.h"

#include <QtCore/QElapsedTimer>
#include <QtCore/QEvent>
#include <QtGui/QGuiApplication>

namespace {
class Watch : public QObject
{
public:
    explicit Watch(QObject *parent)
        : QObject(parent)
    {
        last.start();
        parent->installEventFilter(this);
    }

    bool eventFilter(QObject *, QEvent *event) override
    {
        switch (event->type()) {
        case QEvent::KeyPress:
        case QEvent::MouseMove:
        case QEvent::MouseButtonPress:
        case QEvent::Wheel:
        case QEvent::TouchBegin:
        case QEvent::TouchUpdate:
        case QEvent::TabletMove:
        case QEvent::TabletPress:
        case QEvent::InputMethod:
            last.restart();
            break;
        default:
            break;
        }
        return false;
    }

    QElapsedTimer last;
};
}

qint32 idle_seconds()
{
    static Watch *watch = new Watch(qApp);
    return qint32(watch->last.elapsed() / 1000);
}
