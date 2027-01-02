import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.pwfx

// Volume cap: a limit in dB(A), a peak allowance and a calibration.
ColumnLayout {
    id: editor

    property var effect: null
    property int chainIndex: -1
    property bool chainRunning: false
    signal modified()

    readonly property var levels: effect ? JSON.parse(Backend.capLevels(JSON.stringify(effect))) : null
    // Safe listening time a day at the limit: 8 hours at 85 dB(A), halved for every 3 dB.
    readonly property real hours: effect ? 8 / Math.pow(2, (effect.capLimitDb - 85) / 3) : 8

    function set(field, v) {
        if (!editor.effect || editor.effect[field] === v) return
        const e = Object.assign({}, editor.effect)
        e[field] = v
        editor.effect = e
        editor.modified()
    }

    function timeText(h) {
        if (h >= 24) return qsTr("all day")
        if (h >= 1) return qsTr("%1 hours a day").arg(h >= 10 ? Math.round(h) : Math.round(h * 10) / 10)
        return qsTr("%1 minutes a day").arg(Math.max(1, Math.round(h * 60)))
    }

    Label {
        Layout.fillWidth: true
        visible: editor.effect !== null && editor.effect.plugin === ""
        text: qsTr("⚠ The volume cap needs LSP Plugins (LADSPA), which isn't installed. On Fedora Kinoite: rpm-ostree install lsp-plugins-ladspa, then restart. Until then the cap does nothing.")
        wrapMode: Text.WordWrap
        color: "#c0392b"
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 3
        columnSpacing: 10

        Label { text: qsTr("Limit:") }
        RowLayout {
            Layout.columnSpan: 2
            PwSpinBox {
                realFrom: 50; realTo: 100; realStep: 1; decimals: 0; suffix: "dB(A)"
                realValue: editor.effect ? editor.effect.capLimitDb : 80
                onRealValueModified: (v) => editor.set("capLimitDb", v)
            }
            Repeater {
                model: [75, 80, 85]
                Button {
                    required property int modelData
                    text: qsTr("%1 dB").arg(modelData)
                    checkable: true
                    checked: editor.effect !== null && editor.effect.capLimitDb === modelData
                    onClicked: editor.set("capLimitDb", modelData)
                }
            }
        }
        Item { width: 1 }
        Hint {
            Layout.columnSpan: 2
            Layout.fillWidth: true
            text: qsTr("The loudest the average may get. At this level, hearing guidelines (85 dB(A) for 8 hours) allow %1.")
                  .arg(editor.timeText(editor.hours))
        }

        Label { text: qsTr("Peaks:") }
        RowLayout {
            Layout.columnSpan: 2
            Label { text: qsTr("up to") }
            PwSpinBox {
                realFrom: 0; realTo: 30; realStep: 1; decimals: 0; suffix: "dB"
                realValue: editor.effect ? editor.effect.capHeadroomDb : 15
                onRealValueModified: (v) => editor.set("capHeadroomDb", v)
            }
            Label {
                text: editor.effect ? qsTr("above the limit (%1 dB(A))").arg(Math.round(editor.effect.capLimitDb + editor.effect.capHeadroomDb)) : ""
            }
        }
        Item { width: 1 }
        Hint {
            Layout.columnSpan: 2
            Layout.fillWidth: true
            text: qsTr("Drums and other short sounds go above the average. Less room keeps peaks lower but can squash them.")
        }

        Label { text: qsTr("Calibration:") }
        RowLayout {
            Layout.columnSpan: 2
            Label { text: qsTr("0 dBFS =") }
            PwSpinBox {
                realFrom: 60; realTo: 140; realStep: 1; decimals: 1; suffix: "dB(A)"
                realValue: editor.effect ? editor.effect.capOffsetDb : 110
                onRealValueModified: (v) => {
                    if (!editor.effect) return
                    const e = Object.assign({}, editor.effect)
                    e.capOffsetDb = v
                    e.capCalibrated = false
                    editor.effect = e
                    editor.modified()
                }
            }
            Button {
                text: qsTr("Calibrate…")
                icon.name: "audio-input-microphone"
                onClicked: calibrateDialog.open()
            }
        }
        Item { width: 1 }
        Hint {
            Layout.columnSpan: 2
            Layout.fillWidth: true
            text: editor.effect && editor.effect.capCalibrated
                  ? qsTr("Measured with a sound level meter. Keep the volume knobs where they were when you measured.")
                  : qsTr("Not measured: an estimate. Calibrate with a sound level meter so the limit means real dB(A).")
        }
    }

    Hint {
        Layout.fillWidth: true
        text: editor.levels
              ? qsTr("The cap only turns down, never up, and stays on during Bypass All. Its settings: Autogain target %1 dB (A-weighted), Limiter threshold %2 dBFS.")
                  .arg(editor.levels.target.toFixed(1)).arg(editor.levels.threshold.toFixed(1))
              : ""
    }
    Item { Layout.fillHeight: true }

    Dialog {
        id: calibrateDialog
        parent: Overlay.overlay
        anchors.centerIn: parent
        width: Math.min(parent ? parent.width - 40 : 560, 560)
        modal: true
        title: qsTr("Calibrate Volume Cap")
        standardButtons: Dialog.Cancel

        property bool playing: false
        property string error: ""

        function stop() {
            Backend.calibrationNoise(editor.chainIndex, 0)
            playing = false
        }
        onAboutToShow: { error = ""; reading.realValue = 0 }
        onClosed: stop()
        Component.onDestruction: if (playing) Backend.calibrationNoise(-1, 0)

        Timer {
            interval: 500
            repeat: true
            running: calibrateDialog.playing
            onTriggered: if (!Backend.calibrationPlaying()) calibrateDialog.playing = false
        }

        ColumnLayout {
            anchors.fill: parent
            spacing: 10

            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: qsTr("1. Set the volume knobs where you'll keep them.\n"
                         + "2. Play the noise. It goes straight to the device this chain plays to, without the effects.\n"
                         + "3. Measure it with your sound level meter on dB(A), slow: at your listening position for speakers, or with the microphone pressed into a headphone earcup, sealed.\n"
                         + "4. Enter the reading.")
            }
            RowLayout {
                Label { text: qsTr("Noise level:") }
                PwSpinBox {
                    id: level
                    realFrom: -60; realTo: -10; realStep: 1; decimals: 0; suffix: "dBFS"
                    realValue: -35
                    enabled: !calibrateDialog.playing
                }
                Button {
                    text: calibrateDialog.playing ? qsTr("Stop") : qsTr("Play Noise")
                    icon.name: calibrateDialog.playing ? "media-playback-stop" : "media-playback-start"
                    enabled: editor.chainRunning || calibrateDialog.playing
                    onClicked: {
                        if (calibrateDialog.playing) {
                            calibrateDialog.stop()
                            return
                        }
                        calibrateDialog.error = Backend.calibrationNoise(editor.chainIndex, level.realValue)
                        calibrateDialog.playing = calibrateDialog.error === ""
                    }
                }
            }
            Hint {
                Layout.fillWidth: true
                text: editor.chainRunning
                      ? qsTr("Start quiet. If the meter shows less than about 10 dB above the room's own noise, raise the level. The noise plays for a minute.")
                      : qsTr("Start the chain first, so pwfx knows which device it plays to.")
            }
            Label {
                Layout.fillWidth: true
                visible: calibrateDialog.error !== ""
                text: calibrateDialog.error
                wrapMode: Text.WordWrap
                color: "#c0392b"
            }
            RowLayout {
                Label { text: qsTr("Meter reads:") }
                PwSpinBox {
                    id: reading
                    realFrom: 0; realTo: 140; realStep: 0.5; decimals: 1; suffix: "dB(A)"
                }
                Button {
                    text: qsTr("Use Reading")
                    icon.name: "dialog-ok-apply"
                    enabled: reading.realValue >= 30
                    onClicked: {
                        const e = Object.assign({}, editor.effect)
                        e.capOffsetDb = Math.round((reading.realValue - Backend.calibrationReading(level.realValue)) * 10) / 10
                        e.capCalibrated = true
                        editor.effect = e
                        editor.modified()
                        calibrateDialog.close()
                    }
                }
            }
        }
    }
}
