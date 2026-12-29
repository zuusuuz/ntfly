#include "icon.h"

#include <QtGui/QClipboard>
#include <QtGui/QGuiApplication>
#include <QtGui/QImageReader>
#include <QtGui/QPainter>

namespace {
constexpr int SIDE = 128;
}

bool make_icon(const QString &from, const QString &to)
{
    QImageReader reader(from);
    // The name may not match what is inside.
    reader.setDecideFormatFromContent(true);
    reader.setAutoTransform(true);
    if (reader.format().startsWith("svg")) {
        // Drawings have no size of their own, so they are drawn as large as needed.
        const QSize size = reader.size();
        reader.setScaledSize(size.isValid() ? size.scaled(SIDE, SIDE, Qt::KeepAspectRatio) : QSize(SIDE, SIDE));
    }
    QImage best;
    // Icon files hold the same picture in several sizes. Of a film, the first picture is enough.
    const int count = reader.supportsAnimation() ? 1 : qBound(1, reader.imageCount(), 32);
    for (int i = 0; i < count; ++i) {
        if (i > 0 && !reader.jumpToImage(i))
            break;
        const QImage image = reader.read();
        if (image.width() > best.width())
            best = image;
    }
    if (best.isNull())
        return false;

    const QImage fitting = best.scaled(SIDE, SIDE, Qt::KeepAspectRatio, Qt::SmoothTransformation);
    QImage icon(SIDE, SIDE, QImage::Format_ARGB32_Premultiplied);
    icon.fill(Qt::transparent);
    QPainter painter(&icon);
    painter.drawImage((SIDE - fitting.width()) / 2, (SIDE - fitting.height()) / 2, fitting);
    painter.end();
    return icon.save(to, "PNG");
}

bool copy_picture(const QString &file)
{
    QImageReader reader(file);
    reader.setDecideFormatFromContent(true);
    reader.setAutoTransform(true);
    const QImage image = reader.read();
    if (image.isNull())
        return false;
    QGuiApplication::clipboard()->setImage(image);
    return true;
}
