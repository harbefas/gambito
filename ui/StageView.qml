import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Stage screens (Academy mode 4): "How this course works" and one screen per stage with its goals, concepts (open the library card), books and the
// exit exam. Exam items tick by themselves where the daemon can compute them (test score, Lichess rating held, drills, concept mastery); the others
// are manual checkboxes (x or Space). Keys come from ConceptsView.handleKey().
Item {
    id: root
    objectName: "stageView"
    required property var app
    required property Item focusScope
    property string screen: "list"             // list | about | stage
    property var stages: []
    property var about: []
    property var stage: null
    property var rows: []
    property int index: 0
    signal openConcept(string id)
    signal openPath()
    signal openTimeline(string era)
    readonly property var row: rows[index] || null

    function load() { app.send("ref_list", {}); }
    function openStage(id) { screen = "stage"; stage = null; app.send("ref_stage", {stage: id}); }
    function openAbout() { screen = "about"; app.send("ref_about", {}); }
    function build() {
        const s = stage, out = [];
        out.push({kind: "head", text: "Goals"});
        for (const g of s.goals) out.push({kind: "text", text: "• " + g});
        out.push({kind: "head", text: "Concepts (Enter opens the card)"});
        for (const c of s.concepts) out.push({kind: "concept", id: c.id, text: c.name, mastery: c.mastery});
        if (s.topics.length) out.push({kind: "text", text: "Also: " + s.topics.join(" · ") + " (no library card yet)"});
        if (s.books.length) out.push({kind: "head", text: "Books, in order"});
        s.books.forEach((b, i) => out.push({kind: "text", text: (i + 1) + ". " + (b.author ? b.author + ", " : "") + b.title + (b.notes ? " — " + b.notes : "") + (b.calibre ? "  [Calibre " + b.calibre + "]" : "")}));
        out.push({kind: "head", text: "Exit exam · " + s.exam_done + " of " + s.exam.length + " done"});
        for (const e of s.exam) out.push({kind: "exam", item: e});
        rows = out; index = Math.max(0, out.findIndex(r => r.kind === "concept" || r.kind === "exam"));
    }
    function selectable(r) { return r && (r.kind === "concept" || r.kind === "exam"); }
    function move(d) { let i = index; do { i += d; } while (i >= 0 && i < rows.length && !selectable(rows[i])); if (i >= 0 && i < rows.length) { index = i; list.positionViewAtIndex(i, ListView.Contain); } }
    function examMark(e) { return e.done ? "☑" : "☐"; }
    function toggle() {
        const r = row; if (!r || r.kind !== "exam" || r.item.auto && r.item.ok !== null) return;
        app.send("ref_exam_set", {stage: stage.id, item: r.item.id, checked: !r.item.checked});
        app.send("ref_stage", {stage: stage.id});
    }
    function handleKey(key, event) {
        const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
        if (event.key === Qt.Key_Backspace) { if (screen !== "list") { screen = "list"; index = 0; return true; } return false; }
        if (screen === "list") {
            if (key === "j" || event.key === Qt.Key_Down) { index = Math.min(stages.length, index + 1); return true; }
            if (key === "k" || event.key === Qt.Key_Up) { index = Math.max(0, index - 1); return true; }
            if (enter) { if (index === 0) openAbout(); else openStage(stages[index - 1].id); return true; }
            return false;
        }
        if (screen === "about") return false;
        if (note.handleKey(key, event)) return true;
        if (key === "j" || event.key === Qt.Key_Down) { move(1); return true; }
        if (key === "k" || event.key === Qt.Key_Up) { move(-1); return true; }
        if (enter && row && row.kind === "concept") { openConcept(row.id); return true; }
        if (key === "x" || key === " ") { toggle(); return true; }
        if (key === "p") { openPath(); return true; }
        if (key === "t") { openTimeline(stage.id); return true; }
        return false;
    }
    Component.onCompleted: load()
    Connections {
        target: root.app
        function onReplied(cmd, d, failure) {
            if (!d) return;
            if (cmd === "ref_list") root.stages = d.stages;
            else if (cmd === "ref_about") root.about = d.about;
            else if (cmd === "ref_stage") { const keep = root.stage && root.stage.id === d.stage.id ? root.index : -1; root.stage = d.stage; root.build(); if (keep >= 0) root.index = Math.min(keep, root.rows.length - 1); }
        }
    }

    // List of stages
    ListView {
        id: stageList
        visible: root.screen === "list"; anchors.fill: parent; clip: true; spacing: 2
        model: 1 + root.stages.length
        delegate: Rectangle {
            required property int index
            readonly property var s: index > 0 ? root.stages[index - 1] : null
            width: stageList.width; height: 56; radius: 8; color: index === root.index ? root.app.raised : "transparent"
            border.width: index === root.index ? 1 : 0; border.color: root.app.line
            Column { anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 12; rightMargin: 12 } spacing: 2
                Text { width: parent.width; elide: Text.ElideRight; color: root.app.fg; font { pixelSize: 14; weight: Font.DemiBold }
                    text: s ? (s.title || "Stage " + s.id) + (s.season ? " · " + s.season : "") : "How this course works" }
                Text { width: parent.width; elide: Text.ElideRight; color: root.app.muted; font.pixelSize: 12
                    text: s ? s.rating + " · " + s.focus : "Honest framing, the training week, the thinking process, the coach's role" }
            }
            MouseArea { anchors.fill: parent; onClicked: { root.index = index; root.focusScope.forceActiveFocus(); root.handleKey("", {key: Qt.Key_Return}); } }
        }
    }
    // How this course works
    Flickable {
        visible: root.screen === "about"; anchors.fill: parent; clip: true; contentHeight: aboutCol.height; boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { }
        Column { id: aboutCol; width: parent.width - 12; spacing: 8
            Repeater { model: root.about
                Column { required property var modelData; width: aboutCol.width; spacing: 4
                    Text { width: parent.width; color: root.app.accent; font { pixelSize: 15; weight: Font.DemiBold } text: modelData.title }
                    Text { width: parent.width; wrapMode: Text.WordWrap; color: root.app.fg; font.pixelSize: 13; lineHeight: 1.15; text: modelData.text }
                }
            }
            Text { width: parent.width; color: root.app.muted; font.pixelSize: 12; text: "Backspace returns" }
        }
    }
    // One stage
    ColumnLayout {
        visible: root.screen === "stage" && !!root.stage; anchors.fill: parent; spacing: 6
        Text { Layout.fillWidth: true; color: root.app.accent; font { pixelSize: 11; weight: Font.DemiBold; capitalization: Font.AllUppercase }
            text: root.stage ? root.stage.rating + " · " + root.stage.season : "" }
        Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.fg; font { pixelSize: 18; weight: Font.Bold } text: root.stage ? root.stage.title : "" }
        Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.muted; font.pixelSize: 12; text: root.stage ? root.stage.focus : "" }
        ListView {
            id: list
            Layout.fillWidth: true; Layout.fillHeight: true; clip: true; spacing: 2; model: root.rows
            delegate: Rectangle {
                required property var modelData
                required property int index
                readonly property bool sel: index === root.index && root.selectable(modelData)
                width: list.width; height: label.implicitHeight + 10; radius: 6; color: sel ? root.app.raised : "transparent"
                Text {
                    id: label
                    anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: modelData.kind === "head" ? 4 : 12; rightMargin: 8 }
                    wrapMode: Text.WordWrap
                    color: modelData.kind === "head" ? root.app.accent : modelData.kind === "exam" ? (modelData.item.done ? root.app.winColor : root.app.fg) : modelData.kind === "text" ? root.app.muted : root.app.fg
                    font { pixelSize: modelData.kind === "head" ? 13 : 13; weight: modelData.kind === "head" ? Font.DemiBold : Font.Normal }
                    text: modelData.kind === "exam" ? root.examMark(modelData.item) + " " + modelData.item.text
                            + (modelData.item.auto && modelData.item.ok !== null ? "  · auto" : modelData.item.auto ? "  · auto, no data" : "  · manual (x)") + (modelData.item.detail ? "\n     " + modelData.item.detail : "")
                        : modelData.kind === "concept" ? modelData.text + "   " + "●".repeat(modelData.mastery) + "○".repeat(5 - modelData.mastery)
                        : modelData.text
                }
                MouseArea { anchors.fill: parent; enabled: root.selectable(modelData); onClicked: { root.index = index; root.focusScope.forceActiveFocus(); if (modelData.kind === "concept") root.openConcept(modelData.id); else root.toggle(); } }
            }
        }
        NotePanel { id: note; app: root.app; focusScope: root.focusScope; noteKey: root.stage ? "stage:" + root.stage.id : "" }
        Text { Layout.fillWidth: true; color: root.app.muted; font.pixelSize: 12; text: "j/k move · Enter concept · x tick (manual) · N note · p path · t timeline · Backspace back" }
    }
    Text { visible: root.screen === "stage" && !root.stage; anchors.centerIn: parent; color: root.app.muted; text: "Loading…" }
}
