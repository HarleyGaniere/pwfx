import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.pwfx

// Drive & cap: valve saturation and a compressor, then a volume cap.
ColumnLayout {
    id: editor

    property var effect: null
    property int chainIndex: -1
    property bool chainRunning: false
    signal modified()

    onEffectChanged: if (capPart.effect !== effect) capPart.effect = effect

    function set(field, v) {
        if (!editor.effect || editor.effect[field] === v) return
        const e = Object.assign({}, editor.effect)
        e[field] = v
        editor.effect = e
        editor.modified()
    }

    component SettingRow: RowLayout {
        id: row
        property string label
        property string field
        property real from
        property real to
        property real step: 1
        property int decimals: 0
        property string suffix: ""
        property real scale: 1
        property bool log: false
        readonly property real value: editor.effect ? editor.effect[field] * scale : from
        function put(v) { editor.set(field, Math.round(v * Math.pow(10, decimals)) / Math.pow(10, decimals) / scale) }
        Layout.fillWidth: true
        Label { text: row.label; Layout.preferredWidth: 110 }
        Slider {
            Layout.fillWidth: true
            from: row.log ? Math.log(row.from) : row.from
            to: row.log ? Math.log(row.to) : row.to
            value: row.log ? Math.log(Math.max(row.value, row.from)) : row.value
            onMoved: row.put(row.log ? Math.exp(value) : value)
            wheelEnabled: activeFocus
        }
        PwSpinBox {
            realFrom: row.from; realTo: row.to; realStep: row.step; decimals: row.decimals; suffix: row.suffix
            realValue: row.value
            onRealValueModified: (v) => row.put(v)
        }
    }

    Label {
        Layout.fillWidth: true
        visible: editor.effect !== null && (editor.effect.plugin === "" || editor.effect.valvePlugin === "")
        text: editor.effect && editor.effect.plugin === ""
              ? qsTr("⚠ Drive & cap needs LSP Plugins (LADSPA), which isn't installed. Until then it does nothing.")
              : qsTr("⚠ Valve saturation (swh-plugins) isn't installed, so there is no valve drive; the compressor and cap work.")
        wrapMode: Text.WordWrap
        color: "#c0392b"
    }

    Label { text: qsTr("Drive"); font.bold: true }
    SettingRow { label: qsTr("Amount:"); field: "driveLevel"; from: 0; to: 100; scale: 100; suffix: "%" }
    SettingRow { label: qsTr("Character:"); field: "driveCharacter"; from: 0; to: 100; scale: 100; suffix: "%" }
    Hint {
        Layout.fillWidth: true
        text: qsTr("Valve saturation: more amount is more distortion; more character makes it harder and brighter.")
    }

    Label { text: qsTr("Compressor"); font.bold: true }
    SettingRow { label: qsTr("Threshold:"); field: "compThresholdDb"; from: -60; to: 0; suffix: "dB" }
    SettingRow { label: qsTr("Ratio:"); field: "compRatio"; from: 1; to: 30; step: 0.5; decimals: 1; suffix: ":1"; log: true }
    SettingRow { label: qsTr("Attack:"); field: "compAttackMs"; from: 0.1; to: 200; step: 1; decimals: 1; suffix: "ms"; log: true }
    SettingRow { label: qsTr("Release:"); field: "compReleaseMs"; from: 10; to: 2000; step: 10; suffix: "ms"; log: true }
    SettingRow { label: qsTr("Makeup:"); field: "compMakeupDb"; from: 0; to: 24; step: 0.5; decimals: 1; suffix: "dB" }
    Hint {
        Layout.fillWidth: true
        text: qsTr("Above the threshold, the level is reduced by the ratio: at 4:1, 8 dB over becomes 2 dB over. Makeup brings the level back up; the cap below still keeps it safe.")
    }

    Label { text: qsTr("Volume cap"); font.bold: true }
    CapEditor {
        id: capPart
        Layout.fillWidth: true
        chainIndex: editor.chainIndex
        chainRunning: editor.chainRunning
        onModified: {
            editor.effect = capPart.effect
            editor.modified()
        }
    }
    Hint {
        Layout.fillWidth: true
        text: qsTr("Bypass All switches off the drive and compressor to compare, and keeps the cap on (untick Keep on bypass to switch it off too).")
    }
}
