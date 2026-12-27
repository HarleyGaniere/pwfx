import QtQuick
import QtTest
import "../../qml"

// Typing into PwSpinBox must not commit (and so apply) on every keystroke.
Item {
    width: 400
    height: 120

    PwSpinBox {
        id: box
        width: 200
        realFrom: 10; realTo: 24000; decimals: 1; suffix: "Hz"
        realValue: 100
        property var received: []
        onRealValueModified: (v) => { received.push(v); realValue = v }
    }
    TextInput { id: other; y: 60; width: 100; height: 30 }

    TestCase {
        name: "PwSpinBox"
        when: windowShown

        function init() {
            box.realValue = 100
            box.received = []
            other.forceActiveFocus()
        }

        function type(text) {
            box.contentItem.forceActiveFocus()
            box.contentItem.selectAll()
            for (const ch of text)
                keyClick(ch)
        }

        function test_typing_commits_once_on_enter() {
            type("200")
            compare(box.received.length, 0, "no value while typing")
            compare(box.realValue, 100)
            keyClick(Qt.Key_Return)
            compare(box.received, [200])
            compare(box.realValue, 200)
            compare(box.contentItem.text, "200.0 Hz")
        }

        function test_commits_on_focus_loss() {
            type("1500")
            other.forceActiveFocus()
            compare(box.received, [1500])
            compare(box.contentItem.text, "1500.0 Hz")
        }

        function test_out_of_range_is_clamped_on_commit() {
            type("5")
            keyClick(Qt.Key_Return)
            compare(box.realValue, 10)
            type("99999")
            keyClick(Qt.Key_Return)
            compare(box.realValue, 24000)
        }

        function test_escape_reverts() {
            type("300")
            keyClick(Qt.Key_Escape)
            compare(box.contentItem.text, "100.0 Hz")
            other.forceActiveFocus()
            compare(box.received.length, 0)
        }

        function test_follows_outside_changes() {
            type("250")
            keyClick(Qt.Key_Return)
            box.realValue = 4000 // e.g. Flatten or Import
            compare(box.contentItem.text, "4000.0 Hz")
        }

        function test_arrow_keys_step() {
            box.contentItem.forceActiveFocus()
            keyClick(Qt.Key_Up)
            compare(box.received.length, 1)
            compare(box.realValue, 101)
        }
    }
}
