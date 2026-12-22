import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Quick session: 10-15 mixed items (due review cards, Woodpecker puzzles, test positions), then a results screen.
// Each item uses the existing stateless commands: study_try/study_grade, train_vis_check. Loaded only while shown.
ColumnLayout {
    id: root
    objectName: "quickView"
    required property var app
    required property Item focusScope
    anchors.fill: parent
    spacing: 10
    property string phase: "loading"      // loading | ask | feedback | done | empty
    property var items: []
    property int index: 0
    property int ply: 0
    property string fen: ""
    property bool missed: false            // current item already answered wrong
    property int correct: 0
    property int combo: 0
    property int bestCombo: 0
    property int xpEarned: 0
    property bool reachedGoal: false
    property var result: null
    property var crowned: []               // concepts mastered through reviews in this session
    property var status: null
    property string message: ""
    property bool bad: false
    property bool busy: false
    readonly property var item: items[index] || null
    readonly property bool typing: input.activeFocus
    // Results animation: counters climb from 0.
    property int shownXp: 0
    property real barFill: 0
    Behavior on shownXp { NumberAnimation { duration: 900; easing.type: Easing.OutCubic } }
    Behavior on barFill { NumberAnimation { duration: 1100; easing.type: Easing.OutCubic } }

    function send(cmd, data) { return app.send(cmd, data || {}); }
    function say(text, isBad) { message = text; bad = !!isBad; }
    function start() { phase = "loading"; items = []; index = 0; correct = 0; combo = 0; bestCombo = 0; xpEarned = 0; reachedGoal = false; crowned = []; result = null; shownXp = 0; barFill = 0; message = ""; send("quick_start"); }
    function load() {
        const it = item; ply = 0; missed = false; message = ""; input.text = ""; fen = it ? it.fen : "";
        phase = "ask"; input.forceActiveFocus();
    }
    function gain(d) { if (d && d.xp) { xpEarned += d.xp.gained; if (d.xp.reached) reachedGoal = true; } }
    function finishItem(ok) {
        if (ok && !missed) { correct++; combo++; bestCombo = Math.max(bestCombo, combo); } else combo = 0;
        if (item && item.concept) send("course_review", {concept: item.concept, ok: ok && !missed});
        if (item && item.mistake) send("train_own_review", {id: item.mistake, ok: ok && !missed});
        phase = "feedback"; input.focus = false; focusScope.forceActiveFocus();
    }
    function next() {
        if (phase !== "feedback") return;
        if (index + 1 >= items.length) { busy = true; send("quick_finish", {correct: correct, total: items.length}); return; }
        index++; load();
    }
    function submit() {
        const text = input.text.trim(); if (!text || phase !== "ask" || busy || !item) return;
        busy = true; input.text = "";
        if (item.type === "review") send("study_try", {chapter: item.chapter, node: item.node, mode: "review", notation: text});
        else if (item.type === "puzzle") send("train_vis_check", {kind: "puzzle", set: item.set, puzzle: item.puzzle, ply: ply, input: text});
        else send("train_vis_check", {kind: "next", answer: item.answer, answer_san: item.answer_san, fen: item.fen, input: text});
    }
    function skip() {
        if (phase !== "ask" || !item) return;
        if (item.type === "review") send("study_grade", {chapter: item.chapter, node: item.node, grade: "again", due: item.due});
        say("Answer: " + (item.answer_san || "see the board") + ".", true); missed = true; finishItem(false);
    }
    function pct(a, b) { return b ? Math.round(100 * a / b) : 0; }

    Connections {
        target: root.app
        function onReplied(cmd, d, error) {
            if (cmd === "train_own_review") { if (!error) { root.gain(d); if (d.fixed) root.crowned = root.crowned.concat(["Fixed: " + root.item.title]); } return; }
            if (cmd === "course_review") {
                if (!error) { root.gain(d); if (d.mastered) root.crowned = root.crowned.concat([(root.items.find(i => i.concept === d.concept) || {title: d.concept}).title]); }
                return;
            }
            if (cmd !== "quick_start" && cmd !== "quick_finish" && cmd !== "study_try" && cmd !== "study_grade" && cmd !== "train_vis_check") return;
            root.busy = false;
            if (error) { if (cmd === "quick_start") { root.phase = "empty"; } root.say(error, true); return; }
            const it = root.item;
            if (cmd === "quick_start") { root.items = d.items; root.status = d.status; root.index = 0; root.load(); }
            else if (cmd === "quick_finish") {
                root.gain(d); root.result = d; root.status = d.status; root.phase = "done";
                root.shownXp = root.xpEarned; root.barFill = Math.min(1, d.status.today / Math.max(1, d.status.goal));
            }
            else if (cmd === "study_try") {
                if (d.correct) { root.say("Correct.", false); root.send("study_grade", {chapter: it.chapter, node: it.node, grade: "good", due: it.due}); root.finishItem(true); }
                else { root.say("Not the stored move. It was " + it.answer_san + ".", true); root.missed = true; root.send("study_grade", {chapter: it.chapter, node: it.node, grade: "again", due: it.due}); root.finishItem(false); }
            }
            else if (cmd === "study_grade") root.gain(d);
            else if (cmd === "train_vis_check") {
                root.gain(d);
                if (it.type === "puzzle") {
                    if (!d.correct) { root.say("Missed. The move was " + d.expected + ".", true); root.missed = true; root.finishItem(false); }
                    else if (d.solved) { root.say("Solved.", false); root.fen = d.fen; root.finishItem(true); }
                    else { root.ply = d.ply; root.fen = d.fen; root.say(d.reply ? "Correct. Reply: " + d.reply.san + ". Keep going." : "Correct.", false); input.forceActiveFocus(); }
                } else if (d.correct) { root.say("Correct.", false); root.finishItem(true); }
                else { root.say("Not quite. The move was " + it.answer_san + (it.played ? " (in the game you played " + it.played + ")" : "") + ".", true); root.missed = true; root.finishItem(false); }
            }
        }
    }
    Component.onCompleted: {
        app.viewKeys = (key, event) => {
            const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
            if (event.key === Qt.Key_Backspace) return false;
            if (root.phase === "done") { if (enter || key === "n") { root.start(); return true; } return false; }
            if (root.phase === "empty") { if (key === "n") { root.start(); return true; } return false; }
            if (root.phase === "feedback" && (enter || key === " " || key === "n")) { root.next(); return true; }
            if (root.phase === "ask") { if (enter || key === "m") { input.forceActiveFocus(); return true; } if (key === "s") { root.skip(); return true; } }
            return false;
        };
        start();
    }
    Component.onDestruction: if (app.viewKeys) app.viewKeys = null

    PageHeader {
        theme: root.app; title: "Quick session"
        subtitle: root.phase === "done" ? "Session complete." : root.items.length ? "Item " + (root.index + 1) + " of " + root.items.length + " · combo " + root.combo : "A few minutes of mixed practice."
        onBackRequested: root.app.navigateBack()
    }
    Rectangle {
        Layout.fillWidth: true; height: 6; radius: 3; color: root.app.line; visible: root.phase !== "done" && root.items.length > 0
        Rectangle { height: parent.height; radius: 3; color: root.app.accent; width: parent.width * (root.index + (root.phase === "feedback" ? 1 : 0)) / Math.max(1, root.items.length); Behavior on width { NumberAnimation { duration: 250 } } }
    }

    // Practice
    RowLayout {
        visible: root.phase === "ask" || root.phase === "feedback"
        Layout.fillWidth: true; Layout.fillHeight: true; spacing: 18
        StudyBoard {
            Layout.fillWidth: true; Layout.fillHeight: true; Layout.minimumWidth: 220
            app: root.app; fen: root.fen; flipped: !!root.item && root.item.side === "black"
            arrows: {
                const it = root.item, a = []; if (!it || root.fen !== it.fen) return a;
                if (it.last) a.push({from: it.last.slice(0, 2), to: it.last.slice(2, 4), color: root.app.danger});
                // After answering, the move that was wanted.
                if (root.phase === "feedback" && it.type === "position" && it.answer) a.push({from: it.answer.slice(0, 2), to: it.answer.slice(2, 4), color: root.app.winColor});
                return a;
            }
        }
        ColumnLayout {
            Layout.preferredWidth: 340; Layout.maximumWidth: 340; Layout.fillHeight: true; spacing: 10
            Rectangle {
                visible: !!root.item && !!root.item.own; Layout.fillWidth: true; radius: 8; implicitHeight: ownText.implicitHeight + 16
                color: root.app.mix(root.app.panel, root.app.mistakeColor, 0.16); border.color: root.app.mistakeColor
                Text { id: ownText; anchors { fill: parent; margins: 8 } wrapMode: Text.WordWrap; color: root.app.fg; font { pixelSize: 13; weight: Font.DemiBold }
                    text: root.item && root.item.own ? "From your game · " + root.item.title.replace(/^Your game /, "") : "" }
            }
            Text { color: root.app.fg; font { pixelSize: 15; weight: Font.DemiBold } Layout.fillWidth: true; wrapMode: Text.WordWrap
                text: root.item ? (root.item.side === "black" ? "Black" : "White") + " to move" + (root.item.last ? " · red arrow: your move" : "") : "" }
            Text { color: root.app.muted; font.pixelSize: 12; Layout.fillWidth: true; wrapMode: Text.WordWrap
                text: !root.item ? "" : root.item.type === "review" ? "Review: " + root.item.title : root.item.type === "puzzle" ? "Puzzle" + (root.item.theme ? " · " + root.item.theme : "") : root.item.own ? "Find it three times in a row to fix it." : (root.item.concept ? "Review" : "Position") + (root.item.title ? " · " + root.item.title : "") }
            Text { Layout.fillWidth: true; visible: !!root.message; wrapMode: Text.WordWrap; text: root.message; color: root.bad ? root.app.danger : root.app.winColor; font.pixelSize: 14
                Behavior on color { ColorAnimation { duration: 150 } } }
            ThemedTextField {
                id: input
                objectName: "quickInput"
                Layout.fillWidth: true; theme: root.app; visible: root.phase === "ask"
                placeholderText: "Move, e.g. Nf3"
                onAccepted: root.submit()
                Keys.onEscapePressed: event => { focus = false; root.focusScope.forceActiveFocus(); event.accepted = true; }
            }
            RowLayout { spacing: 6
                ActionButton { theme: root.app; compact: true; visible: root.phase === "ask"; label: "Show answer"; hint: "s"; onClicked: root.skip() }
                ActionButton { theme: root.app; compact: true; visible: root.phase === "feedback"; kind: "primary"; label: root.index + 1 >= root.items.length ? "Finish" : "Next"; hint: "Enter"; onClicked: root.next() }
            }
            Item { Layout.fillHeight: true }
        }
    }

    // Results
    Item {
        visible: root.phase === "done"; Layout.fillWidth: true; Layout.fillHeight: true
        ColumnLayout {
            anchors.centerIn: parent; width: Math.min(parent.width - 24, 420); spacing: 14
            Text { Layout.alignment: Qt.AlignHCenter; color: root.app.accent; font { pixelSize: 44; weight: Font.Bold } text: "+" + root.shownXp + " XP"
                opacity: root.phase === "done" ? 1 : 0; Behavior on opacity { NumberAnimation { duration: 400 } } }
            Text { Layout.alignment: Qt.AlignHCenter; color: root.app.fg; font.pixelSize: 15
                text: root.correct + " of " + root.items.length + " correct (" + root.pct(root.correct, root.items.length) + "%) · best combo " + root.bestCombo }
            Text { Layout.alignment: Qt.AlignHCenter; visible: !!root.result && root.result.perfect; color: root.app.winColor; font { pixelSize: 16; weight: Font.DemiBold } text: "Perfect session! +10 XP bonus" }
            Text { Layout.alignment: Qt.AlignHCenter; visible: root.crowned.length > 0; color: root.app.mistakeColor; font { pixelSize: 16; weight: Font.DemiBold } text: "★ Concept mastered: " + root.crowned.join(", ") + "  +20 XP" }
            ColumnLayout { Layout.fillWidth: true; spacing: 4
                Rectangle { Layout.fillWidth: true; height: 12; radius: 6; color: root.app.line
                    Rectangle { height: parent.height; radius: 6; width: parent.width * root.barFill; color: root.status && root.status.met ? root.app.winColor : root.app.accent } }
                Text { color: root.app.muted; font.pixelSize: 12; text: root.status ? "Daily goal: " + root.status.today + " / " + root.status.goal + " XP" + (root.status.met ? " — reached" : "") : "" }
            }
            Text { Layout.alignment: Qt.AlignHCenter; color: root.app.fg; font { pixelSize: 22; weight: Font.DemiBold }
                text: root.status ? "🔥 " + root.status.streak + (root.status.streak === 1 ? " day" : " days") + (root.reachedGoal ? "  +1" : "") : ""
                SequentialAnimation on scale { running: root.reachedGoal && root.phase === "done"; NumberAnimation { to: 1.25; duration: 220; easing.type: Easing.OutBack } NumberAnimation { to: 1.0; duration: 180 } } }
            ActionButton { Layout.alignment: Qt.AlignHCenter; theme: root.app; kind: "primary"; label: "Another session"; hint: "Enter"; onClicked: root.start() }
        }
    }
    Text {
        visible: root.phase === "empty"; Layout.fillWidth: true; Layout.fillHeight: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; wrapMode: Text.WordWrap
        color: root.app.muted; font.pixelSize: 15; text: root.message
    }
    Text { visible: root.phase === "loading"; Layout.fillWidth: true; Layout.fillHeight: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; color: root.app.muted; text: "Preparing your session…" }
}
