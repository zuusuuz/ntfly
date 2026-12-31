#pragma once

#include <QtCore/QString>

/// Lets the font system of the desktop draw all text, as other programs do. Must come before the window.
void use_native_text();

/// Keeps Qt from setting aside memory that this window never uses. Must come before the app.
void use_little_memory();

/// Gives memory back to the system that is free, but still kept for later.
void give_back_memory();

/// Letters and digits that nobody can guess, for a topic.
QString random_name();
