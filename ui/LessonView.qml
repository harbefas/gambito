import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Lesson player: explain, tap, move (with automatic replies), choice, place and drill steps, then a results screen like QuickView.
// A wrong answer can be retried twice (the daemon explains a wrong move with an engine line); h reveals the next hint (costs credit);
// steps with a time_limit (Master tier) count down and are given up when the clock runs out.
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
    property bool hits: false       // highlights mark the pieces the last move attacks
    readonly property var pieceNames: ({k: "king", q: "queen", r: "rook", b: "bishop", n: "knight", p: "pawn"})
    // "Nd2+ attacks the king and the queen" from the squares a correct move hits.
    function hitText(san, fen, squares) {
        const board = app.decodeFen(fen), names = squares.map(q => pieceNames[(board[(8 - Number(q[1])) * 8 + q.charCodeAt(0) - 97] || "").toLowerCase()]).filter(n => n);
        return names.length ? san + " attacks the " + (names.length > 1 ? names.slice(0, -1).join(", the ") + " and the " + names[names.length - 1] : names[0]) + "." : "";
    }
    property int origin: -1
    property int correct: 0
    property int total: 0
    property var legal: []                 // legal moves (UCI) of the current move-step position
    property var drill: null               // drills engine session of a drill step
    property bool busy: false
    property string message: ""
    property bool bad: false
    property var result: null
    property int hintsUsed: 0
    property int timeLeft: 0
    readonly property string type: step ? step.type : ""
    readonly property bool playing: type === "move" || type === "drill"
    readonly property bool typing: input.activeFocus

    function send(cmd, data) { return app.send(cmd, data || {}); }
    function say(text, isBad) { message = text; bad = !!isBad; }
    function squareName(i) { return "abcdefgh"[i % 8] + (8 - Math.floor(i / 8)); }
    function show(s) {
        replyTimer.stop(); replyTimer.reply = null; hits = false;
        step = s; pending = null; origin = -1; drill = null; legal = s.legal || []; message = ""; bad = false; phase = "step"; hintsUsed = 0; timeLeft = s.time_limit || 0;
        if (s.time_limit) send("lesson_answer", {session: session, answer: {ready: true}});
        fen = s.fen || ""; arrows = s.arrows || []; highlights = s.highlights || [];
        // "How it works": an explain arrow that hits two or more pieces marks them, like after a correct move.
        if (s.hits) { highlights = s.hits; hits = true; }
        if (s.type === "drill") { busy = true; send("drill_start", {fen: s.fen, side: s.side, goal: s.goal, moves: s.moves || 0, title: s.prompt || "Lesson drill"}); }
        else focusScope.forceActiveFocus();   // the move field takes focus only on m or Enter
    }
    onPhaseChanged: if (phase !== "step") focusScope.forceActiveFocus()
    function start() {
        phase = "loading"; result = null; correct = 0; total = 0; session = ""; busy = true;
        send("lesson_start", app.lessonRequest || {});
    }
    function answer(a) { if (busy || phase !== "step") return; if (replyTimer.running) { replyTimer.stop(); replyTimer.triggered(); } busy = true; send("lesson_answer", {session: session, answer: a}); }
    function hint() { if (busy || phase !== "step" || !step || !step.hints || hintsUsed >= step.hints) return; send("lesson_answer", {session: session, answer: {hint: true}}); }
    function proceed() {
        if (phase !== "feedback") return;
        if (lastStep) { busy = true; send("lesson_finish", {session: session}); return; }
        show(pending);
    }
    function legalMoves() { return drill ? drill.legal || [] : legal; }
    function legalFrom(f) { return legalMoves().filter(u => u.slice(0, 2) === f); }
    function targets() { return origin < 0 ? [] : legalFrom(squareName(origin)).map(u => (8 - Number(u[3])) * 8 + u.charCodeAt(2) - 97); }
    function own(sq) {
        const piece = app.decodeFen(fen)[sq] || "";
        const side = type === "drill" && drill ? drill.side || step.side : step ? step.side : "";
        return !!piece && (piece === piece.toUpperCase()) === (side === "white");
    }
    // Plays from -> to on a move or drill step; only a legal move is sent (a pawn reaching the last rank promotes to a queen).
    function tryMove(from, to) {
        origin = -1;
        if (from === to || busy || phase !== "step") return;
        const f = squareName(from) + squareName(to);
        const c = legalFrom(squareName(from)).filter(u => u.slice(0, 4) === f);
        if (!c.length) return;
        const uci = c.find(u => u.length === 5 && u[4] === "q") || c[0];
        if (type === "drill") { busy = true; send("drill_move", {session: drill.session, notation: uci}); }
        else answer({move: uci});
    }
    function clicked(sq) {
        focusScope.forceActiveFocus();
        if (phase !== "step" || busy) return;
        const name = squareName(sq);
        if (type === "tap" || type === "place") { answer({square: name}); return; }
        if (type === "drill" && (!drill || drill.status !== "playing")) return;
        if (type !== "move" && type !== "drill") return;
        if (origin === sq) { origin = -1; return; }
        if (own(sq)) { origin = sq; return; }
        if (origin >= 0) tryMove(origin, sq);
    }
    function dragStarted(sq) { focusScope.forceActiveFocus(); if (phase === "step" && !busy && (type === "move" || type === "drill")) origin = sq; }
    function dropped(from, to) { if (phase === "step" && !busy && (type === "move" || type === "drill")) tryMove(from, to); else origin = -1; }
    function submitText() {
        const t = input.text.trim(); if (!t || busy || phase !== "step") return; input.text = "";
        if (type === "move") answer({move: t});
        else if (type === "drill" && drill && drill.status === "playing") { busy = true; send("drill_move", {session: drill.session, notation: t}); }
        focusScope.forceActiveFocus();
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
                if (d.ready) return;
                if (d.hint !== undefined) { root.hintsUsed = d.hints_used; root.say("Hint " + d.hints_used + ": " + d.hint, false); return; }
                if (d.retry) { root.say("Not quite. Try again (" + d.retries_left + " left)." + (d.refutation ? " " + d.refutation : ""), true); root.origin = -1; return; }
                const arrow = (u, c) => ({from: u.slice(0, 2), to: u.slice(2, 4), color: c});
                if (d.correct === true && d.uci) {
                    // First the position after your move, with what the moved piece now hits; the reply follows a moment later.
                    root.fen = d.fen; root.arrows = [arrow(d.uci, root.app.winColor)]; root.highlights = d.attacks || []; root.hits = true;
                    if (d.reply) { replyTimer.reply = d.reply; replyTimer.restart(); }
                } else if (d.fen) root.fen = d.reply ? d.reply.fen : d.fen;
                if (d.correct === false && d.uci && d.good_uci && !d.retry) root.arrows = [arrow(d.uci, root.app.danger), arrow(d.good_uci, root.app.winColor)];
                if (d.legal) root.legal = d.legal;
                if (d.correct === true) { const hit = d.attacks ? root.hitText(d.san, d.fen, d.attacks) : ""; root.say("Correct. " + (hit ? hit + " " : "") + (d.reply ? "Reply: " + d.reply.san + "." : ""), false); }
                else if (d.correct === false) root.say((d.timeout ? "Time is up. " : "") + (d.refutation ? d.refutation + " " : "") + (d.expected ? (d.timeout ? "" : "Not quite. ") + "Answer: " + (Array.isArray(d.expected) ? d.expected.join(", ") : d.expected) + ". " : "Not quite. ") + (d.explanation || ""), true);
                if (d.correct === true && d.explanation && d.step_done) root.say(root.message + " " + d.explanation, false);
                if (!d.step_done) return;
                if (d.correct === true && !d.retry) root.correct++;
                root.pending = d.next; root.lastStep = !!d.finished; root.phase = "feedback"; root.origin = -1;
                if (root.type === "explain") root.proceed();
            }
            else if (cmd === "lesson_finish") { root.result = d; root.phase = "done"; root.xpShown = d.xp ? d.xp.gained : 0; }
        }
    }
    property int xpShown: 0
    Timer {
        id: replyTimer; interval: 1100
        property var reply: null
        onTriggered: if (reply) { root.fen = reply.fen; root.highlights = []; root.hits = false; root.arrows = root.arrows.concat([{from: reply.uci.slice(0, 2), to: reply.uci.slice(2, 4), color: root.app.muted}]); reply = null; }
    }
    Component.onCompleted: {
        app.viewKeys = (key, event) => {
            const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
            if (event.key === Qt.Key_Backspace) { app.view = "concepts"; return true; }
            if (root.phase === "done") { if (enter) { app.view = "concepts"; return true; } return false; }
            if (root.phase === "feedback" && (enter || key === " ")) { root.proceed(); return true; }
            if (root.phase === "step" && root.type === "explain" && (enter || key === " ")) { root.answer({}); return true; }
            if (root.phase === "step" && key === "h") { root.hint(); return true; }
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

    Timer {
        interval: 1000; repeat: true; running: root.phase === "step" && root.timeLeft > 0
        onTriggered: { root.timeLeft--; if (root.timeLeft === 0) { root.busy = true; root.send("lesson_answer", {session: root.session, answer: {timeout: true}}); } }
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
            objectName: "lessonBoard"
            Layout.fillWidth: true; Layout.fillHeight: true; Layout.minimumWidth: 220
            app: root.app; fen: root.fen; flipped: !!root.step && root.step.side === "black"
            arrows: root.arrows; highlights: root.highlights; highlightColor: root.hits ? root.app.danger : root.app.accent; selected: root.origin; targets: root.targets()
            dragSide: root.phase === "step" && !root.busy && root.playing && root.step ? root.step.side : ""
            onSquareClicked: square => root.clicked(square)
            onDragStarted: square => root.dragStarted(square)
            onDropped: (from, to) => root.dropped(from, to)
        }
        ColumnLayout {
            Layout.preferredWidth: 340; Layout.maximumWidth: 340; Layout.fillHeight: true; spacing: 10
            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.fg; font { pixelSize: root.type === "explain" ? 14 : 15; weight: root.type === "explain" ? Font.Normal : Font.DemiBold }
                text: !root.step ? "" : root.type === "explain" ? root.step.text : root.step.prompt }
            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; visible: !!root.step && !!root.step.hits; color: root.app.danger; font { pixelSize: 14; weight: Font.DemiBold }
                text: root.step && root.step.hits ? root.hitText(root.step.hit_move, root.step.fen, root.step.hits) : "" }
            Text { Layout.fillWidth: true; visible: root.type === "tap" || root.type === "place"; color: root.app.muted; font.pixelSize: 12; wrapMode: Text.WordWrap
                text: root.type === "place" ? "Click the square for the " + (root.step ? root.step.piece : "") + "." : "Click a square on the board." }
            Text { Layout.fillWidth: true; visible: root.type === "drill"; color: root.app.muted; font.pixelSize: 12; wrapMode: Text.WordWrap
                text: root.step ? "Goal: " + (root.step.goal === "win" ? "win" : "hold the draw") + ". " + (root.busy && !!root.drill ? "Stockfish is thinking…" : "Your move.") : "" }
            Repeater {
                model: root.type === "choice" && root.phase === "step" ? root.step.options : []
                ActionButton { required property int index; required property string modelData
                    Layout.fillWidth: true; theme: root.app; label: modelData; hint: String(index + 1); onClicked: root.answer({choice: index}) }
            }
            Text { Layout.fillWidth: true; visible: root.phase === "step" && root.timeLeft > 0; color: root.timeLeft <= 5 ? root.app.danger : root.app.muted; font.pixelSize: 13
                text: "Time left: " + Math.floor(root.timeLeft / 60) + ":" + String(root.timeLeft % 60).padStart(2, "0") }
            Text { Layout.fillWidth: true; visible: !!root.message; wrapMode: Text.WordWrap; text: root.message; color: root.bad ? root.app.danger : root.app.winColor; font.pixelSize: 14 }
            ThemedTextField {
                id: input
                objectName: "lessonInput"
                Layout.fillWidth: true; theme: root.app; visible: root.phase === "step" && root.playing
                placeholderText: "Move, e.g. Nf3 (m)"
                onAccepted: root.submitText()
                Keys.onEscapePressed: event => { focus = false; root.focusScope.forceActiveFocus(); event.accepted = true; }
            }
            RowLayout { spacing: 6
                ActionButton { theme: root.app; compact: true; visible: root.phase === "step" && !!root.step && !!root.step.hints && root.hintsUsed < root.step.hints; label: "Hint"; hint: "h"; onClicked: root.hint() }
                ActionButton { theme: root.app; compact: true; kind: "primary"; visible: root.phase === "step" && root.type === "explain"; label: "Continue"; hint: "Enter"; onClicked: root.answer({}) }
                ActionButton { theme: root.app; compact: true; kind: "primary"; visible: root.phase === "feedback"; label: root.lastStep ? "Finish" : "Next"; hint: "Enter"; onClicked: root.proceed() }
            }
            Item { Layout.fillHeight: true }
        }
    }

    Item {
        visible: root.phase === "done"; Layout.fillWidth: true; Layout.fillHeight: true
        ColumnLayout {
            anchors.centerIn: parent; width: Math.min(parent.width - 24, root.result && root.result.missed && root.result.missed.length ? 820 : 420); spacing: 14
            Text { Layout.alignment: Qt.AlignHCenter; color: root.app.accent; font { pixelSize: 44; weight: Font.Bold } text: "+" + root.xpShown + " XP" }
            Text { Layout.alignment: Qt.AlignHCenter; color: root.app.fg; font.pixelSize: 15; text: root.result ? root.result.correct + " of " + root.result.total + " correct (" + root.result.percent + "%)" : "" }
            Text { Layout.alignment: Qt.AlignHCenter; visible: !!root.result && root.result.perfect && !root.result.replay; color: root.app.winColor; font { pixelSize: 16; weight: Font.DemiBold } text: "Perfect lesson! +10 XP bonus" }
            Text { Layout.alignment: Qt.AlignHCenter; visible: !!root.result && !!root.result.unit_completed; color: root.app.accent; font { pixelSize: 20; weight: Font.Bold }
                text: root.result && root.result.unit_completed ? "Unit complete: " + root.result.unit_completed.title + "  +25 XP" : ""
                SequentialAnimation on scale { running: root.phase === "done" && !!root.result && !!root.result.unit_completed; NumberAnimation { to: 1.2; duration: 240; easing.type: Easing.OutBack } NumberAnimation { to: 1.0; duration: 180 } } }
            Text { Layout.alignment: Qt.AlignHCenter; visible: !!root.result && root.result.mastered.length > 0; color: root.app.mistakeColor; font { pixelSize: 18; weight: Font.Bold }
                text: root.result && root.result.mastered.length ? "★ Concept mastered: " + root.result.concepts.filter(c => root.result.mastered.indexOf(c.id) >= 0).map(c => c.name).join(", ") + "  +20 XP" : ""
                SequentialAnimation on scale { running: root.phase === "done" && !!root.result && root.result.mastered.length > 0; NumberAnimation { to: 1.2; duration: 240; easing.type: Easing.OutBack } NumberAnimation { to: 1.0; duration: 180 } } }
            Text { Layout.alignment: Qt.AlignHCenter; visible: !!root.result && root.result.review; color: root.app.fg; font.pixelSize: 14
                text: root.result && root.result.review ? (root.result.percent >= 80 ? "Reviewed: mastery restored." : "Not quite: the concept loses a level. Try again soon.") : "" }
            Text { Layout.alignment: Qt.AlignHCenter; visible: !!root.result && !root.result.review && root.result.concepts.length > 0; color: root.app.muted; font.pixelSize: 12
                text: root.result ? root.result.concepts.map(c => c.name + " " + c.mastery + "/5").join(" · ") : "" }
            Text { Layout.alignment: Qt.AlignHCenter; visible: !!root.result && root.result.replay; color: root.app.muted; font.pixelSize: 13; text: "Replay: full XP is only earned the first time." }
            // The positions not solved first time: your move in red, the right one in green.
            Text { Layout.alignment: Qt.AlignHCenter; visible: !!root.result && !!root.result.missed && root.result.missed.length > 0; color: root.app.fg; font { pixelSize: 14; weight: Font.DemiBold } text: "Look at these again" }
            Flow {
                Layout.alignment: Qt.AlignHCenter; Layout.preferredWidth: Math.min(parent.width, (root.result && root.result.missed ? root.result.missed.length : 0) * 196); spacing: 16
                visible: !!root.result && !!root.result.missed && root.result.missed.length > 0
                Repeater {
                    model: root.result && root.result.missed ? root.result.missed.slice(0, 4) : []
                    Column {
                        required property var modelData
                        spacing: 4; width: 180
                        StudyBoard {
                            width: 180; height: 180; app: root.app; fen: modelData.fen; flipped: modelData.fen.split(" ")[1] === "b"
                            arrows: [{from: modelData.uci.slice(0, 2), to: modelData.uci.slice(2, 4), color: root.app.danger}, {from: modelData.good_uci.slice(0, 2), to: modelData.good_uci.slice(2, 4), color: root.app.winColor}]
                        }
                        Text { width: 180; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; font.pixelSize: 12; color: root.app.muted
                            textFormat: Text.StyledText; text: "<font color='" + root.app.danger + "'>" + modelData.san + "</font> → <font color='" + root.app.winColor + "'>" + modelData.good_san + "</font>" }
                    }
                }
            }
            ActionButton { Layout.alignment: Qt.AlignHCenter; theme: root.app; kind: "primary"; label: "Back to the path"; hint: "Enter"; onClicked: root.app.view = "concepts" }
        }
    }
    Text { visible: root.phase === "error"; Layout.fillWidth: true; Layout.fillHeight: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; wrapMode: Text.WordWrap; color: root.app.muted; font.pixelSize: 15; text: root.message }
    Text { visible: root.phase === "loading"; Layout.fillWidth: true; Layout.fillHeight: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; color: root.app.muted; text: "Loading the lesson…" }
}
