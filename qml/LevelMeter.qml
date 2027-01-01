import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.pwfx

// Peak meters for what goes into a chain and what reaches its device, with a
// clip light that stays on until it is clicked.
Frame {
    id: meter
    property int chainIndex: -1
    property bool running: visible && chainIndex >= 0
    property var levels: ({})
    // Displayed peaks per side, falling back slowly so short peaks stay visible.
    property var shownIn: []
    property var shownOut: []

    readonly property real floorDb: -60
    readonly property real topDb: 6

    function frac(db) { return Math.max(0, Math.min(1, (db - floorDb) / (topDb - floorDb))) }
    function fmtDb(db) { return db <= -119 ? "−∞" : (db > 0 ? "+" : "") + db.toFixed(1).replace("-", "−") }
    function decay(shown, recent) {
        const out = []
        for (let i = 0; i < recent.length; i++)
            out.push(Math.max(recent[i], (shown[i] !== undefined ? shown[i] : -120) - 1.5))
        return out
    }

    function restart() { Backend.setMeter(chainIndex, running) }
    onRunningChanged: restart()
    onChainIndexChanged: { shownIn = []; shownOut = []; restart() }
    Component.onDestruction: Backend.setMeter(-1, false)

    Timer {
        interval: 100
        repeat: true
        running: meter.running
        onTriggered: {
            meter.levels = JSON.parse(Backend.meterLevels())
            meter.shownIn = meter.decay(meter.shownIn, meter.levels.in ? meter.levels.in.recent : [])
            meter.shownOut = meter.decay(meter.shownOut, meter.levels.out ? meter.levels.out.recent : [])
        }
    }

    component Side: ColumnLayout {
        id: side
        property string title
        property var info: ({})
        property var shown: []
        property bool output: false
        readonly property bool lit: (info.overs || 0) > 0
        spacing: 3
        Layout.fillWidth: true
        Layout.preferredWidth: 1

        RowLayout {
            Layout.fillWidth: true
            Label {
                text: side.title
                font.bold: true
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
            Label {
                text: qsTr("peak %1 dB").arg(meter.fmtDb(side.info.max !== undefined ? side.info.max : -120))
                opacity: 0.8
            }
            // The light: red CLIP on the output, amber OVER on the input.
            Rectangle {
                implicitWidth: lightLabel.implicitWidth + 12
                implicitHeight: lightLabel.implicitHeight + 4
                radius: 3
                color: side.lit ? (side.output ? "#da4453" : "#f67400") : "transparent"
                border.color: side.lit ? color : meter.palette.mid
                Label {
                    id: lightLabel
                    anchors.centerIn: parent
                    text: side.output ? qsTr("CLIP") : qsTr("OVER")
                    font.bold: true
                    font.pointSize: Qt.application.font.pointSize * 0.85
                    color: side.lit ? "white" : meter.palette.mid
                }
                MouseArea {
                    id: lightMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: Backend.resetMeter()
                }
                ToolTip.visible: lightMouse.containsMouse
                ToolTip.delay: 400
                ToolTip.text: side.output
                    ? (side.lit ? qsTr("%n sample(s) reached 0 dBFS on the way to the device and were clipped. Click to reset.", "", side.info.overs)
                                : qsTr("Lights up and stays on if the output reaches 0 dBFS, where it is clipped."))
                    : (side.lit ? qsTr("%n sample(s) went into the chain above 0 dBFS. That is fine inside the chain, as long as the output doesn't clip. Click to reset.", "", side.info.overs)
                                : qsTr("Lights up if what goes into the chain is above 0 dBFS. That alone doesn't clip."))
            }
        }

        Repeater {
            model: Math.max(side.shown.length, 1)
            delegate: Rectangle {
                id: track
                required property int index
                readonly property real db: side.shown[index] !== undefined ? side.shown[index] : -120
                Layout.fillWidth: true
                implicitHeight: 6
                radius: 2
                color: meter.palette.base
                border.color: meter.palette.mid
                border.width: 1
                Rectangle {
                    x: 1; y: 1
                    height: parent.height - 2
                    width: (parent.width - 2) * meter.frac(track.db)
                    radius: 1
                    color: track.db >= 0 ? "#da4453" : track.db > -6 ? "#f67400" : "#27ae60"
                }
                // 0 dBFS
                Rectangle {
                    x: 1 + (parent.width - 2) * meter.frac(0)
                    width: 1
                    height: parent.height
                    color: meter.palette.text
                    opacity: 0.6
                }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 4

        RowLayout {
            Layout.fillWidth: true
            spacing: 16
            visible: !!meter.levels.on
            Side {
                title: qsTr("In")
                info: meter.levels.in || ({})
                shown: meter.shownIn
            }
            Side {
                title: meter.levels.out && meter.levels.out.label ? qsTr("Out → %1").arg(meter.levels.out.label) : qsTr("Out")
                info: meter.levels.out || ({})
                shown: meter.shownOut
                output: true
            }
        }
        Label {
            visible: !!meter.levels.note
            text: meter.levels.note || ""
            opacity: 0.7
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
    }
}
