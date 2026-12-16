import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Lesson player: explain, tap, move (with automatic replies), choice, place and drill steps, then a results screen like QuickView.
// The daemon judges every answer (lesson_answer); the drill step runs through the drills engine and the daemon reads its outcome.
ColumnLayout {
    id: root
    objectName: "lessonView"
    required property var app
    required property Item focusScope
    anchors.fill: parent
    spacing: 10
    property string phase: "loading"       // loading | step | feedback | done | error
    property string session: ""
    property var lesson: null
    property var step: null
    property var pending: null             // next step, shown after the feedback
    property bool lastStep: false
    property string fen: ""
    property var arrows: []
    property var highlights: []
    property int origin: -1
    property int correct: 0
    property int total: 0
    property var drill: null               // drills engine session of a drill step
    property bool busy: false
    property string message: ""
    property bool bad: false
    property var result: null
    readonly property string type: step ? step.type : ""
    readonly property bool playing: type === "move" || type === "drill"
    readonly property bool typing: input.activeFocus

    function send(cmd, data) { return app.send(cmd, data || {}); }
    function say(text, isBad) { message = text; bad = !!isBad; }
    function squareName(i) { return "abcdefgh"[i % 8] + (8 - Math.floor(i / 8)); }
    function show(s) {
        step = s; pending = null; origin = -1; drill = null; message = ""; bad = false; phase = "step";
        fen = s.fen || ""; arrows = s.arrows || []; highlights = s.highlights || [];
        if (s.type === "drill") { busy = true; send("drill_start", {fen: s.fen, side: s.side, goal: s.goal, moves: s.moves || 0, title: s.prompt || "Lesson drill"}); }
        else if (playing) input.forceActiveFocus();
    }
    function start() {
        phase = "loading"; result = null; correct = 0; total = 0; session = ""; busy = true;
        send("lesson_start", app.lessonRequest || {});
    }
    function answer(a) { if (busy || phase !== "step") return; busy = true; send("lesson_answer", {session: session, answer: a}); }
    function proceed() {
        if (phase !== "feedback") return;
        if (lastStep) { busy = true; send("lesson_finish", {session: session}); return; }
        show(pending);
    }
    function legalFrom(f) { return drill ? drill.legal.filter(u => u.slice(0, 2) === f) : []; }
    function targets() { return origin < 0 ? [] : legalFrom(squareName(origin)).map(u => (8 - Number(u[3])) * 8 + u.charCodeAt(2) - 97); }
    function clicked(sq) {
        focusScope.forceActiveFocus();
        if (phase !== "step" || busy) return;
        const name = squareName(sq);
        if (type === "tap" || type === "place") { answer({square: name}); return; }
        if (type === "drill") {
            if (!drill || drill.status !== "playing") return;
            if (origin < 0) { if (legalFrom(name).length) origin = sq; return; }
            const from = squareName(origin); origin = -1;
            if (from !== name) { busy = true; send("drill_move", {session: drill.session, notation: from + name}); }
            return;
        }
        if (type === "move") {
            const piece = app.decodeFen(fen)[sq] || "";
            if (origin < 0) { if (piece && (piece === piece.toUpperCase()) === (step.side === "white")) origin = sq; return; }
            const from = squareName(origin); origin = -1;
            if (from !== name) answer({move: from + name});
        }
    }
    function submitText() {
        const t = input.text.trim(); if (!t || busy || phase !== "step") return; input.text = "";
        if (type === "move") answer({move: t});
        else if (type === "drill" && drill && drill.status === "playing") { busy = true; send("drill_move", {session: drill.session, notation: t}); }
    }

    Connections {
        target: root.app
        function onReplied(cmd, d, error) {
            if (cmd !== "lesson_start" && cmd !== "lesson_answer" && cmd !== "lesson_finish" && cmd !== "drill_start" && cmd !== "drill_move") return;
            root.busy = false;
            if (error) { if (cmd === "lesson_start") { root.phase = "error"; } root.say(error, true); return; }
            if (cmd === "lesson_start") { root.session = d.session; root.lesson = d.lesson; root.total = d.total; root.show(d.step); }
            else if (cmd === "drill_start" || cmd === "drill_move") {
                if (root.type !== "drill") return;
                root.drill = d; root.fen = d.fen;
                if (d.status !== "playing") root.answer({drill_session: d.session});
            }
            else if (cmd === "lesson_answer") {
                if (d.fen) root.fen = d.reply ? d.reply.fen : d.fen;
                if (d.correct === true) root.say(d.reply ? "Correct. Reply: " + d.reply.san + "." : "Correct.", false);
                else if (d.correct === false) root.say((d.expected ? "Not quite. Answer: " + (Array.isArray(d.expected) ? d.expected.join(", ") : d.expected) + ". " : "Not quite. ") + (d.explanation || ""), true);
                if (d.correct === true && d.explanation && d.step_done) root.say(root.message + " " + d.explanation, false);
                if (!d.step_done) return;
                if (d.correct === true) root.correct++;
                root.pending = d.next; root.lastStep = !!d.finished; root.phase = "feedback"; root.origin = -1;
                if (root.type === "explain") root.proceed();
            }
            else if (cmd === "lesson_finish") { root.result = d; root.phase = "done"; root.xpShown = d.xp ? d.xp.gained : 0; }
        }
    }
    property int xpShown: 0
    Component.onCompleted: {
        app.viewKeys = (key, event) => {
            const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
            if (event.key === Qt.Key_Backspace) { app.view = "concepts"; return true; }
            if (root.phase === "done") { if (enter) { app.view = "concepts"; return true; } return false; }
            if (root.phase === "feedback" && (enter || key === " ")) { root.proceed(); return true; }
            if (root.phase === "step" && root.type === "explain" && (enter || key === " ")) { root.answer({}); return true; }
            if (root.phase === "step" && root.type === "choice" && key >= "1" && key <= "9") { root.answer({choice: Number(key) - 1}); return true; }
            if (root.phase === "step" && root.playing && (enter || key === "m")) { input.forceActiveFocus(); return true; }
            return false;
        };
        start();
    }
    Component.onDestruction: {
        if (app.viewKeys) app.viewKeys = null;
        if (drill) app.send("drill_close", {session: drill.session, quiet: true});
    }

    PageHeader {
        theme: root.app; title: root.lesson ? root.lesson.title : "Lesson"
        subtitle: root.phase === "done" ? "Lesson complete." : root.step ? "Step " + (root.step.index + 1) + " of " + root.step.total : ""
        backObjectName: "lessonBack"
        onBackRequested: root.app.view = "concepts"
    }
    Rectangle {
        Layout.fillWidth: true; height: 6; radius: 3; color: root.app.line; visible: !!root.step && root.phase !== "done"
        Rectangle { height: parent.height; radius: 3; color: root.app.accent; width: root.step ? parent.width * (root.step.index + (root.phase === "feedback" ? 1 : 0)) / root.step.total : 0; Behavior on width { NumberAnimation { duration: 250 } } }
    }

    RowLayout {
        visible: root.phase === "step" || root.phase === "feedback"
        Layout.fillWidth: true; Layout.fillHeight: true; spacing: 18
        StudyBoard {
            Layout.fillWidth: true; Layout.fillHeight: true; Layout.minimumWidth: 220
            app: root.app; fen: root.fen; flipped: !!root.step && root.step.side === "black"
            arrows: root.arrows; highlights: root.highlights; selected: root.origin; targets: root.targets()
            onSquareClicked: square => root.clicked(square)
        }
        ColumnLayout {
            Layout.preferredWidth: 340; Layout.maximumWidth: 340; Layout.fillHeight: true; spacing: 10
            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.fg; font { pixelSize: root.type === "explain" ? 14 : 15; weight: root.type === "explain" ? Font.Normal : Font.DemiBold }
                text: !root.step ? "" : root.type === "explain" ? root.step.text : root.step.prompt }
            Text { Layout.fillWidth: true; visible: root.type === "tap" || root.type === "place"; color: root.app.muted; font.pixelSize: 12; wrapMode: Text.WordWrap
                text: root.type === "place" ? "Click the square for the " + (root.step ? root.step.piece : "") + "." : "Click a square on the board." }
            Text { Layout.fillWidth: true; visible: root.type === "drill"; color: root.app.muted; font.pixelSize: 12; wrapMode: Text.WordWrap
                text: root.step ? "Goal: " + (root.step.goal === "win" ? "win" : "hold the draw") + ". " + (root.busy && !!root.drill ? "Stockfish is thinking…" : "Your move.") : "" }
            Repeater {
                model: root.type === "choice" && root.phase === "step" ? root.step.options : []
                ActionButton { required property int index; required property string modelData
                    Layout.fillWidth: true; theme: root.app; label: modelData; hint: String(index + 1); onClicked: root.answer({choice: index}) }
            }
            Text { Layout.fillWidth: true; visible: !!root.message; wrapMode: Text.WordWrap; text: root.message; color: root.bad ? root.app.danger : root.app.winColor; font.pixelSize: 14 }
            ThemedTextField {
                id: input
                objectName: "lessonInput"
                Layout.fillWidth: true; theme: root.app; visible: root.phase === "step" && root.playing
                placeholderText: "Move, e.g. Nf3"
                onAccepted: root.submitText()
                Keys.onEscapePressed: event => { focus = false; root.focusScope.forceActiveFocus(); event.accepted = true; }
            }
            RowLayout { spacing: 6
                ActionButton { theme: root.app; compact: true; kind: "primary"; visible: root.phase === "step" && root.type === "explain"; label: "Continue"; hint: "Enter"; onClicked: root.answer({}) }
                ActionButton { theme: root.app; compact: true; kind: "primary"; visible: root.phase === "feedback"; label: root.lastStep ? "Finish" : "Next"; hint: "Enter"; onClicked: root.proceed() }
            }
            Item { Layout.fillHeight: true }
        }
    }

    Item {
        visible: root.phase === "done"; Layout.fillWidth: true; Layout.fillHeight: true
        ColumnLayout {
            anchors.centerIn: parent; width: Math.min(parent.width - 24, 420); spacing: 14
            Text { Layout.alignment: Qt.AlignHCenter; color: root.app.accent; font { pixelSize: 44; weight: Font.Bold } text: "+" + root.xpShown + " XP" }
            Text { Layout.alignment: Qt.AlignHCenter; color: root.app.fg; font.pixelSize: 15; text: root.result ? root.result.correct + " of " + root.result.total + " correct (" + root.result.percent + "%)" : "" }
            Text { Layout.alignment: Qt.AlignHCenter; visible: !!root.result && root.result.perfect; color: root.app.winColor; font { pixelSize: 16; weight: Font.DemiBold } text: "Perfect lesson! +10 XP bonus" }
            ActionButton { Layout.alignment: Qt.AlignHCenter; theme: root.app; kind: "primary"; label: "Back to the course"; hint: "Enter"; onClicked: root.app.view = "concepts" }
        }
    }
    Text { visible: root.phase === "error"; Layout.fillWidth: true; Layout.fillHeight: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; wrapMode: Text.WordWrap; color: root.app.muted; font.pixelSize: 15; text: root.message }
    Text { visible: root.phase === "loading"; Layout.fillWidth: true; Layout.fillHeight: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; color: root.app.muted; text: "Loading the lesson…" }
}
