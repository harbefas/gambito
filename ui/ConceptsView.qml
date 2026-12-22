import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Academy: the course path (CoursePathView), the course outline (stages, units, lessons) and the concept library (search, filters, live example boards,
// related concepts and backlinks). Lessons start in LessonView through app.lessonRequest.
ColumnLayout {
    id: root
    objectName: "conceptsView"
    required property var app
    required property Item focusScope
    anchors.fill: parent
    spacing: 10
    property string mode: "path"            // path | course | library | stages | books | timeline | detail
    property string listMode: "path"      // the list a detail goes back to
    property var courseData: null
    property var rows: []                   // course outline rows
    property var concepts: []
    property var areas: []
    property string area: ""
    property int stage: 0
    property int index: 0
    property var detail: null
    property int exIdx: 0
    property int ply: 0
    property string error: ""
    readonly property bool typing: search.activeFocus
    readonly property var example: detail && detail.concept.examples.length ? detail.concept.examples[exIdx] : null
    readonly property var links: detail ? detail.related.concat(detail.backlinks.filter(b => !detail.related.some(r => r.id === b.id))) : []
    readonly property var tierNames: ({learn: "Learn", practice: "Practice", master: "Master"})
    readonly property var areaNames: ({tactic: "Tactics", mate: "Mate patterns", endgame: "Endgames", strategy: "Strategy", opening: "Openings", practical: "Practical play"})

    function send(cmd, data) { return app.send(cmd, data || {}); }
    function buildRows() {
        const out = [];
        for (const s of courseData.stages) {
            out.push({kind: "stage", title: s.title});
            for (const u of s.units) {
                out.push({kind: "unit", title: u.title});
                for (const l of u.lessons) out.push({kind: "lesson", id: l.id, title: l.title, steps: l.steps, completed: l.completed, best: l.best, tier: l.tier, checkpoint: l.checkpoint});
            }
        }
        rows = out;
        index = Math.max(0, out.findIndex(r => r.kind === "lesson"));
    }
    function loadConcepts() { send("concept_list", {area: area, stage: stage, search: search.text}); }
    function openFromSearch(kind, id) {
        if (kind === "note") { kind = id.split(":")[0]; id = id.slice(id.indexOf(":") + 1); }
        if (kind === "concept") openConcept(id);
        else if (kind === "lesson") startLesson({lesson: id});
        else if (kind === "stage") { setMode("stages"); stages.openStage(id); }
        else if (kind === "book") { setMode("books"); books.openRef(id); }
        else if (kind === "study") { app.studyOpen = id; app.view = "study"; }
    }
    function sub() { return mode === "stages" ? stages : mode === "books" ? books : mode === "timeline" ? timeline : null; }
    function setMode(m) { mode = m; listMode = m; if (m === "stages") { stages.screen = "list"; stages.index = 0; stages.load(); return; } if (m === "books" || m === "timeline") return; if (m === "path") { send("course_get", {course: "xadrez"}); return; } index = m === "course" ? Math.max(0, rows.findIndex(r => r.kind === "lesson")) : 0; if (m === "library") loadConcepts(); }
    function openConcept(id) { send("concept_get", {concept: id}); }
    function startLesson(req) { app.lessonRequest = req; app.view = "lesson"; }
    function move(d) {
        const n = mode === "course" ? rows.length : concepts.length; if (!n) return;
        let i = index;
        do { i += d; } while (mode === "course" && i >= 0 && i < n && rows[i].kind !== "lesson");
        if (i >= 0 && i < n) index = i;
        list.positionViewAtIndex(index, ListView.Contain);
    }
    function enter() {
        if (mode === "course") { const r = rows[index]; if (r && r.kind === "lesson") startLesson({lesson: r.id}); }
        else if (mode === "library" && concepts[index]) openConcept(concepts[index].id);
    }
    function cycleArea() { const all = [""].concat(areas); area = all[(all.indexOf(area) + 1) % all.length]; index = 0; loadConcepts(); }
    function cycleStage() { stage = (stage + 1) % 5; index = 0; loadConcepts(); }
    function setPly(p) { if (example) ply = Math.max(0, Math.min(example.solution.length, p)); }
    function pct(c) { return c.attempts ? Math.round(100 * c.correct / c.attempts) + "%" : "—"; }

    Connections {
        target: root.app
        function onReplied(cmd, d, failure) {
            if (cmd !== "course_get" && cmd !== "concept_list" && cmd !== "concept_get") return;
            if (failure) { root.error = failure; return; }
            root.error = "";
            if (cmd === "course_get") { root.courseData = d.course; root.buildRows(); if (d.errors.length) root.error = d.errors.length + " content problem(s): " + d.errors[0]; }
            else if (cmd === "concept_list") { root.concepts = d.concepts; root.areas = d.areas; if (root.index >= d.concepts.length) root.index = 0; }
            else { root.detail = d; root.exIdx = 0; root.ply = 0; root.mode = "detail"; }
        }
    }
    Component.onCompleted: {
        app.viewKeys = (key, event) => {
            const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
            if (event.key === Qt.Key_Backspace) { if (root.mode === "detail") { root.mode = root.listMode; return true; } const sub = root.sub(); return !!sub && sub.handleKey("", event); }
            if (key === "F" || (key === "/" && root.mode !== "library" && !(root.mode === "path" && path.season))) { globalSearch.open(); return true; }
            if (root.mode === "detail") {
                if (detailNote.handleKey(key, event)) return true;
                if (key === "r" && root.detail.progress.cracked) { root.startLesson({review: root.detail.concept.id}); return true; }
                if (key === "s" && root.detail.lessons.length) { root.startLesson({lesson: root.detail.lessons[0].id}); return true; }
                if (event.key === Qt.Key_Right || key === "l") { root.setPly(root.ply + 1); return true; }
                if (event.key === Qt.Key_Left || key === "h") { root.setPly(root.ply - 1); return true; }
                if (key === "]" || key === "[") { const n = root.detail.concept.examples.length; if (n) { root.exIdx = (root.exIdx + (key === "]" ? 1 : n - 1)) % n; root.ply = 0; } return true; }
                if (key >= "1" && key <= "9" && root.links[Number(key) - 1]) { root.openConcept(root.links[Number(key) - 1].id); return true; }
                return false;
            }
            if (key === "1") { root.setMode("path"); return true; }
            if (key === "2") { root.setMode("course"); return true; }
            if (key === "3") { root.setMode("library"); return true; }
            if (key === "4") { root.setMode("stages"); return true; }
            if (key === "5") { root.setMode("books"); return true; }
            if (key === "6") { root.setMode("timeline"); return true; }
            if (root.sub()) return root.sub().handleKey(key, event);
            if (root.mode === "path" && !path.season) {
                if (pathNote.handleKey(key, event)) return true;
                if (key === "i" && path.node) { root.setMode("stages"); stages.openStage(path.node.stage); return true; }
            }
            if (root.mode === "path") return path.handleKey(key, event);
            if (key === "j" || event.key === Qt.Key_Down) { root.move(1); return true; }
            if (key === "k" || event.key === Qt.Key_Up) { root.move(-1); return true; }
            if (enter) { root.enter(); return true; }
            if (root.mode === "library") {
                if (key === "/") { search.forceActiveFocus(); return true; }
                if (key === "a") { root.cycleArea(); return true; }
                if (key === "t") { root.cycleStage(); return true; }
            }
            return false;
        };
        send("course_get", {course: "xadrez"});
    }
    Component.onDestruction: if (app.viewKeys) app.viewKeys = null

    PageHeader {
        theme: root.app; title: "Academy"
        subtitle: root.mode === "detail" && root.detail ? root.detail.concept.name : root.mode === "path" ? "Path: lessons by season." : root.mode === "course" ? "Course: lessons by stage." : root.mode === "stages" ? "Stages: goals, books and the exit exam." : root.mode === "books" ? "Books." : root.mode === "timeline" ? "Champions and schools." : "Concept library."
        onBackRequested: root.app.navigateBack()
    }
    RowLayout { spacing: 6; visible: root.mode !== "detail"
        ActionButton { theme: root.app; compact: true; kind: root.mode === "path" ? "primary" : "normal"; label: "Path"; hint: "1"; onClicked: root.setMode("path") }
        ActionButton { theme: root.app; compact: true; kind: root.mode === "course" ? "primary" : "normal"; label: "Course"; hint: "2"; onClicked: root.setMode("course") }
        ActionButton { theme: root.app; compact: true; kind: root.mode === "library" ? "primary" : "normal"; label: "Library"; hint: "3"; onClicked: root.setMode("library") }
        ActionButton { theme: root.app; compact: true; kind: root.mode === "stages" ? "primary" : "normal"; label: "Stages"; hint: "4"; onClicked: root.setMode("stages") }
        ActionButton { theme: root.app; compact: true; kind: root.mode === "books" ? "primary" : "normal"; label: "Books"; hint: "5"; onClicked: root.setMode("books") }
        ActionButton { theme: root.app; compact: true; kind: root.mode === "timeline" ? "primary" : "normal"; label: "Timeline"; hint: "6"; onClicked: root.setMode("timeline") }
        ActionButton { theme: root.app; compact: true; label: "Search"; hint: "/"; onClicked: { root.focusScope.forceActiveFocus(); globalSearch.open(); } }
        ThemedTextField {
            id: search
            objectName: "conceptSearch"
            visible: root.mode === "library"; Layout.preferredWidth: 220; theme: root.app; placeholderText: "Search (/)"
            onTextEdited: root.loadConcepts()
            Keys.onEscapePressed: event => { focus = false; root.focusScope.forceActiveFocus(); event.accepted = true; }
            Keys.onReturnPressed: { focus = false; root.focusScope.forceActiveFocus(); }
        }
        ActionButton { theme: root.app; compact: true; visible: root.mode === "library"; label: root.area ? root.areaNames[root.area] || root.area : "All areas"; hint: "a"; onClicked: root.cycleArea() }
        ActionButton { theme: root.app; compact: true; visible: root.mode === "library"; label: root.stage ? "Stage " + root.stage : "All stages"; hint: "t"; onClicked: root.cycleStage() }
        Item { Layout.fillWidth: true }
    }
    Text { visible: !!root.error; Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.danger; font.pixelSize: 12; text: root.error }

    ListView {
        id: list
        visible: root.mode === "course" || root.mode === "library"; Layout.fillWidth: true; Layout.fillHeight: true; clip: true; spacing: 2
        model: root.mode === "course" ? root.rows : root.concepts
        delegate: Rectangle {
            required property var modelData
            required property int index
            readonly property bool header: root.mode === "course" && modelData.kind !== "lesson"
            width: list.width; height: header ? 30 : 38; radius: 8
            color: !header && index === root.index ? root.app.raised : "transparent"
            border.width: !header && index === root.index ? 1 : 0; border.color: root.app.line
            Text { anchors { left: parent.left; leftMargin: header && modelData.kind === "unit" ? 18 : 12; verticalCenter: parent.verticalCenter } color: header ? (modelData.kind === "stage" ? root.app.fg : root.app.muted) : root.app.fg
                font { pixelSize: header ? 13 : 14; weight: header ? Font.DemiBold : Font.Normal }
                text: header ? modelData.title : modelData.title || modelData.name }
            Text { anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter } color: root.app.muted; font.pixelSize: 12
                text: header ? "" : root.mode === "course" ? (modelData.completed ? "✓ " + modelData.best + "% · " : "") + (root.tierNames[modelData.tier] ? root.tierNames[modelData.tier] + " · " : modelData.checkpoint ? "Checkpoint · " : "") + modelData.steps + " steps"
                    : (modelData.missed ? "missed " + modelData.missed + "× in your games · " : "") + (root.areaNames[modelData.area] || modelData.area) + " · stage " + modelData.stage + " · " + modelData.examples + " ex · " + root.pct(modelData) }
            MouseArea { anchors.fill: parent; enabled: !header; onClicked: { root.index = index; root.focusScope.forceActiveFocus(); root.enter(); } }
        }
    }

    StageView {
        id: stages
        visible: root.mode === "stages"; Layout.fillWidth: true; Layout.fillHeight: true; app: root.app; focusScope: root.focusScope
        onOpenConcept: id => root.openConcept(id)
        onOpenPath: root.setMode("path")
        onOpenTimeline: id => { root.setMode("timeline"); timeline.focusEra(id); }
    }
    BookReader {
        id: books
        visible: root.mode === "books"; Layout.fillWidth: true; Layout.fillHeight: true; app: root.app; focusScope: root.focusScope
        onOpenStudy: id => { root.app.studyOpen = id; root.app.view = "study"; }
    }
    TimelineView {
        id: timeline
        visible: root.mode === "timeline"; Layout.fillWidth: true; Layout.fillHeight: true; app: root.app; focusScope: root.focusScope
        onOpenStage: id => { root.setMode("stages"); stages.openStage(id); }
    }
    SearchPanel {
        id: globalSearch
        visible: false; parent: root.parent; anchors.fill: parent; app: root.app; focusScope: root.focusScope
        onChosen: (kind, id) => root.openFromSearch(kind, id)
    }
    CoursePathView {
        id: path
        visible: root.mode === "path"; Layout.fillWidth: true; Layout.fillHeight: true
        app: root.app; focusScope: root.focusScope; course: root.courseData
        onStart: request => root.startLesson(request)
    }
    NotePanel { id: pathNote; visible: root.mode === "path" && !!path.node && !path.season; app: root.app; focusScope: root.focusScope; noteKey: root.mode === "path" && path.node ? "lesson:" + path.node.id : "" }

    // Concept card
    RowLayout {
        visible: root.mode === "detail" && !!root.detail; Layout.fillWidth: true; Layout.fillHeight: true; spacing: 18
        StudyBoard {
            // Square slot: the text column sits right next to the board instead of across a gap.
            Layout.fillWidth: true; Layout.fillHeight: true; Layout.minimumWidth: 220; Layout.maximumWidth: height
            app: root.app; fen: root.example ? root.example.fens[root.ply] : ""
            flipped: !!root.example && root.example.fens[0].split(" ")[1] === "b"
            // The move just shown: green for the side solving the example, grey for the reply.
            arrows: { const e = root.example; if (!e || !e.ucis || root.ply < 1) return []; const u = e.ucis[root.ply - 1];
                return [{from: u.slice(0, 2), to: u.slice(2, 4), color: (root.ply - 1) % 2 ? root.app.muted : root.app.winColor}]; }
        }
        ColumnLayout {
            Layout.fillWidth: true; Layout.minimumWidth: 300; Layout.maximumWidth: 560; Layout.fillHeight: true; Layout.rightMargin: 16; spacing: 8
            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.muted; font.pixelSize: 12
                text: root.detail ? (root.areaNames[root.detail.concept.area] || root.detail.concept.area) + " · stage " + root.detail.concept.stage + " · attempts " + root.detail.progress.attempts + ", correct " + root.detail.progress.correct + " · mastery " + root.detail.progress.mastery + "/5" + (root.detail.progress.cracked ? " (cracked, due for review)" : "") : "" }
            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; visible: !!root.detail && !!root.detail.missed; color: root.app.danger; font.pixelSize: 13
                text: root.detail && root.detail.missed ? "You missed this " + root.detail.missed + "× in your own games. Those positions come back in quick sessions (e) until you find them three times in a row." : "" }
            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.fg; font.pixelSize: 14; text: root.detail ? root.detail.concept.definition : "" }
            Text { Layout.fillWidth: true; visible: !!root.example; color: root.app.fg; font { pixelSize: 13; weight: Font.DemiBold }
                text: root.example ? "Example " + (root.exIdx + 1) + " of " + root.detail.concept.examples.length + (root.example.caption ? " · " + root.example.caption : "") : "" }
            Text { Layout.fillWidth: true; visible: !!root.example; wrapMode: Text.WordWrap; color: root.app.muted; font { family: root.app.mono; pixelSize: 12 }
                text: root.example ? root.example.solution.map((m, i) => (i === root.ply - 1 ? "[" + m + "]" : m)).join(" ") + (root.example.source ? "\n" + root.example.source : "") : "" }
            Text { Layout.fillWidth: true; visible: !!root.detail && !root.detail.concept.examples.length; wrapMode: Text.WordWrap; color: root.app.muted; font.pixelSize: 12; text: "No examples yet." + (root.detail && root.detail.concept.study ? " Study: " + root.detail.concept.study : "") }
            RowLayout { spacing: 6; visible: !!root.example
                ActionButton { theme: root.app; compact: true; label: "◀"; hint: "h"; onClicked: root.setPly(root.ply - 1) }
                ActionButton { theme: root.app; compact: true; label: "▶"; hint: "l"; onClicked: root.setPly(root.ply + 1) }
                ActionButton { theme: root.app; compact: true; label: "Example"; hint: "]"; onClicked: { const n = root.detail.concept.examples.length; root.exIdx = (root.exIdx + 1) % n; root.ply = 0; } }
            }
            Text { Layout.fillWidth: true; visible: root.links.length > 0; color: root.app.muted; font.pixelSize: 12; text: "Related and linked from" }
            Flow { Layout.fillWidth: true; spacing: 6
                Repeater { model: root.links
                    ActionButton { required property int index; required property var modelData; theme: root.app; compact: true; label: modelData.name; hint: String(index + 1); onClicked: root.openConcept(modelData.id) } }
            }
            NotePanel { id: detailNote; app: root.app; focusScope: root.focusScope; noteKey: root.detail ? "concept:" + root.detail.concept.id : "" }
            ActionButton { theme: root.app; kind: "primary"; compact: true; visible: !!root.detail && root.detail.lessons.length > 0; label: "Start lesson"; hint: "s"; onClicked: root.startLesson({lesson: root.detail.lessons[0].id}) }
            ActionButton { theme: root.app; compact: true; visible: !!root.detail && root.detail.progress.cracked; label: "Review"; hint: "r"; onClicked: root.startLesson({review: root.detail.concept.id}) }
            Item { Layout.fillHeight: true }
        }
    }
}
