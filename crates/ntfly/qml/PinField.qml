import QtQuick
import io.github.zuusuuz.ntfly

/// A field for a PIN, which it does not show.
Field {
    maximumLength: 12
    echoMode: TextInput.Password
    inputMethodHints: Qt.ImhDigitsOnly | Qt.ImhSensitiveData | Qt.ImhNoPredictiveText
    validator: RegularExpressionValidator { regularExpression: /[0-9]*/ }
}
