#pragma once

#include <QtCore/QtGlobal>

/// For how many seconds the user has not touched the keyboard, the mouse or the screen in this window.
/// Counts from the first call on.
qint32 idle_seconds();
