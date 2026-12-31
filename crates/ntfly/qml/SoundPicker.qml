import QtQuick
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/paths.js" as Paths

/// Picks the sound of popups, and lets it be heard.
Row {
    id: sounds
    property string value
    /// What to offer before the sounds themselves: { value, name }.
    property var first: []
    /// What an empty value stands for.
    property string otherwise: "none"
    signal picked(string value)

    readonly property bool own: Paths.isAbsolute(value)
    spacing: 8

    Select {
        width: 240
        choices: [
            ...sounds.first, { value: "none", name: "No sound" }, { value: "desktop", name: "The desktop's own" },
            { value: "ding", name: "Ding" }, { value: "chime", name: "Chime" }, { value: "pop", name: "Pop" },
            { value: "drop", name: "Drop" }, { value: "beep", name: "Beep" }, { value: "knock", name: "Knock" },
            ...(sounds.own ? [{ value: sounds.value, name: Paths.name(sounds.value) }] : []),
            { value: "pick", name: "A sound file…" }
        ]
        value: sounds.value
        onPicked: (value) => {
            if (value === "pick") return App.pickFile("Pick a sound", "wav oga ogg mp3 flac", (path) => sounds.picked(path))
            sounds.picked(value)
            if (value !== "" && value !== "none") sounds.play(value)
        }
    }
    function play(sound) {
        App.ask({ do: "play_sound", sound: sound }, (ok, why) => { if (!ok) App.say(`The sound cannot be played: ${why}`) })
    }
    Btn {
        readonly property string sound: sounds.value !== "" ? sounds.value : sounds.otherwise
        enabled: sound !== "none"
        path: "M6 3.500l8.500 5.500L6 14.500z"
        tip: "Play this sound"
        onClicked: sounds.play(sound)
    }
}
