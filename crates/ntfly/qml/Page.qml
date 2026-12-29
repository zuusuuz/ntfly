import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// A page of settings in groups.
Flickable {
    id: page
    default property alias content: column.data

    contentHeight: column.height + 68
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    T.ScrollBar.vertical: ScrollBar {}

    Column {
        id: column
        x: Math.round(Math.max(24, (page.width - width) / 2))
        y: 28
        width: Math.min(720, page.width - 48)
        spacing: 36
    }
}
