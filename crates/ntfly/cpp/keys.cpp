#include "keys.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QPointer>
#include <QtGui/QKeyEvent>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

#include <algorithm>
#include <cmath>
#include <limits>

namespace {

bool is_button(const QQuickItem *item)
{
    return item->inherits("QQuickAbstractButton");
}

bool is_inside(const QQuickItem *item, const QQuickItem *of)
{
    return item == of || of->isAncestorOf(item);
}

/// Where it is in the window.
QRectF place_of(const QQuickItem *item)
{
    return item->mapRectToScene(QRectF(0, 0, item->width(), item->height()));
}

/// The closest item around this one, or this one itself, that has a property with this value, or with any.
QQuickItem *around(QQuickItem *item, const char *name, const QVariant &value = {})
{
    for (; item; item = item->parentItem()) {
        const QVariant own = item->property(name);
        if (own.isValid() && (!value.isValid() || own == value))
            return item;
    }
    return nullptr;
}

/// Everything in it that Tab could go to.
void collect(const QQuickItem *in, QList<QQuickItem *> &found)
{
    const auto children = in->childItems();
    for (QQuickItem *child : children) {
        if (!child->isVisible() || !child->isEnabled())
            continue;
        if (child->activeFocusOnTab())
            found += child;
        collect(child, found);
    }
}

/// Scrolls everything around an item so that it can be seen.
void reveal(QQuickItem *item)
{
    for (QQuickItem *view = item->parentItem(); view; view = view->parentItem()) {
        if (!view->inherits("QQuickFlickable") || view->property("scrollsItself").toBool())
            continue;
        const qreal top = item->mapRectToItem(view, QRectF(0, 0, item->width(), item->height())).top() - 12;
        const qreal bottom = top + item->height() + 24;
        const qreal by = top < 0 || bottom - top > view->height() ? top : std::max<qreal>(0, bottom - view->height());
        if (by == 0)
            continue;
        const qreal start = view->property("originY").toReal(), at = view->property("contentY").toReal();
        const qreal most = std::max(start, start + view->property("contentHeight").toReal() - view->height());
        view->setProperty("contentY", std::clamp(at + by, start, most));
    }
}

void go_to(QQuickItem *item, bool back = false)
{
    // The reason makes it show that it has the focus.
    item->forceActiveFocus(back ? Qt::BacktabFocusReason : Qt::TabFocusReason);
    reveal(item);
}

/// Where a list begins: at what is picked in it, or else at the first one that can be seen.
QQuickItem *start_of(const QQuickItem *list)
{
    QList<QQuickItem *> all;
    collect(list, all);
    QQuickItem *first = nullptr;
    QRectF best;
    const bool is_view = list->inherits("QQuickFlickable");
    const QRectF seen = place_of(list);
    for (QQuickItem *item : std::as_const(all)) {
        if (item->property("current").toBool())
            return item;
        const QRectF at = place_of(item);
        if (is_view && at.center().y() < seen.top())
            continue;
        if (!first || at.top() < best.top() - 1 || (at.top() < best.top() + 1 && at.left() < best.left())) {
            first = item;
            best = at;
        }
    }
    return first;
}

/// Whoever comes to a message from outside begins at the first of its buttons, which is never the one that deletes.
QQuickItem *first_beside(QQuickItem *item, const QQuickItem *from)
{
    const QQuickItem *row = around(item->parentItem(), "arrows");
    if (!row || row->property("arrows") != QStringLiteral("row") || (from && is_inside(from, row)))
        return item;
    QList<QQuickItem *> all;
    collect(row, all);
    const qreal line = place_of(item).center().y();
    for (QQuickItem *other : std::as_const(all)) {
        const QRectF at = place_of(other);
        if (at.top() < line && at.bottom() > line && at.left() < place_of(item).left())
            item = other;
    }
    return item;
}

/// What is closest to a place in the window.
QQuickItem *closest_to(const QPointF &place, const QQuickItem *in)
{
    QList<QQuickItem *> all;
    collect(in, all);
    QQuickItem *best = nullptr;
    qreal least = 0;
    for (QQuickItem *item : std::as_const(all)) {
        const qreal away = (place_of(item).center() - place).manhattanLength();
        if (!best || away < least) {
            best = item;
            least = away;
        }
    }
    return best ? first_beside(best, nullptr) : nullptr;
}

/// The next control in the direction of an arrow key, or the first or the last one for Home and End.
QQuickItem *next_to(const QQuickItem *from, const QQuickItem *in, int key)
{
    QList<QQuickItem *> all;
    collect(in, all);
    const QRectF here = place_of(from);
    // What is wide begins at its left.
    const qreal column = here.width() > 200 ? here.left() + 20 : here.center().x();
    struct Choice
    {
        QQuickItem *item;
        qreal away;
        qreal aside;
        qreal width;
    };
    QList<Choice> choices;
    for (QQuickItem *item : std::as_const(all)) {
        const bool ends = key == Qt::Key_Home || key == Qt::Key_End;
        if (item == from && !ends)
            continue;
        const QRectF at = place_of(item);
        const bool beside = at.top() < here.bottom() - 1 && at.bottom() > here.top() + 1;
        // Controls may lie on top of a wider one, so these two go by where each begins.
        if (key == Qt::Key_Left && beside && at.left() < here.left())
            choices.append({item, here.left() - at.left(), 0, 0});
        else if (key == Qt::Key_Right && beside && at.left() > here.left())
            choices.append({item, at.left() - here.left(), 0, 0});
        else if ((key == Qt::Key_Down && at.top() >= here.bottom() - 1) || (key == Qt::Key_Up && at.bottom() <= here.top() + 1)) {
            const qreal aside = std::max({qreal(0), at.left() - column, column - at.right()});
            choices.append({item, key == Qt::Key_Down ? at.top() - here.bottom() : here.top() - at.bottom(), aside, at.width()});
        } else if (ends)
            choices.append({item, key == Qt::Key_Home ? at.top() : -at.bottom(), at.left(), 0});
    }
    if (choices.isEmpty())
        return nullptr;
    qreal closest = std::numeric_limits<qreal>::max();
    for (const Choice &choice : std::as_const(choices))
        closest = std::min(closest, choice.away);
    const Choice *best = nullptr;
    for (const Choice &choice : std::as_const(choices)) {
        // Those that are about as far away are in the same line.
        if (choice.away > closest + (key == Qt::Key_Left || key == Qt::Key_Right ? 0 : 12))
            continue;
        if (!best || choice.aside < best->aside || (choice.aside == best->aside && choice.width < best->width))
            best = &choice;
    }
    return key == Qt::Key_Up || key == Qt::Key_Down ? first_beside(best->item, from) : best->item;
}

class Keys : public QObject
{
public:
    explicit Keys(QQuickWindow *window) : QObject(window), window(window)
    {
        window->installEventFilter(this);
        connect(window, &QQuickWindow::activeFocusItemChanged, this, &Keys::follow, Qt::QueuedConnection);
    }

protected:
    bool eventFilter(QObject *, QEvent *event) override
    {
        if (event->type() == QEvent::MouseButtonPress)
            by_keys = false;
        if (event->type() != QEvent::KeyPress && event->type() != QEvent::KeyRelease)
            return false;
        by_keys = true;
        QQuickItem *item = window->activeFocusItem();
        if (item && item == last)
            place = place_of(item).center();
        // Menus have ways of their own to move.
        if (!item || (item->parent() && item->parent()->inherits("QQuickMenu")) || item->inherits("QQuickMenuItem"))
            return item && enter(static_cast<QKeyEvent *>(event), item);
        auto *key = static_cast<QKeyEvent *>(event);
        return enter(key, item) || (event->type() == QEvent::KeyPress && (tab(key, item) || arrow(key, item)));
    }

private:
    /// Goes back to where the focus was when a menu or a dialog closes, which not every version of Qt does.
    void follow()
    {
        QQuickItem *item = window->activeFocusItem();
        if (item && item != window->contentItem()) {
            for (const QQuickItem *outer = item; outer; outer = outer->parentItem()) {
                if (outer->inherits("QQuickOverlay"))
                    return;
            }
            if (item->inherits("QQuickFlickable") && item->property("arrows").isValid() && by_keys) {
                // What had the focus is gone, so the list has it.
                if (QQuickItem *near = closest_to(place, item))
                    return go_to(near);
            }
            last = item;
            place = place_of(item).center();
        } else if (item && window->isActive() && last && last->isVisible()) {
            if (last->isEnabled())
                return last->forceActiveFocus(by_keys ? Qt::TabFocusReason : Qt::OtherFocusReason);
            if (!by_keys)
                return;
            // A button that can no longer be used, for example because nothing is left to delete.
            QQuickItem *group = around(last, "arrows"), *near = group ? closest_to(place, group) : nullptr;
            near ? go_to(near) : move_on(last, false);
        }
    }

