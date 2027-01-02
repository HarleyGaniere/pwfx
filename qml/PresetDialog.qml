import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs

// Lists saved presets; saves, loads and deletes them. The owner fills
// `presets` (from the backend) in `refresh` and handles the signals.
Dialog {
    id: dialog

    property string info: ""
    property string loadText: qsTr("Load")
    property var presets: []
    property int current: -1
    signal refresh()
    signal save(string name)
    signal load(string file)
    signal remove(string file)
    // Shows Import… and Export… for presets kept as files elsewhere.
    property bool transfer: false
    signal importFile(url file)
    signal exportFile(string preset, url file)

    readonly property var selected: current >= 0 && current < presets.length ? presets[current] : null

    // Mirrors the file naming, so a name that would replace a preset is noticed.
    function slug(s) {
        s = s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "")
        return (s.length ? s : "chain").slice(0, 40).replace(/-+$/, "")
    }
    readonly property bool replaces: {
        if (!nameField.text.trim().length) return false
        const s = slug(nameField.text)
        return presets.some(p => slug(p.name) === s)
    }

    modal: true
    anchors.centerIn: parent
    width: Math.min(parent ? parent.width - 40 : 640, 640)
    height: Math.min(parent ? parent.height - 40 : 520, 520)
    standardButtons: Dialog.Close

    onAboutToShow: {
        current = -1
        nameField.text = ""
        refresh()
    }
    onOpened: nameField.forceActiveFocus()

    ColumnLayout {
        anchors.fill: parent

        Label {
            Layout.fillWidth: true
            text: dialog.info
            visible: text.length > 0
            wrapMode: Text.WordWrap
        }

        Frame {
            Layout.fillWidth: true
            Layout.fillHeight: true
            padding: 1

            ListView {
                id: list
                anchors.fill: parent
                clip: true
                model: dialog.presets
                currentIndex: dialog.current
                ScrollBar.vertical: ScrollBar {}

                delegate: ItemDelegate {
                    required property var modelData
                    required property int index
                    width: ListView.view.width
                    highlighted: index === dialog.current
                    text: modelData.info.length ? modelData.name + "\n" + modelData.info : modelData.name
                    onClicked: {
                        dialog.current = index
                        nameField.text = modelData.name
                    }
                    onDoubleClicked: dialog.load(modelData.file)
                }

                Label {
                    anchors.centerIn: parent
                    visible: list.count === 0
                    text: qsTr("No presets saved yet.")
                    opacity: 0.7
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Button {
                text: dialog.loadText
                icon.name: "document-open"
                enabled: dialog.selected !== null
                onClicked: dialog.load(dialog.selected.file)
            }
            Button {
                text: qsTr("Delete")
                icon.name: "edit-delete"
                enabled: dialog.selected !== null
                onClicked: confirmDelete.open()
            }
            Item { Layout.fillWidth: true }
            Button {
                visible: dialog.transfer
                text: qsTr("Import…")
                icon.name: "document-import"
                onClicked: importDialog.open()
                ToolTip.text: qsTr("Add chain presets from a file: one exported from pwfx, or a whole pwfx.json settings file")
                ToolTip.visible: hovered
                ToolTip.delay: 600
            }
            Button {
                visible: dialog.transfer
                text: qsTr("Export…")
                icon.name: "document-export"
                enabled: dialog.selected !== null
                onClicked: exportDialog.open()
                ToolTip.text: qsTr("Save the selected preset as a file, to back it up or share it")
                ToolTip.visible: hovered
                ToolTip.delay: 600
            }
        }

        MenuSeparator { Layout.fillWidth: true }

        RowLayout {
            Layout.fillWidth: true
            Label { text: qsTr("Save current as:") }
            TextField {
                id: nameField
                Layout.fillWidth: true
                placeholderText: qsTr("Preset name")
                onAccepted: saveButton.clicked()
            }
            Button {
                id: saveButton
                text: dialog.replaces ? qsTr("Replace") : qsTr("Save")
                icon.name: "document-save"
                enabled: nameField.text.trim().length > 0
                onClicked: {
                    dialog.save(nameField.text.trim())
                    dialog.current = -1
                    dialog.refresh()
                }
            }
        }
        Label {
            Layout.fillWidth: true
            visible: dialog.replaces
            text: qsTr("A preset with this name exists and will be replaced.")
            wrapMode: Text.WordWrap
            opacity: 0.8
        }
    }

    MessageDialog {
        id: confirmDelete
        title: qsTr("Delete preset")
        text: dialog.selected ? qsTr("Delete the preset “%1”?").arg(dialog.selected.name) : ""
        buttons: MessageDialog.Yes | MessageDialog.No
        onButtonClicked: (button) => {
            if (button === MessageDialog.Yes && dialog.selected) {
                dialog.remove(dialog.selected.file)
                dialog.current = -1
                dialog.refresh()
            }
        }
    }

    FileDialog {
        id: importDialog
        title: qsTr("Import Chain Presets")
        fileMode: FileDialog.OpenFile
        nameFilters: [qsTr("pwfx chains (*.json)"), qsTr("All files (*)")]
        onAccepted: {
            dialog.importFile(selectedFile)
            dialog.current = -1
            dialog.refresh()
        }
    }
    FileDialog {
        id: exportDialog
        title: qsTr("Export Chain Preset")
        fileMode: FileDialog.SaveFile
        nameFilters: [qsTr("pwfx chain (*.json)")]
        defaultSuffix: "json"
        onAccepted: dialog.exportFile(dialog.selected.file, selectedFile)
    }
}
