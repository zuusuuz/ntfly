#pragma once

#include <QtQml/QQmlApplicationEngine>

/// Lets the window be used with Tab, the arrow keys and Enter. Must come after the window was loaded.
///
/// What an item in QML says about itself:
/// - `arrows`: the arrow keys move between the controls in it. With "list", Tab takes all of them as one stop,
///   which begins at the one that is `current`. With "row", each control stays a stop of its own.
/// - `fence`: Tab stays inside.
/// - `reachable`: if false, Tab passes over everything in it.
/// - `tabOut(back)`: does something else when Tab is pressed in it.
/// - `scrollsItself`: a Flickable that decides on its own what it shows.
void listen_to_keys(QQmlApplicationEngine &engine);
