import QtQuick
import io.github.zuusuuz.ntfly
import QtQuick.Dialogs

/// A server's address, login and certificates.
Column {
    id: form

    /// The server to change, or null for a new one.
    property var server: null
    property string auth: server?.auth ?? "none"
    property string caFile: server?.ca_file ?? ""
    property string clientCert: server?.client_cert ?? ""
    property string trust: clientCert !== "" ? "client" : caFile !== "" ? "ca" : "system"
    readonly property bool openLogin: auth !== "none"
        && /^http:\/\/(?!(localhost|127\.0\.0\.1|\[::1\])(:|\/|$))/.test(address.text.trim())

    readonly property bool complete: /^https?:\/\/[^\/\s]+/.test(address.text.trim())
        && (auth !== "password" || user.text.trim() !== "") && (auth === "none" || secret.text !== "" || server?.auth === auth)
    readonly property string secretText: auth === "none" ? "" : secret.text

    function value() {
        const result = { url: address.text.trim().replace(/\/+$/, ""), auth: auth }
        if (auth === "password") result.username = user.text.trim()
        if (caFile !== "") result.ca_file = caFile
        if (clientCert !== "") result.client_cert = clientCert
        if (openLogin && insecure.value) result.allow_insecure_login = true
        return result
    }

    spacing: 16

    Labelled {
        width: parent.width
        name: "Address"
        Field {
            id: address
            width: parent.width
            enabled: form.server === null
            opacity: enabled ? 1 : 0.7
            text: form.server?.url ?? "https://"
            placeholderText: "https://ntfy.sh"
        }
    }
    Labelled {
        width: parent.width
        name: "Sign in with"
        Segments {
            width: parent.width
            choices: [{ value: "none", name: "Nothing" }, { value: "password", name: "Password" }, { value: "token", name: "Token" }]
            value: form.auth
            onPicked: (value) => form.auth = value
        }
    }
    Labelled {
        width: parent.width
        visible: form.auth === "password"
        name: "Username"
        Field { id: user; width: parent.width; text: form.server?.username ?? "" }
    }
    Labelled {
        width: parent.width
        visible: form.auth !== "none"
        name: form.auth === "token" ? "Access token" : "Password"
        help: "Stored in your system keyring"
        Field {
            id: secret
            width: parent.width
            echoMode: TextInput.Password
            placeholderText: form.server?.auth === form.auth ? "Unchanged" : ""
        }
    }
    Toggle {
        id: insecure
        width: parent.width
        visible: form.openLogin
        text: "Send the login without encryption"
        help: "This address starts with http, so anyone on the network could read your login."
        value: form.server?.allow_insecure_login ?? false
        onFlipped: (on) => value = on
    }
    Labelled {
        width: parent.width
        name: "Certificate"
        help: ({
            system: "Trusts the same certificates as the rest of your system.",
            ca: "Trusts a certificate authority of your own, for this server only.",
            client: "Identifies this computer to the server. The file holds the certificate and its key, as PEM."
        })[form.trust]
        Segments {
            width: parent.width
            choices: [{ value: "system", name: "System" }, { value: "ca", name: "Own authority" }, { value: "client", name: "Client certificate" }]
            value: form.trust
            onPicked: (value) => {
                form.trust = value
                if (value === "system") form.caFile = form.clientCert = ""
            }
        }
    }
    Repeater {
        model: [{ key: "caFile", name: "Certificate authority file" }, { key: "clientCert", name: "Client certificate file" }]
        Row {
            required property var modelData
            required property int index
            visible: form[modelData.key] !== "" || form.trust === ["ca", "client"][index]
            width: form.width
            spacing: 8
            Field {
                width: parent.width - choose.width - 8
                placeholderText: modelData.name
                text: form[modelData.key]
                onTextEdited: form[modelData.key] = text.trim()
            }
            Btn {
                id: choose
                implicitHeight: 38
                text: "Choose"
                onClicked: { files.key = modelData.key; files.open() }
            }
        }
    }
    FileDialog {
        id: files
        property string key
        title: "Choose a certificate"
        nameFilters: ["Certificates (*.pem *.crt *.cer)", "All files (*)"]
        onAccepted: form[key] = decodeURIComponent(selectedFile.toString().replace(/^file:\/\//, ""))
    }
}
