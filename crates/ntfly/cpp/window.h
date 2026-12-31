#pragma once

#include <QtCore/QString>

/// Lets the font system of the desktop draw all text, as other programs do. Must come before the window.
void use_native_text();

/// Letters and digits that nobody can guess, for a topic.
QString random_name();
