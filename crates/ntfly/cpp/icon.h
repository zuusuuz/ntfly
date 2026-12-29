#pragma once

#include <QtCore/QString>

/// Makes a square PNG file out of a picture in any format that Qt reads. Returns whether that worked.
bool make_icon(const QString &from, const QString &to);

/// Puts a picture into the clipboard. Returns whether it could be read.
bool copy_picture(const QString &file);
