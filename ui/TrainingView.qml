import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Training modes: Woodpecker cycles, calculation (type the whole line first) and visualization
// (fading pieces, or a move list with a question). Loaded only while shown.
ColumnLayout {
    id: root
    objectName: "trainingView"
    required property var app
    required property Item focusScope
    anchors.fill: parent
    spacing: 10
    property string tab: "wp"            // wp | calc | vis
    property var sets: []
    property int setIndex: 0
    property var run: ({active: false})
    property var history: []
    property var lastCycle: null
    property double stamp: Date.now()
    property double now: Date.now()
    property string message: ""
    property bool bad: false
    property bool blunderChecked: false
    property string importPath: ""
    property bool importing: false
    // calculation
    property var calc: null
    property var calcResult: null
    property bool calcEval: true
    property bool busy: false
    // visualization
    property string visMode: "fade"      // fade | moves
    property var vis: null
    property int visPly: 0
    property string visFen: ""
    property bool visHidden: false
    property bool visDone: false
    property int visLeft: 0
    readonly property var currentSet: sets[setIndex] || null
    readonly property bool typing: input.activeFocus || pathField.activeFocus
    readonly property double elapsed: run.active ? run.elapsed_ms + (now - stamp) : 0

    function send(cmd, data) { return app.send(cmd, data || {}); }
    function say(text, isBad) { message = text; bad = !!isBad; }
    function fmt(ms) { if (ms === null || ms === undefined) return "—"; const s = Math.round(ms / 1000); return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0"); }
    function percent(x) { return Math.round(x * 100) + "%"; }
    function setTab(t) { tab = t; message = ""; input.text = ""; if (t === "calc") nextCalc(); else if (t === "vis") nextVis(); }
    function loadHistory() { if (currentSet) send("train_wp_status", {set: currentSet.id}); }
    function startRun() { if (currentSet) { lastCycle = null; message = ""; blunderChecked = false; send("train_wp_start", {set: currentSet.id}); } }
    function nextCalc() { calcResult = null; calc = null; if (currentSet) send("train_vis_start", {set: currentSet.id}); else say("Import a puzzle set first (Woodpecker tab, o).", true); }
    function nextVis() {
        vis = null; visDone = false; visHidden = false; visPly = 0; message = "";
        if (visMode === "fade") { if (currentSet) send("train_vis_start", {set: currentSet.id}); else say("Import a puzzle set first (Woodpecker tab, o).", true); }
        else send("train_vis_start", {});
    }
    function hideNow() { visHidden = true; visLeft = 0; input.forceActiveFocus(); }
    function submit() {
        const text = input.text.trim();
        if (tab === "vis" && visMode === "fade" && !visHidden && !visDone && !text) { hideNow(); return; }
        if (!text) return;
        if (tab === "wp") {
            if (!run.active) return;
            if (app.checklistRequired && !blunderChecked) { say("Tick the blunder check first (ctrl+b): what does this move leave hanging?", true); return; }
            send("train_wp_answer", {notation: text});
        } else if (tab === "calc") {
            if (!calc) return;
            busy = true; send("train_calc_check", {set: calc.set, puzzle: calc.puzzle, line: text, eval: calcEval});
        } else if (tab === "vis" && vis && !visDone) {
            if (app.checklistRequired && !blunderChecked) { say("Tick the blunder check first (ctrl+b).", true); return; }
            if (vis.kind === "puzzle") send("train_vis_check", {kind: "puzzle", set: vis.set, puzzle: vis.puzzle, ply: visPly, input: text});
            else send("train_vis_check", {kind: vis.question.kind, answer: vis.question.answer, answer_san: vis.question.answer_san, fen: vis.fen, input: text});
        }
        input.text = ""; blunderChecked = false;
    }
    function evalText(e) {
        if (!e) return "";
        if (e.mate !== undefined && e.mate !== null) return "mate in " + Math.abs(e.mate) + (e.mate < 0 ? " for Black" : " for White");
        return e.cp === undefined ? "" : (e.cp >= 0 ? "+" : "") + (e.cp / 100).toFixed(2);
    }

    Connections {
        target: root.app
        function onReplied(cmd, d, error) {
            if (!cmd.startsWith("train_")) return;
            if (error) { root.busy = false; root.say(error, true); return; }
            if (cmd === "train_wp_list" || cmd === "train_wp_import" || cmd === "train_wp_delete") {
                root.sets = d.sets; if (root.setIndex >= root.sets.length) root.setIndex = Math.max(0, root.sets.length - 1);
                if (d.run) root.run = d.run;
                if (cmd === "train_wp_import") { root.say("Imported " + d.count + " puzzles.", false); root.importing = false; root.importPath = ""; }
                root.loadHistory();
            } else if (cmd === "train_wp_status") { root.history = d.history || []; if (d.active) { root.run = d; root.stamp = Date.now(); } }
            else if (cmd === "train_wp_start") { root.run = d; root.stamp = Date.now(); root.now = root.stamp; input.forceActiveFocus(); }
            else if (cmd === "train_wp_stop") { root.run = {active: false}; root.say("Cycle stopped (not recorded).", false); }
            else if (cmd === "train_wp_answer") {
                root.run = d.status; root.stamp = Date.now(); root.now = root.stamp;
                if (!d.correct) root.say("Missed. The move was " + d.expected + ".", true);
                else root.say(d.reply ? "Correct. Reply: " + d.reply.san : "Correct.", false);
                if (d.finished) { root.lastCycle = d.finished; root.send("train_wp_list"); }
            } else if (cmd === "train_calc_check") { root.busy = false; root.calcResult = d; }
            else if (cmd === "train_vis_start") {
                if (root.tab === "calc") { root.calc = d; root.calcResult = null; input.forceActiveFocus(); }
                else if (root.tab === "vis") {
                    root.vis = d; root.visPly = 0; root.visDone = false; root.visFen = d.fen;
                    if (d.kind === "puzzle") { root.visHidden = false; root.visLeft = root.app.fadeSecs; } else { root.visHidden = true; input.forceActiveFocus(); }
                }
            } else if (cmd === "train_vis_check") {
                if (root.vis.kind === "puzzle") {
                    root.visFen = d.fen;
                    if (!d.correct) { root.say("Missed. The move was " + d.expected + ".", true); root.visDone = true; root.visHidden = false; }
                    else if (d.solved) { root.say("Solved from memory.", false); root.visDone = true; root.visHidden = false; }
                    else { root.visPly = d.ply; root.say(d.reply ? "Correct. Reply: " + d.reply.san + ". Keep going." : "Correct.", false); }
                } else {
                    root.say(d.correct ? "Correct." : "Not quite. Answer: " + d.answer, !d.correct); root.visDone = true; root.visHidden = false;
                }
            }
        }
    }
    Timer { interval: 250; repeat: true; running: root.tab === "wp" && root.run.active; onTriggered: root.now = Date.now() }
    Timer {
        interval: 1000; repeat: true; running: root.tab === "vis" && root.visMode === "fade" && !!root.vis && !root.visHidden && !root.visDone
        onTriggered: { root.visLeft -= 1; if (root.visLeft <= 0) root.hideNow(); }
    }
    Component.onCompleted: {
        app.viewKeys = (key, event) => {
            if (event.key === Qt.Key_Backspace) { if (root.run.active) { root.send("train_wp_stop"); return true; } return false; }
            if (key === "1" || key === "2" || key === "3") { root.setTab(["wp", "calc", "vis"][Number(key) - 1]); return true; }
            if (key === "b") { root.send("train_checklist", {checklist_required: !root.app.checklistRequired}); return true; }
            if (key === "t") { const o = [5, 10, 20, 30]; root.send("train_checklist", {fade_secs: o[(o.indexOf(root.app.fadeSecs) + 1) % o.length]}); return true; }
            const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
            if (root.tab === "wp") {
                if (root.run.active) { if (enter) { input.forceActiveFocus(); return true; } if (key === "s") { root.send("train_wp_answer", {skip: true}); return true; } return false; }
                if (key === "j" || event.key === Qt.Key_Down) { root.setIndex = Math.min(root.sets.length - 1, root.setIndex + 1); root.loadHistory(); return true; }
                if (key === "k" || event.key === Qt.Key_Up) { root.setIndex = Math.max(0, root.setIndex - 1); root.loadHistory(); return true; }
                if (enter) { root.startRun(); return true; }
                if (key === "o") { root.importing = true; pathField.forceActiveFocus(); return true; }
                if (key === "x" && root.currentSet) { root.send("train_wp_delete", {set: root.currentSet.id}); return true; }
            } else if (root.tab === "calc") {
                if (enter) { input.forceActiveFocus(); return true; }
                if (key === "a") { root.nextCalc(); return true; }
                if (key === "e") { root.calcEval = !root.calcEval; return true; }
                if (key === "j" || key === "k") { root.setIndex = Math.max(0, Math.min(root.sets.length - 1, root.setIndex + (key === "j" ? 1 : -1))); root.nextCalc(); return true; }
            } else {
                if (enter) { if (root.visMode === "fade" && root.vis && !root.visHidden && !root.visDone) root.hideNow(); else input.forceActiveFocus(); return true; }
                if (key === "a") { root.nextVis(); return true; }
                if (key === "d") { root.visMode = root.visMode === "fade" ? "moves" : "fade"; root.nextVis(); return true; }
            }
            return false;
        };
        send("train_wp_list");
    }
    Component.onDestruction: if (app.viewKeys) app.viewKeys = null

    PageHeader {
        theme: root.app; title: "Training modes"
        subtitle: "Woodpecker cycles, line calculation and visualization."
        onBackRequested: root.app.navigateBack()
    }
    RowLayout {
        spacing: 6
        Repeater {
            model: [["wp", "Woodpecker", "1"], ["calc", "Calculation", "2"], ["vis", "Visualization", "3"]]
            ActionButton {
                required property var modelData
                objectName: "tab_" + modelData[0]
                theme: root.app; compact: true; label: modelData[1]; hint: modelData[2]
                kind: root.tab === modelData[0] ? "primary" : "normal"; onClicked: root.setTab(modelData[0])
            }
        }
        Item { Layout.fillWidth: true }
        Text {
            text: "blunder check required: " + (root.app.checklistRequired ? "on" : "off") + " (b)  ·  fade " + root.app.fadeSecs + " s (t)  ·  checklist on boards: " + (root.app.checklist ? "on" : "off") + " (K)"
            color: root.app.faint; font.pixelSize: 11; visible: root.width > 900
        }
    }

    RowLayout {
        Layout.fillWidth: true; Layout.fillHeight: true; spacing: 18
        // Board: shown while a puzzle is live; hidden for the visualization modes when asked.
        Item {
            Layout.fillWidth: true; Layout.fillHeight: true; Layout.minimumWidth: 220
            readonly property bool boardVisible: root.tab === "wp" ? root.run.active : root.tab === "calc" ? !!root.calc : !!root.vis && (root.vis.kind === "puzzle" ? !root.visHidden : root.visDone)
            StudyBoard {
                anchors.fill: parent; app: root.app; visible: parent.boardVisible
                fen: root.tab === "wp" ? (root.run.fen || "") : root.tab === "calc" ? (root.calcResult ? root.calcResult.final_fen : root.calc ? root.calc.fen : "") : root.visFen
                flipped: (root.tab === "wp" ? root.run.side : root.tab === "calc" ? (root.calc || {}).side : (root.vis || {}).side) === "black"
            }
            Text {
                anchors.centerIn: parent; visible: !parent.boardVisible; width: parent.width - 40; wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignHCenter
                text: root.tab === "vis" && root.vis ? (root.vis.kind === "puzzle" ? "Board hidden. Solve from memory." : "Board hidden.") : ""
                color: root.app.muted; font.pixelSize: 16
            }
        }
        ColumnLayout {
            Layout.preferredWidth: 360; Layout.maximumWidth: 360; Layout.fillHeight: true; spacing: 10

            // Woodpecker, not running: sets
            ColumnLayout {
                visible: root.tab === "wp" && !root.run.active; Layout.fillWidth: true; Layout.fillHeight: true; spacing: 8
                Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.muted; font.pixelSize: 12
                    text: "Solve the whole set, then repeat it faster: each cycle's target is half the previous time. Wrong answers are recorded and the cycle continues." }
                ListView {
                    id: setList
                    objectName: "wpSets"
                    Layout.fillWidth: true; Layout.preferredHeight: 150; clip: true; spacing: 4; model: root.sets; currentIndex: root.setIndex
                    delegate: Rectangle {
                        required property var modelData
                        required property int index
                        width: setList.width; height: 46; radius: 8
                        color: index === root.setIndex ? root.app.raised : root.app.panel; border.width: 1; border.color: root.app.line
                        Column {
                            anchors { fill: parent; margins: 8 } spacing: 2
                            Text { text: modelData.name + "  ·  " + modelData.count + " puzzles"; color: root.app.fg; font { pixelSize: 13; weight: Font.DemiBold } }
                            Text { text: "next: cycle " + modelData.next_cycle + (modelData.next_target_ms ? ", target " + root.fmt(modelData.next_target_ms) : ", no target yet"); color: root.app.muted; font.pixelSize: 11 }
                        }
                        MouseArea { anchors.fill: parent; onClicked: { root.setIndex = index; root.loadHistory(); } }
                    }
                    Text { visible: setList.count === 0; text: "No sets yet. Import a PGN (o): one game per puzzle, [FEN] and the solution."; color: root.app.muted; font.pixelSize: 12; width: parent.width; wrapMode: Text.WordWrap }
                }
                RowLayout {
                    Layout.fillWidth: true; spacing: 6
                    ThemedTextField {
                        id: pathField; Layout.fillWidth: true; theme: root.app; visible: root.importing; placeholderText: "Path to a .pgn file"
                        text: root.importPath; onTextChanged: root.importPath = text
                        onAccepted: if (text.trim()) root.send("train_wp_import", {path: text.trim()})
                        Keys.onEscapePressed: event => { root.importing = false; focus = false; root.focusScope.forceActiveFocus(); event.accepted = true; }
                    }
                    ActionButton { theme: root.app; compact: true; label: "Import"; hint: "o"; onClicked: root.importing ? pathField.accepted() : (root.importing = true, pathField.forceActiveFocus()) }
                    ActionButton { theme: root.app; compact: true; kind: "primary"; label: "Start"; hint: "↵"; visible: !!root.currentSet; onClicked: root.startRun() }
                    ActionButton { theme: root.app; compact: true; kind: "danger"; label: "Delete"; hint: "x"; visible: !!root.currentSet; onClicked: root.send("train_wp_delete", {set: root.currentSet.id}) }
                }
                Text { visible: !!root.lastCycle; Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.fg; font.pixelSize: 13
                    text: root.lastCycle ? "Cycle " + root.lastCycle.n + " done: " + root.fmt(root.lastCycle.total_ms) + ", " + root.lastCycle.correct + "/" + root.lastCycle.total + " (" + root.percent(root.lastCycle.accuracy) + ")" + (root.lastCycle.target_ms ? (root.lastCycle.met_target ? " — target " + root.fmt(root.lastCycle.target_ms) + " met" : " — target " + root.fmt(root.lastCycle.target_ms) + " missed") : "") : "" }
                ListView {
                    objectName: "wpHistory"
                    Layout.fillWidth: true; Layout.fillHeight: true; clip: true; model: root.history
                    delegate: Text {
                        required property var modelData
                        width: parent ? parent.width : 0; wrapMode: Text.WordWrap; color: root.app.muted; font { family: root.app.mono; pixelSize: 11 }
                        text: "cycle " + modelData.n + "  " + root.fmt(modelData.total_ms) + "  " + modelData.correct + "/" + modelData.total + "  " + root.percent(modelData.accuracy) + "  target " + root.fmt(modelData.target_ms)
                            + "\n    per puzzle: " + modelData.results.map(r => (r.ok ? "" : "x") + Math.round(r.ms / 1000) + "s").join(" ")
                    }
                }
            }

            // Woodpecker, running
            ColumnLayout {
                visible: root.tab === "wp" && root.run.active; Layout.fillWidth: true; spacing: 6
                Text { text: (root.run.name || "") + " · cycle " + root.run.cycle; color: root.app.muted; font.pixelSize: 12 }
                Text { objectName: "wpTimer"; text: root.fmt(root.elapsed) + (root.run.target_ms ? "  /  target " + root.fmt(root.run.target_ms) : ""); color: root.run.target_ms && root.elapsed > root.run.target_ms ? root.app.danger : root.app.fg; font { family: root.app.mono; pixelSize: 24; weight: Font.DemiBold } }
                Text { text: "Puzzle " + (root.run.index + 1) + " / " + root.run.total + "  ·  " + (root.run.side || "") + " to move  ·  " + root.run.correct + "/" + root.run.answered + " correct" + (root.run.theme ? "  ·  " + root.run.theme : ""); color: root.app.fg; font.pixelSize: 13 }
                Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.muted; font.pixelSize: 11; text: "A wrong answer is recorded and the cycle moves on. Esc leaves the field, Backspace abandons the cycle." }
            }

            // Calculation
            ColumnLayout {
                visible: root.tab === "calc"; Layout.fillWidth: true; spacing: 6
                Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.muted; font.pixelSize: 12
                    text: root.calc ? "Position " + (root.calc.puzzle + 1) + " / " + root.calc.count + " · " + root.calc.side + " to move" + (root.calc.theme ? " · " + root.calc.theme : "") + "\nType the whole line before touching the board, e.g. Rxh7+ Kxh7 Qh5+ Kg8 Ng5. Include the replies you expect." : "" }
                Text { visible: !!root.calcResult; Layout.fillWidth: true; wrapMode: Text.WordWrap; font.pixelSize: 14; color: root.calcResult && root.calcResult.ok ? root.app.winColor : root.app.danger; text: root.calcResult ? root.calcResult.message : "" }
                Text { visible: !!root.calcResult && !!root.calcResult.line; Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.fg; font { family: root.app.mono; pixelSize: 12 }
                    text: root.calcResult ? "yours:    " + root.calcResult.line.join(" ") + "\nstored:   " + root.calcResult.solution.join(" ") + (root.calcResult.eval ? "\nengine after your line: " + root.evalText(root.calcResult.eval) : "") : "" }
                Text { visible: root.busy; text: "Checking…"; color: root.app.muted }
                RowLayout { spacing: 6
                    ActionButton { theme: root.app; compact: true; label: "Next position"; hint: "a"; onClicked: root.nextCalc() }
                    ActionButton { theme: root.app; compact: true; label: root.calcEval ? "Engine eval: on" : "Engine eval: off"; hint: "e"; onClicked: root.calcEval = !root.calcEval }
                }
            }

            // Visualization
            ColumnLayout {
                visible: root.tab === "vis"; Layout.fillWidth: true; spacing: 6
                Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.muted; font.pixelSize: 12
                    text: root.visMode === "fade" ? "Fading pieces: study the position, the board disappears after " + root.app.fadeSecs + " s (Enter hides it now). Then enter the solution move by move." : "Move list only: read the moves, then answer from your head. The board stays hidden until you answer." }
                Text { visible: root.visMode === "fade" && !!root.vis && !root.visHidden && !root.visDone; text: "Hides in " + root.visLeft + " s"; color: root.app.fg; font { family: root.app.mono; pixelSize: 20 } }
                Text { visible: !!root.vis && root.vis.kind === "puzzle"; color: root.app.fg; font.pixelSize: 13; text: root.vis && root.vis.kind === "puzzle" ? root.vis.side + " to move · " + root.vis.theme : "" }
                Text { visible: !!root.vis && root.vis.kind === "moves"; Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.fg; font { family: root.app.mono; pixelSize: 15 }; text: root.vis && root.vis.kind === "moves" ? root.vis.text : "" }
                Text { visible: !!root.vis && root.vis.kind === "moves"; Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.accent; font { pixelSize: 15; weight: Font.DemiBold }; text: root.vis && root.vis.kind === "moves" ? root.vis.question.prompt : "" }
                RowLayout { spacing: 6
                    ActionButton { theme: root.app; compact: true; label: "Next"; hint: "a"; onClicked: root.nextVis() }
                    ActionButton { theme: root.app; compact: true; label: root.visMode === "fade" ? "Mode: fading pieces" : "Mode: move list"; hint: "d"; onClicked: { root.visMode = root.visMode === "fade" ? "moves" : "fade"; root.nextVis(); } }
                }
            }

            Text { Layout.fillWidth: true; visible: !!root.message; wrapMode: Text.WordWrap; text: root.message; color: root.bad ? root.app.danger : root.app.winColor; font.pixelSize: 13 }
            ThemedTextField {
                id: input
                objectName: "trainingInput"
                Layout.fillWidth: true; theme: root.app
                visible: (root.tab === "wp" && root.run.active) || (root.tab === "calc" && !!root.calc) || (root.tab === "vis" && !!root.vis && !root.visDone)
                placeholderText: root.tab === "calc" ? "Whole line: Rxh7+ Kxh7 Qh5+ …" : root.tab === "vis" && root.vis && root.vis.kind === "moves" ? "Your answer" : "Move, e.g. Nf3"
                onAccepted: root.submit()
                Keys.onPressed: event => { if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_B) { root.blunderChecked = !root.blunderChecked; event.accepted = true; } else if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_S && root.tab === "wp" && root.run.active) { root.send("train_wp_answer", {skip: true}); event.accepted = true; } }
                Keys.onEscapePressed: event => { focus = false; root.focusScope.forceActiveFocus(); event.accepted = true; }
            }
            ThinkingChecklist {
                Layout.fillWidth: true; theme: root.app; blunderChecked: root.blunderChecked; mustTick: root.app.checklistRequired
                visible: (root.app.checklist || root.app.checklistRequired) && root.tab !== "vis" || (root.tab === "vis" && root.app.checklistRequired)
                onToggled: root.blunderChecked = !root.blunderChecked
            }
            Item { Layout.fillHeight: true }
        }
    }
}
