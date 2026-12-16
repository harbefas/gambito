import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Global search of the Academy (/): concepts, lessons, stages, book text, notes and study chapters. Type, Up/Down choose, Enter opens, Esc closes.
Rectangle {
    id: root
    objectName: "searchPanel"
    required property var app
    required property Item focusScope
    property var results: []
    property int index: 0
    signal chosen(string kind, string id)
    signal closed()
    readonly property var kindNames: ({concept: "Concept", lesson: "Lesson", stage: "Stage", book: "Book", note: "Note", study: "Study"})
    color: app.bg; z: 20

    function open() { visible = true; field.text = ""; results = []; index = 0; field.forceActiveFocus(); }
    function close() { visible = false; focusScope.forceActiveFocus(); closed(); }
    function choose() { const r = results[index]; if (!r) return; visible = false; focusScope.forceActiveFocus(); chosen(r.kind, r.id); }
    Timer { id: debounce; interval: 180; onTriggered: root.app.send("search_all", {q: field.text}) }
    Connections {
        target: root.app
        function onReplied(cmd, d, failure) { if (cmd === "search_all" && d && root.visible) { root.results = d.results; root.index = 0; } }
    }
    MouseArea { anchors.fill: parent }
    ColumnLayout {
        anchors { fill: parent; margins: 16 } spacing: 8
        ThemedTextField {
            id: field
            objectName: "searchField"
            Layout.fillWidth: true; theme: root.app; placeholderText: "Search concepts, lessons, stages, books, notes, studies"
            onTextEdited: debounce.restart()
            onAccepted: root.choose()
            Keys.onEscapePressed: event => { root.close(); event.accepted = true; }
            Keys.onDownPressed: root.index = Math.min(root.results.length - 1, root.index + 1)
            Keys.onUpPressed: root.index = Math.max(0, root.index - 1)
        }
        ListView {
            id: list
            Layout.fillWidth: true; Layout.fillHeight: true; clip: true; spacing: 2; model: root.results
            currentIndex: root.index; onCurrentIndexChanged: positionViewAtIndex(currentIndex, ListView.Contain)
            delegate: Rectangle {
                required property var modelData
                required property int index
                width: list.width; height: 46; radius: 8; color: index === root.index ? root.app.raised : "transparent"
                Column { anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 10; rightMargin: 10 } spacing: 1
                    Text { width: parent.width; elide: Text.ElideRight; color: root.app.fg; font.pixelSize: 14; text: modelData.title }
                    Text { width: parent.width; elide: Text.ElideRight; color: root.app.muted; font.pixelSize: 11; text: root.kindNames[modelData.kind] + (modelData.snippet ? " · " + modelData.snippet : "") }
                }
                MouseArea { anchors.fill: parent; onClicked: { root.index = index; root.choose(); } }
            }
        }
        Text { Layout.fillWidth: true; color: root.app.muted; font.pixelSize: 12; text: field.text.length < 2 ? "Type at least 2 letters." : root.results.length ? "Enter opens · Esc closes" : "No results." }
    }
}
