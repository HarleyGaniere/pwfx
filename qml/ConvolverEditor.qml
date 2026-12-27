import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import org.pwfx

// Impulse response (convolution) editor.
ColumnLayout {
    id: editor

    property var effect: null
    signal modified()

    // Files in pwfx's impulse response folder (~/.config/pwfx/ir).
    property var library: []
    property string copyError: ""
    function refreshLibrary() { library = JSON.parse(Backend.irFiles()) }
    Component.onCompleted: refreshLibrary()

    // A file picked with Browse… is copied into the folder first (when
    // copyBox is ticked), so the chain keeps working if the original moves.
    function chooseFile(path) {
        copyError = ""
        if (copyBox.checked) {
            const r = JSON.parse(Backend.copyIr(path))
            if (r.ok)
                path = r.path
            else
                copyError = r.error
            refreshLibrary()
        }
        setFile(path)
    }

    function touch() {
        effect = Object.assign({}, effect)
        modified()
    }

    function setFile(path) {
        effect.file = path.trim()
        effect.fileChannels = effect.file.length ? Backend.audioFileChannels(effect.file) : 0
        if (effect.fileChannels === 1)
            effect.perChannel = false
        else if (effect.fileChannels > 1)
            effect.perChannel = true
        touch()
    }

    readonly property string info: {
        if (!effect) return ""
        const f = effect.file
        if (copyError.length) return "⚠ " + copyError
        if (!f.length) return qsTr("No file selected. The effect is skipped until you choose one.")
        if (f !== "/hilbert" && f !== "/dirac" && !Backend.fileExists(f)) return qsTr("⚠ The file does not exist.")
        if (effect.fileChannels === 1) return qsTr("Mono file")
        if (effect.fileChannels === 2) return qsTr("Stereo file")
        if (effect.fileChannels > 2) return qsTr("%1-channel file").arg(effect.fileChannels)
        return ""
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 10

        Label { text: qsTr("File:"); Layout.alignment: Qt.AlignRight }
        RowLayout {
            Layout.fillWidth: true
            TextField {
                id: fileField
                Layout.fillWidth: true
                placeholderText: qsTr("Impulse response file (WAV, FLAC, …)")
                text: editor.effect ? editor.effect.file : ""
                onEditingFinished: if (editor.effect && text.trim() !== editor.effect.file) editor.setFile(text)
            }
            Button {
                text: qsTr("Browse…")
                icon.name: "document-open"
                onClicked: fileDialog.open()
            }
        }

        Label { text: qsTr("Saved:"); Layout.alignment: Qt.AlignRight }
        RowLayout {
            Layout.fillWidth: true
            ComboBox {
                id: libraryCombo
                Layout.fillWidth: true
                model: editor.library
                textRole: "name"
                enabled: editor.library.length > 0
                currentIndex: {
                    if (!editor.effect) return -1
                    for (let i = 0; i < editor.library.length; ++i)
                        if (editor.library[i].path === editor.effect.file) return i
                    return -1
                }
                displayText: currentIndex >= 0 ? currentText
                    : editor.library.length ? qsTr("Choose a saved file…") : qsTr("No saved files yet")
                onActivated: (i) => { editor.copyError = ""; editor.setFile(editor.library[i].path) }
                onPressedChanged: if (pressed) editor.refreshLibrary()
            }
            Button {
                text: qsTr("Open Folder")
                icon.name: "folder-open"
                onClicked: Backend.openIrDir()
                ToolTip.text: qsTr("Files you put in this folder appear in the Saved list.")
                ToolTip.visible: hovered
                ToolTip.delay: 600
            }
        }

        Item { width: 1; height: 1 }
        CheckBox {
            id: copyBox
            checked: true
            text: qsTr("Copy files chosen with Browse… into the saved folder")
            ToolTip.text: qsTr("The chain then keeps working if the original is moved or deleted.")
            ToolTip.visible: hovered
            ToolTip.delay: 600
        }

        Item { width: 1; height: 1; visible: infoLabel.visible }
        Hint {
            id: infoLabel
            text: editor.info
            visible: text.length > 0
            Layout.fillWidth: true
        }

        Label { text: qsTr("Channels:"); Layout.alignment: Qt.AlignRight }
        ComboBox {
            Layout.fillWidth: true
            model: [qsTr("Match file channels to speakers (L→L, R→R)"), qsTr("Use the first file channel for every speaker")]
            currentIndex: editor.effect && !editor.effect.perChannel ? 1 : 0
            onActivated: (i) => { editor.effect.perChannel = i === 0; editor.touch() }
        }

        Label { text: qsTr("Gain:"); Layout.alignment: Qt.AlignRight }
        PwSpinBox {
            realFrom: -60; realTo: 24; realStep: 0.5; decimals: 1; suffix: "dB"
            realValue: editor.effect ? editor.effect.irGainDb : 0
            onRealValueModified: (v) => { editor.effect.irGainDb = v; editor.touch() }
        }

        Label { text: qsTr("Delay:"); Layout.alignment: Qt.AlignRight }
        RowLayout {
            SpinBox {
                from: 0; to: 2000000000; editable: true; stepSize: 1
                value: editor.effect ? editor.effect.irDelay : 0
                onValueModified: { editor.effect.irDelay = value; editor.touch() }
                wheelEnabled: activeFocus
            }
            Label { text: qsTr("samples") }
        }

        Label { text: qsTr("Start offset:"); Layout.alignment: Qt.AlignRight }
        RowLayout {
            SpinBox {
                from: 0; to: 2000000000; editable: true; stepSize: 100
                value: editor.effect ? editor.effect.irOffset : 0
                onValueModified: { editor.effect.irOffset = value; editor.touch() }
                wheelEnabled: activeFocus
            }
            Label { text: qsTr("samples skipped at the start of the file") }
        }

        Label { text: qsTr("Length:"); Layout.alignment: Qt.AlignRight }
        RowLayout {
            SpinBox {
                from: 0; to: 2000000000; editable: true; stepSize: 1000
                value: editor.effect ? editor.effect.irLength : 0
                onValueModified: { editor.effect.irLength = value; editor.touch() }
                textFromValue: (v, locale) => v === 0 ? qsTr("Whole file") : String(v)
                valueFromText: (t, locale) => { const n = parseInt(t); return isNaN(n) ? 0 : n }
                wheelEnabled: activeFocus
            }
            Label { text: qsTr("samples (shorter responses use less CPU)") }
        }
    }

    Hint {
        Layout.fillWidth: true
        Layout.topMargin: 8
        text: qsTr("Use this for room correction, speaker or headphone correction, reverbs and HRTF or crossfeed "
                   + "impulses. The file is resampled to the graph rate if needed. A stereo file gives each "
                   + "speaker its own response.")
    }

    Item { Layout.fillHeight: true }

    FileDialog {
        id: fileDialog
        title: qsTr("Select impulse response")
        nameFilters: [qsTr("Audio files (*.wav *.flac *.aif *.aiff *.ogg *.caf *.w64 *.rf64 *.irs)"), qsTr("All files (*)")]
        currentFolder: Backend.irDirUrl()
        onAccepted: editor.chooseFile(Backend.urlToPath(selectedFile.toString()))
    }
}
