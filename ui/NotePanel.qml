import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Personal note on one thing (concept, lesson, stage, book chapter, study chapter): shown under it, N edits, Esc saves and closes.
// Notes live in the daemon (notes.json); `noteKey` is "kind:id". The host calls handleKey() with its keys.
Rectangle {
    id: root
    objectName: "notePanel"
    required property var app
    required property Item focusScope
    property string noteKey: ""
    property string body: ""
    property bool editing: false
    Layout.fillWidth: true
    implicitHeight: editing ? 120 : Math.max(26, shown.implicitHeight + 10)
    radius: 8; color: editing ? app.bg : "transparent"
    border.width: editing ? 1 : 0; border.color: app.accent
    visible: noteKey !== ""

    function edit() { if (!noteKey) return; editing = true; area.text = body; area.forceActiveFocus(); area.cursorPosition = area.length; }
    function save() { if (!editing) return; editing = false; body = area.text; app.send("note_set", {key: noteKey, text: area.text}); focusScope.forceActiveFocus(); }
    function handleKey(key, event) { if (key === "N") { edit(); return true; } return false; }
    onNoteKeyChanged: { body = ""; editing = false; if (noteKey && app) app.send("note_get", {key: noteKey}); }
    Component.onCompleted: if (noteKey) app.send("note_get", {key: noteKey})
    Connections {
        target: root.app
        function onReplied(cmd, d, failure) { if ((cmd === "note_get" || cmd === "note_set") && d && d.key === root.noteKey && !root.editing) root.body = d.text; }
    }
    Text {
        id: shown
        visible: !root.editing; anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 4; rightMargin: 4 }
        wrapMode: Text.WordWrap; font.pixelSize: 12; color: root.body ? root.app.fg : root.app.muted
        text: root.body ? "Note: " + root.body + "   (N edits)" : "No note · N adds one"
    }
    TextArea {
        id: area
        visible: root.editing; anchors { fill: parent; margins: 4 }
        color: root.app.fg; font.pixelSize: 13; wrapMode: TextArea.Wrap; placeholderText: "Your note (Esc saves, empty deletes)"; placeholderTextColor: root.app.muted
        background: null
        Keys.onEscapePressed: event => { root.save(); event.accepted = true; }
    }
}
