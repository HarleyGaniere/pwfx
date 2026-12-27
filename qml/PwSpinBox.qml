import QtQuick
import QtQuick.Controls
import QtQuick.Templates as T

// A SpinBox for real numbers. Set realValue/realFrom/realTo; listen to realValueModified.
// Not named DoubleSpinBox: Qt 6.11 added a control with that name, and it would
// shadow this one.
//
// It has its own text field because KDE's style commits the value on every
// keystroke: typing "200" into a 10..24000 Hz field gave 2 Hz, clamped to 10,
// before the next digit. Here typed text is committed on Enter or when the
// field loses focus, and Escape reverts it.
SpinBox {
    id: control

    property int decimals: 1
    property real realValue: 0
    property real realFrom: 0
    property real realTo: 100
    property real realStep: 1
    property string suffix: ""
    readonly property real factor: Math.pow(10, decimals)

    signal realValueModified(real value)

    editable: true
    from: Math.round(realFrom * factor)
    to: Math.round(realTo * factor)
    stepSize: Math.max(1, Math.round(realStep * factor))
    value: Math.round(realValue * factor)

    validator: RegularExpressionValidator {
        regularExpression: /\s*[-+]?[0-9]*[.,]?[0-9]*\s*[a-zA-Z%]*\s*/
    }

    textFromValue: function (v, locale) {
        return (v / factor).toFixed(decimals) + (suffix.length ? " " + suffix : "")
    }

    valueFromText: function (text, locale) {
        const n = parseFloat(text.replace(",", "."))
        return isNaN(n) ? value : Math.round(n * factor)
    }

    onValueModified: realValueModified(value / factor)

    // Show the current value again, bound so later value changes show too.
    function resetText() {
        contentItem.text = Qt.binding(() => control.displayText)
    }

    function commitText() {
        if (!contentItem.acceptableInput || contentItem.text.trim().length === 0) {
            resetText()
            return
        }
        const v = Math.max(from, Math.min(to, valueFromText(contentItem.text, locale)))
        if (v !== value)
            realValueModified(v / factor)
        else
            resetText()
    }

    contentItem: T.TextField {
        readonly property TextMetrics _metrics: TextMetrics {
            text: control.textFromValue(control.to, control.locale)
            font: control.font
        }
        implicitWidth: Math.max(_metrics.width + 2, Math.round(contentWidth)) + leftPadding + rightPadding
        implicitHeight: Math.round(contentHeight) + topPadding + bottomPadding
        z: 2
        font: control.font
        text: control.displayText
        color: control.palette.text
        selectionColor: control.palette.highlight
        selectedTextColor: control.palette.highlightedText
        selectByMouse: true
        hoverEnabled: false
        verticalAlignment: Qt.AlignVCenter
        readOnly: !control.editable
        validator: control.validator
        inputMethodHints: Qt.ImhFormattedNumbersOnly

        onEditingFinished: control.commitText()
        onActiveFocusChanged: if (activeFocus) selectAll()
        Keys.onEscapePressed: (event) => { control.resetText(); selectAll(); event.accepted = true }

        Accessible.name: control.Accessible.name
        Accessible.description: control.Accessible.description
    }

    // Don't change values while scrolling past an unfocused field.
    wheelEnabled: activeFocus
}
