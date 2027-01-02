import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.pwfx

// Boost: raise quiet music toward a loudness, or a fixed gain.
ColumnLayout {
    id: editor

    property var effect: null
    signal modified()

    function set(field, v) {
        if (!editor.effect || editor.effect[field] === v) return
        const e = Object.assign({}, editor.effect)
        e[field] = v
        editor.effect = e
        editor.modified()
    }

    Label {
        Layout.fillWidth: true
        visible: editor.effect !== null && editor.effect.plugin === "" && editor.effect.boostAuto
        text: qsTr("⚠ Automatic boost needs LSP Plugins (LADSPA), which isn't installed. A fixed boost works without it.")
        wrapMode: Text.WordWrap
        color: "#c0392b"
    }

    RowLayout {
        Label { text: qsTr("Mode:") }
        RadioButton {
            text: qsTr("Automatic")
            checked: editor.effect !== null && editor.effect.boostAuto
            onClicked: editor.set("boostAuto", true)
        }
        RadioButton {
            text: qsTr("Fixed")
            checked: editor.effect !== null && !editor.effect.boostAuto
            onClicked: editor.set("boostAuto", false)
        }
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 10
        visible: editor.effect !== null && editor.effect.boostAuto

        Label { text: qsTr("Target:") }
        PwSpinBox {
            realFrom: -40; realTo: -6; realStep: 1; decimals: 0; suffix: "LUFS"
            realValue: editor.effect ? editor.effect.boostTargetLufs : -14
            onRealValueModified: (v) => editor.set("boostTargetLufs", v)
        }
        Item { width: 1 }
        Hint {
            Layout.fillWidth: true
            text: qsTr("How loud music is brought up to. Streaming services play at about −14 LUFS.")
        }
        Label { text: qsTr("Most boost:") }
        PwSpinBox {
            realFrom: 0; realTo: 24; realStep: 1; decimals: 0; suffix: "dB"
            realValue: editor.effect ? editor.effect.boostMaxDb : 12
            onRealValueModified: (v) => editor.set("boostMaxDb", v)
        }
        Item { width: 1 }
        Hint {
            Layout.fillWidth: true
            text: qsTr("Quiet music is raised by up to this much, slowly, so it doesn't pump. Music already louder than the target isn't turned down.")
        }
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 10
        visible: editor.effect !== null && !editor.effect.boostAuto

        Label { text: qsTr("Boost:") }
        RowLayout {
            Slider {
                Layout.fillWidth: true
                from: 0; to: 24; stepSize: 0.5
                value: editor.effect ? editor.effect.gainDb : 9.5
                onMoved: editor.set("gainDb", Math.round(value * 2) / 2)
                wheelEnabled: activeFocus
            }
            PwSpinBox {
                realFrom: 0; realTo: 24; realStep: 0.5; decimals: 1; suffix: "dB"
                realValue: editor.effect ? editor.effect.gainDb : 9.5
                onRealValueModified: (v) => editor.set("gainDb", v)
            }
        }
        Item { width: 1 }
        Hint {
            Layout.fillWidth: true
            text: qsTr("The same boost all the time, like a volume booster: +9.5 dB is about three times the level. It never changes by itself.")
        }
    }

    Hint {
        Layout.fillWidth: true
        text: qsTr("Put Boost first and a Volume cap or Drive & cap at the end, so the boost can't make it too loud.")
    }
    Item { Layout.fillHeight: true }
}
