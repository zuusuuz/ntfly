#pragma once

#include <QtCore/QString>

/// Lets the font system of the desktop draw all text, as other programs do. Must come before the window.
void use_native_text();

/// Keeps Qt from setting aside memory that this window never uses. Must come before the app.
void use_little_memory();

/// Gives memory back to the system that is free, but still kept for later.
void give_back_memory();

/// The version of Qt that runs, which can be newer than the one that Ntfly was built with.
QString qt_version();

/// The name of the system, such as "Arch Linux".
QString system_name();

/// Passes on to the log what Qt reports. It still gets to the terminal as well.
void log_qt_messages();

/// Letters and digits that nobody can guess, for a topic.
QString random_name();
