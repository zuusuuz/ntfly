#pragma once

#include <QtCore/QObject>
#include <QtCore/QString>

/// Shows markdown as it is typed in a QML text area. `document` is the area's
/// `textDocument`. Calling it again changes the colours.
void highlight_markdown(QObject *document, const QString &quiet, const QString &link, const QString &code);