    /// Buttons only know the space bar, depending on the desktop. Enter does the same.
    bool enter(QKeyEvent *event, const QQuickItem *item)
    {
        if ((event->key() != Qt::Key_Return && event->key() != Qt::Key_Enter) || event->modifiers() & ~Qt::KeypadModifier)
            return false;
        if (!is_button(item) && !item->inherits("QQuickComboBox"))
            return false;
        QKeyEvent space(event->type(), Qt::Key_Space, Qt::NoModifier, QStringLiteral(" "), event->isAutoRepeat());
        QCoreApplication::sendEvent(window, &space);
        return true;
    }

    bool tab(const QKeyEvent *event, QQuickItem *item)
    {
        const auto modifiers = event->modifiers();
        if ((event->key() != Qt::Key_Tab && event->key() != Qt::Key_Backtab) || modifiers & ~(Qt::ShiftModifier | Qt::ControlModifier))
            return false;
        // There, it is a part of the text. With Ctrl, it always goes on.
        if (modifiers == Qt::NoModifier && item->inherits("QQuickTextEdit") && !item->property("readOnly").toBool())
            return false;
        const bool back = event->key() == Qt::Key_Backtab || modifiers & Qt::ShiftModifier;
        for (QQuickItem *outer = item; outer; outer = outer->parentItem()) {
            if (outer->metaObject()->indexOfMethod("tabOut(QVariant)") < 0)
                continue;
            QMetaObject::invokeMethod(outer, "tabOut", Q_ARG(QVariant, back));
            return true;
        }
        move_on(item, back);
        return true;
    }

