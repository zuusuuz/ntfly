use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() {
    // In folders of their own: beside the other files, QML would take them for ordinary components.
    let singletons = ["app/App", "theme/Theme"].map(|name| QmlFile::from(format!("qml/{name}.qml")).singleton(true));
    let files = [
        "AddTopicPage",
        "Attachment",
        "Btn",
        "Card",
        "Caret",
        "ColorPicker",
        "Confirm",
        "DeletedPage",
        "EditMenu",
        "Film",
        "SeekBar",
        "Viewer",
        "Field",
        "Icon",
        "IconPicker",
        "Labelled",
        "theme/Look",
        "Main",
        "MessageCard",
        "MessageList",
        "MessagePart",
        "MessageText",
        "MessageRows",
        "Menu",
        "Notice",
        "Page",
        "PlainFileDialog",
        "Player",
        "ReplyBar",
        "ScrollBar",
        "Section",
        "Select",
        "Setting",
        "Shadow",
        "SoundPicker",
        "TopicIcon",
        "TopicPage",
        "Words",
        "SearchMenu",
        "Segments",
        "SendTo",
        "Swatches",
        "SignIn",
        "RuleForm",
        "ServerForm",
        "ServerLimits",
        "SettingsPage",
        "SettingsServers",
        "SettingsGeneral",
        "SettingsLook",
        "SettingsPopups",
        "SettingsAbout",
        "HowLong",
        "PinnedBar",
        "PinDialog",
        "PinField",
        "LockPane",
        "SavedMessages",
        "TokenLink",
        "Transfer",
        "Sidebar",
        "TagPicker",
        "Flyout",
        "GifPicker",
        "Pill",
        "Pane",
        "WindowFrame",
        "Toggle",
    ]
    .map(|name| QmlFile::from(format!("qml/{name}.qml")));
    let module = QmlModule::new("io.github.zuusuuz.ntfly").qml_files(singletons).qml_files(files);
    CxxQtBuilder::new_qml_module(module)
        .qt_module("Network")
        .qt_module("Quick")
        .qrc("qml/resources.qrc")
        .file("src/backend.rs")
        .cpp_file("cpp/gifs.cpp")
        .cpp_file("cpp/highlighter.cpp")
        .cpp_file("cpp/icon.cpp")
        .cpp_file("cpp/idle.cpp")
        .cpp_file("cpp/keys.cpp")
        .cpp_file("cpp/window.cpp")
        .include_dir("cpp")
        .build();
    #[cfg(windows)]
    winresource::WindowsResource::new()
        // Qt takes the icon with this name for its windows.
        .set_icon_with_id("../../data/windows/ntfly.ico", "IDI_ICON1")
        .set("ProductName", "Ntfly")
        .set("FileDescription", "Ntfly")
        .compile()
        .expect("cannot add the icon");
}