    /// Goes to the next stop after an item, or to the one before.
    static void move_on(QQuickItem *item, bool back)
    {
        const QVariant list = QStringLiteral("list");
        QQuickItem *from = around(item->parentItem(), "arrows", list), *fence = around(item, "fence", true);
        QQuickItem *next = item;
        // Many items may be passed over, but not forever.
        for (int i = 0; i < 20000; i++) {
            next = next->nextItemInFocusChain(!back);
            if (!next || next == item)
                return;
            if (!next->activeFocusOnTab() || (from && is_inside(next, from)) || (fence && !is_inside(next, fence)) || around(next, "reachable", false))
                continue;
            QQuickItem *into = around(next->parentItem(), "arrows", list);
            QQuickItem *start = into ? start_of(into) : nullptr;
            return go_to(start ? start : next, back);
        }
    }

    bool arrow(const QKeyEvent *event, QQuickItem *item)
    {
        const int key = event->key();
        const bool upright = key == Qt::Key_Up || key == Qt::Key_Down;
        if (!upright && key != Qt::Key_Left && key != Qt::Key_Right && key != Qt::Key_Home && key != Qt::Key_End)
            return false;
        if (event->modifiers() & ~Qt::KeypadModifier)
            return false;
        const bool itself = item->property("arrows").isValid();
        // In a line of text, the others move the cursor.
        if (!itself && !is_button(item) && !(upright && item->inherits("QQuickTextInput")))
            return false;
        for (QQuickItem *group = around(item, "arrows"); group; group = around(group->parentItem(), "arrows")) {
            QQuickItem *next = group == item ? start_of(group) : look(item, group, key);
            if (next) {
                go_to(next);
                return true;
            }
            // The closest list only.
            if (key == Qt::Key_Home || key == Qt::Key_End)
                break;
        }
        return false;
    }

    /// Lists only have what can be seen, and a little more. If there is nothing in that direction, they scroll first.
    QQuickItem *look(const QQuickItem *item, QQuickItem *group, int key)
    {
        QQuickItem *view = item->parentItem();
        while (view && view != group && !view->inherits("QQuickFlickable"))
            view = view->parentItem();
        const bool scrolls = view && is_inside(view, group) && view->inherits("QQuickFlickable") && key != Qt::Key_Left && key != Qt::Key_Right;
        const bool down = key == Qt::Key_Down || key == Qt::Key_End;
        const auto scroll = [&](qreal part) {
            const qreal start = view->property("originY").toReal(), at = view->property("contentY").toReal();
            const qreal most = std::max(start, start + view->property("contentHeight").toReal() - view->height());
            const qreal to = std::clamp(at + (down ? part : -part) * view->height(), start, most);
            if (std::abs(to - at) < 1)
                return false;
            view->setProperty("contentY", to);
            return true;
        };
        if (scrolls && (key == Qt::Key_Home || key == Qt::Key_End)) {
            // The length of a list is only an estimate until its end is there.
            for (int i = 0; i < 5 && scroll(100000); i++) {
            }
        }
        const QPointer<const QQuickItem> from = item;
        for (;;) {
            if (QQuickItem *next = next_to(from, group, key))
                return next;
            if (!scrolls || !scroll(0.5) || !from)
                return nullptr;
        }
    }

    QQuickWindow *window;
    /// What had the focus, apart from menus and dialogs.
    QPointer<QQuickItem> last;
    /// Where that was in the window.
    QPointF place;
    /// Whether the keyboard was used last, and not the mouse.
    bool by_keys = false;
};

} // namespace

void listen_to_keys(QQmlApplicationEngine &engine)
{
    const auto objects = engine.rootObjects();
    for (QObject *object : objects) {
        if (auto *window = qobject_cast<QQuickWindow *>(object))
            new Keys(window);
    }
}
