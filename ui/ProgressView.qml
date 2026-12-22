import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Road-to-GM progress: stage, latest test scores per area, mistake stats, weekly volume,
// position tests and the mistake taxonomy. Loaded only while shown.
ColumnLayout {
    id: root
    objectName: "progressView"
    required property var app
    required property Item focusScope
    anchors.fill: parent
    spacing: 12
    property string mode: "overview"   // overview | test | mistakes
    property var progress: null
    property var tests: []
    property var position: null         // current test position
    property var outcome: null          // last answer reply
    property var attempt: null          // finished attempt
    property var mistakes: []
    property var motifs: []   // tactical motifs missed or allowed in your games, most frequent first
    function motifName(t) { return t.replace(/([A-Z])/g, " $1").toLowerCase(); }
    property var categories: []
    property int testIndex: 0
    property int mistakeIndex: 0
    property bool onlyUntagged: true
    property int origin: -1
    property string error: ""
    readonly property bool narrow: width < 760
    readonly property var areaNames: ["tactics", "calculation", "strategy", "endgame", "opening"]
    readonly property var areaLabels: ({tactics: "Tactics", calculation: "Calculation", strategy: "Strategy", endgame: "Endgame", opening: "Opening"})

    function send(cmd, data) { error = ""; return app.send(cmd, data || {}); }
    function load() { send("train_progress"); send("train_test_list"); }
    function back() { if (mode === "overview") app.view = ""; else { mode = "overview"; attempt = null; origin = -1; load(); } }
    function startTest() { const t = tests[testIndex]; if (t) { attempt = null; outcome = null; send("train_test_start", {test: t.id}); } }
    function answer(move) { if (position) send("train_test_answer", {move: move}); }
    function openMistakes() { mode = "mistakes"; mistakeIndex = 0; loadMistakes(); }
    function loadMistakes() { send("train_mistakes", onlyUntagged ? {tag: "untagged"} : {}); }
    function current() { return mistakes[mistakeIndex] || null; }
    function tag(name) { const m = current(); if (m) send("train_tag_mistake", {id: m.id, tag: name}); }
    function squareName(index) { return "abcdefgh"[index % 8] + (8 - Math.floor(index / 8)); }
    function clickSquare(index) {
        const board = position ? app.decodeFen(position.fen) : [];
        if (!position || index < 0 || index >= board.length) return;
        if (origin < 0) {
            const piece = board[index] || "", white = position.side === "white";
            if (piece && (piece === piece.toUpperCase()) === white) origin = index;
            return;
        }
        if (origin === index) { origin = -1; return; }
        let move = squareName(origin) + squareName(index);
        if ((board[origin] || "").toLowerCase() === "p" && (move[3] === "8" || move[3] === "1")) move += "q";
        origin = -1; answer(move);
    }
    function pct(a) { return a && a.total ? a.correct / a.total : 0; }
    function catLabel(t) { return t === "untagged" ? "Untagged" : t; }
    readonly property int maxLoss: { let m = 1; for (const r of (progress ? progress.stats.by_category : [])) m = Math.max(m, r.loss_cp); return m; }

    Connections {
        target: root.app
        function onReplied(cmd, data, failure) {
            if (!cmd.startsWith("train_")) return;
            if (failure) { root.error = failure; return; }
            if (cmd === "train_progress") root.progress = data;
            else if (cmd === "train_stage_set") root.send("train_progress");
            else if (cmd === "train_test_list") root.tests = data.tests;
            else if (cmd === "train_test_start") { root.mode = "test"; root.position = data.position; root.outcome = null; }
            else if (cmd === "train_test_answer") {
                root.outcome = data; root.position = data.position || null;
                if (data.attempt) { root.attempt = data.attempt; root.position = null; }
            } else if (cmd === "train_test_import") { root.error = "Imported " + data.imported.map(t => t.name + " (" + t.positions + ")").join(", "); root.send("train_test_list"); }
            else if (cmd === "train_mistakes") { root.mistakes = data.mistakes; root.motifs = data.motifs || []; root.categories = data.categories; root.mistakeIndex = Math.min(root.mistakeIndex, Math.max(0, data.mistakes.length - 1)); }
            else if (cmd === "train_tag_mistake") { const i = root.mistakes.findIndex(m => m.id === data.mistake.id); if (i >= 0) { const copy = root.mistakes.slice(); copy[i] = data.mistake; root.mistakes = copy; root.mistakeIndex = Math.min(root.mistakes.length - 1, i + 1); } }
        }
    }
    Component.onCompleted: {
        app.viewKeys = (key, event) => {
            if (event.key === Qt.Key_Backspace) { root.back(); return true; }
            if (root.mode === "overview") {
                if (/^[1-6]$/.test(key)) root.send("train_stage_set", {stage: Number(key)});
                else if (key === "j" || event.key === Qt.Key_Down) root.testIndex = Math.min(root.tests.length - 1, root.testIndex + 1);
                else if (key === "k" || event.key === Qt.Key_Up) root.testIndex = Math.max(0, root.testIndex - 1);
                else if (key === "t" || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) root.startTest();
                else if (key === "m") root.openMistakes();
                else if (key === "i") importField.forceActiveFocus();
                else return false;
            } else if (root.mode === "test") {
                if (root.attempt) { if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) root.back(); else return false; }
                else if (key === "m") answerField.forceActiveFocus();
                else if (key === "s") root.answer("");
                else return false;
            } else {
                if (key === "j" || event.key === Qt.Key_Down) root.mistakeIndex = Math.min(root.mistakes.length - 1, root.mistakeIndex + 1);
                else if (key === "k" || event.key === Qt.Key_Up) root.mistakeIndex = Math.max(0, root.mistakeIndex - 1);
                else if (/^[1-7]$/.test(key) && root.categories.length) root.tag(root.categories[Number(key) - 1]);
                else if ((key === "a" || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && root.current()) root.tag(root.current().suggested);
                else if (key === "0" || key === "c") root.tag("");
                else if (key === "f") { root.onlyUntagged = !root.onlyUntagged; root.loadMistakes(); }
                else return false;
            }
            return true;
        };
        load();
    }
    Component.onDestruction: if (app.viewKeys) app.viewKeys = null

    PageHeader {
        theme: root.app
        title: root.mode === "test" ? "Position test" : root.mode === "mistakes" ? "Your mistakes" : "Progress"
        subtitle: root.mode === "mistakes" ? "Tag each mistake once: the pattern shows where to train." : root.progress ? "Stage " + root.progress.stage + " · " + root.progress.stage_name : ""
        secondaryLabel: root.mode === "overview" ? "Mistakes" : ""
        secondaryHint: root.narrow ? "" : "m"
        primaryLabel: root.mode === "overview" && root.tests.length ? "Start test" : ""
        primaryHint: root.narrow ? "" : "t"
        onBackRequested: root.back()
        onSecondaryRequested: root.openMistakes()
        onPrimaryRequested: root.startTest()
    }
    Text { Layout.fillWidth: true; visible: !!root.error; text: root.error; color: root.error.startsWith("Imported") ? app.winColor : app.danger; wrapMode: Text.Wrap }

    // Overview
    GridLayout {
        visible: root.mode === "overview"; Layout.fillWidth: true; Layout.fillHeight: true
        columns: root.narrow ? 1 : 2; columnSpacing: 12; rowSpacing: 12
        Panel {
            theme: root.app; Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 1
            ColumnLayout { anchors.fill: parent; spacing: 8
                Text { text: "Stage"; color: app.fg; font { pixelSize: 16; weight: Font.DemiBold } }
                Repeater {
                    model: root.progress ? root.progress.stages : []
                    Rectangle {
                        required property string modelData; required property int index
                        readonly property bool active: root.progress && root.progress.stage === index + 1
                        Layout.fillWidth: true; height: 28; radius: 7; color: active ? app.raised : "transparent"; border.width: active ? 1 : 0; border.color: app.accent
                        Text { anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter } text: (index + 1) + "  " + modelData; color: parent.active ? app.fg : app.muted; font { pixelSize: 13; weight: parent.active ? Font.DemiBold : Font.Normal } }
                        MouseArea { anchors.fill: parent; onClicked: root.send("train_stage_set", {stage: parent.index + 1}) }
                    }
                }
                Text { text: "1-6 sets your stage"; color: app.faint; font.pixelSize: 11 }
                Rectangle { Layout.fillWidth: true; height: 1; color: app.line }
                Text { text: "Latest test, per area"; color: app.fg; font { pixelSize: 16; weight: Font.DemiBold } }
                Repeater {
                    model: root.areaNames
                    RowLayout {
                        required property string modelData
                        readonly property var a: root.progress ? root.progress.areas[modelData] : null
                        Layout.fillWidth: true; spacing: 8
                        Text { Layout.preferredWidth: 90; text: root.areaLabels[modelData]; color: app.muted; font.pixelSize: 12 }
                        Rectangle { Layout.fillWidth: true; height: 10; radius: 5; color: app.line
                            Rectangle { width: parent.width * root.pct(parent.parent.a); height: parent.height; radius: 5; color: app.accent } }
                        Text { Layout.preferredWidth: 40; text: parent.a ? parent.a.correct + "/" + parent.a.total : "—"; color: app.muted; font { family: app.mono; pixelSize: 11 } }
                    }
                }
                Item { Layout.fillHeight: true }
            }
        }
        Panel {
            theme: root.app; Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 1
            ColumnLayout { anchors.fill: parent; spacing: 8
                Text { text: "Volume"; color: app.fg; font { pixelSize: 16; weight: Font.DemiBold } }
                Flow {
                    Layout.fillWidth: true; spacing: 8
                    Repeater {
                        model: root.progress ? [["Games", "games"], ["Puzzles", "puzzles"], ["Cards", "reviews"]] : []
                        StatCard { required property var modelData; theme: root.app; width: 110; label: modelData[0]; value: root.progress.volume.this_week[modelData[1]]; detail: "last week " + root.progress.volume.last_week[modelData[1]] }
                    }
                }
                Text { text: "Mistakes, last 30 days" + (root.progress && root.progress.stats.total ? " · " + root.progress.stats.total + " (−" + (root.progress.stats.loss_cp / 100).toFixed(1) + " pawns)" : ""); color: app.fg; font { pixelSize: 16; weight: Font.DemiBold } }
                Repeater {
                    model: root.progress ? root.progress.stats.by_category : []
                    RowLayout {
                        required property var modelData
                        Layout.fillWidth: true; spacing: 8
                        Text { Layout.preferredWidth: 100; text: root.catLabel(modelData.tag); color: app.muted; font.pixelSize: 12 }
                        Rectangle { Layout.fillWidth: true; height: 10; radius: 5; color: app.line
                            Rectangle { width: parent.width * modelData.loss_cp / root.maxLoss; height: parent.height; radius: 5; color: app.danger } }
                        Text { Layout.preferredWidth: 70; text: modelData.count + " · " + (modelData.loss_cp / 100).toFixed(1); color: app.muted; font { family: app.mono; pixelSize: 11 } }
                    }
                }
                Text { visible: root.progress && root.progress.stats.total === 0; text: "No mistakes in the last 30 days. Your Lichess games are checked automatically (Lichess analysis or local Stockfish)."; color: app.muted; font.pixelSize: 12; wrapMode: Text.Wrap; Layout.fillWidth: true }
                Rectangle { Layout.fillWidth: true; height: 1; color: app.line }
                Text { text: "Tests"; color: app.fg; font { pixelSize: 16; weight: Font.DemiBold } }
                ListView {
                    Layout.fillWidth: true; Layout.preferredHeight: Math.min(120, count * 30); clip: true
                    model: root.tests; currentIndex: root.testIndex
                    delegate: Rectangle {
                        required property var modelData; required property int index
                        width: ListView.view.width; height: 28; radius: 7; color: index === root.testIndex ? app.raised : "transparent"
                        Text { anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter } text: modelData.name + " · " + modelData.positions + " positions · " + modelData.attempts + " attempts"; color: app.fg; font.pixelSize: 12 }
                        MouseArea { anchors.fill: parent; onClicked: root.testIndex = parent.index; onDoubleClicked: root.startTest() }
                    }
                }
                Text { visible: root.tests.length === 0; text: "No test yet. Import a PGN with FEN, Area and solution."; color: app.muted; font.pixelSize: 12 }
                RowLayout { Layout.fillWidth: true; spacing: 8
                    ThemedTextField { id: importField; Layout.fillWidth: true; theme: app; placeholderText: "Path to a test .pgn (i)"
                        onAccepted: { root.send("train_test_import", {path: text}); text = ""; root.focusScope.forceActiveFocus(); }
                        Keys.onEscapePressed: { focus = false; root.focusScope.forceActiveFocus(); }
                    }
                    ActionButton { theme: app; label: "Import"; onClicked: { root.send("train_test_import", {path: importField.text}); importField.text = ""; } }
                }
                Item { Layout.fillHeight: true }
            }
        }
    }

    // Test run
    GridLayout {
        visible: root.mode === "test"; Layout.fillWidth: true; Layout.fillHeight: true
        columns: root.narrow ? 1 : 2; columnSpacing: 12; rowSpacing: 12
        Panel { theme: root.app; Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 1
            StudyBoard {
                anchors.centerIn: parent; width: Math.min(parent.width, parent.height); height: width
                app: root.app; fen: root.position ? root.position.fen : ""; flipped: !!root.position && root.position.side === "black"; selected: root.origin
                onSquareClicked: square => { root.focusScope.forceActiveFocus(); root.clickSquare(square); }
            }
        }
        Panel { theme: root.app; Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 1
            ColumnLayout { anchors.fill: parent; spacing: 10
                Text { Layout.fillWidth: true; visible: !!root.position; text: root.position ? (root.position.index + 1) + " / " + root.position.total + " · " + root.areaLabels[root.position.area] + " · " + root.position.side + " to move" : ""; color: app.fg; font { pixelSize: 16; weight: Font.DemiBold } }
                Text { Layout.fillWidth: true; visible: !!root.position; text: root.position ? root.position.title + (root.position.limit ? " · " + root.position.limit + " s limit" : "") : ""; color: app.muted; font.pixelSize: 12; wrapMode: Text.Wrap }
                Text { Layout.fillWidth: true; visible: !!root.outcome; text: root.outcome ? (root.outcome.correct ? "Correct." : (root.outcome.timed_out ? "Too slow. " : "Not quite. ") + "Answer: " + root.outcome.expected.join(" / ")) : ""; color: root.outcome && root.outcome.correct ? app.winColor : app.danger; wrapMode: Text.Wrap }
                Text { Layout.fillWidth: true; visible: !!root.attempt; text: root.attempt ? "Finished: " + root.attempt.correct + "/" + root.attempt.total : ""; color: app.accent; font { pixelSize: 20; weight: Font.DemiBold } }
                Repeater {
                    model: root.attempt ? Object.keys(root.attempt.areas) : []
                    Text { required property string modelData; text: root.areaLabels[modelData] + "  " + root.attempt.areas[modelData].correct + "/" + root.attempt.areas[modelData].total; color: app.fg; font.pixelSize: 14 }
                }
                Item { Layout.fillHeight: true }
                ThemedTextField { id: answerField; visible: !!root.position; Layout.fillWidth: true; theme: app; placeholderText: "Your move, e.g. Qh5 (m) — or click the board"
                    onAccepted: { const t = text; text = ""; root.answer(t); }
                    Keys.onEscapePressed: { focus = false; root.focusScope.forceActiveFocus(); }
                }
                RowLayout { Layout.fillWidth: true; spacing: 7
                    ActionButton { visible: !!root.position; Layout.fillWidth: true; theme: app; label: "Answer"; hint: "↵"; onClicked: { const t = answerField.text; answerField.text = ""; root.answer(t); } }
                    ActionButton { visible: !!root.position; theme: app; label: "Skip"; hint: "s"; onClicked: root.answer("") }
                    ActionButton { visible: !!root.attempt; Layout.fillWidth: true; theme: app; kind: "primary"; label: "Done"; hint: "↵"; onClicked: root.back() }
                }
            }
        }
    }

    // Mistakes
    GridLayout {
        visible: root.mode === "mistakes"; Layout.fillWidth: true; Layout.fillHeight: true
        columns: root.narrow ? 1 : 2; columnSpacing: 12; rowSpacing: 12
        Panel { theme: root.app; Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 1
            ColumnLayout { anchors.fill: parent; spacing: 8
                RowLayout { Layout.fillWidth: true
                    Text { Layout.fillWidth: true; text: root.mistakes.length + (root.onlyUntagged ? " untagged" : " mistakes"); color: app.fg; font { pixelSize: 16; weight: Font.DemiBold } }
                    ActionButton { compact: true; theme: app; label: root.onlyUntagged ? "Show all" : "Untagged only"; hint: "f"; onClicked: { root.onlyUntagged = !root.onlyUntagged; root.loadMistakes(); } }
                }
                Text { Layout.fillWidth: true; visible: root.motifs.length > 0; wrapMode: Text.Wrap; color: app.muted; font.pixelSize: 12
                    text: "Tactics in your games: " + root.motifs.map(m => root.motifName(m.theme) + " " + m.count + (m.fixed ? " (" + m.fixed + " fixed)" : "")).join(" · ") + ". They come back in quick sessions (e) until fixed." }
                ListView {
                    id: mistakeList; Layout.fillWidth: true; Layout.fillHeight: true; clip: true; spacing: 4
                    model: root.mistakes; currentIndex: root.mistakeIndex
                    onCurrentIndexChanged: positionViewAtIndex(currentIndex, ListView.Contain)
                    delegate: Rectangle {
                        required property var modelData; required property int index
                        width: mistakeList.width; height: 44; radius: 8; color: index === root.mistakeIndex ? app.raised : "transparent"
                        Column { anchors { fill: parent; margins: 8 } spacing: 2
                            Text { text: Math.floor(modelData.ply / 2) + 1 + (modelData.ply % 2 ? "... " : ". ") + modelData.san + "  " + modelData.judgment + " · −" + (modelData.loss_cp / 100).toFixed(1)
                                + (modelData.motif ? " · missed " + root.motifName(modelData.motif) : modelData.allowed ? " · allowed " + root.motifName(modelData.allowed) : ""); color: app.fg; font.pixelSize: 13 }
                            Text { text: modelData.white + " – " + modelData.black + " · " + modelData.phase + " · " + (modelData.tag ? modelData.tag : "suggest " + modelData.suggested); color: modelData.tag ? app.winColor : app.muted; font.pixelSize: 11 }
                        }
                        MouseArea { anchors.fill: parent; onClicked: root.mistakeIndex = parent.index }
                    }
                }
                Text { visible: root.mistakes.length === 0; text: root.onlyUntagged ? "Nothing left to tag." : "No analysed mistakes yet."; color: app.muted; font.pixelSize: 12 }
            }
        }
        Panel { theme: root.app; Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 1
            ColumnLayout { anchors.fill: parent; spacing: 8; visible: !!root.current()
                StudyBoard {
                    Layout.alignment: Qt.AlignHCenter; Layout.preferredWidth: Math.min(380, parent.width); Layout.preferredHeight: Layout.preferredWidth
                    app: root.app; fen: root.current() ? root.current().fen : ""; flipped: !!root.current() && root.current().color === "black"
                    arrows: { const m = root.current(), a = []; if (!m) return a;
                        if (m.played_uci) a.push({from: m.played_uci.slice(0, 2), to: m.played_uci.slice(2, 4), color: app.danger});
                        if (m.best_uci) a.push({from: m.best_uci.slice(0, 2), to: m.best_uci.slice(2, 4), color: app.winColor}); return a; }
                }
                RowLayout { Layout.fillWidth: true; spacing: 14
                    Text { text: root.current() ? "● You played " + root.current().san : ""; color: app.danger; font { pixelSize: 14; weight: Font.DemiBold } }
                    Text { text: root.current() ? "● Better " + root.current().best : ""; color: app.winColor; font { pixelSize: 14; weight: Font.DemiBold } }
                }
                Text { Layout.fillWidth: true; visible: !!root.current() && (!!root.current().motif || !!root.current().allowed); color: app.mistakeColor; wrapMode: Text.Wrap; font.pixelSize: 13
                    text: { const m = root.current(); if (!m) return ""; const first = s => s.split(" ").slice(0, 4).join(" ");
                        return m.motif ? "You missed a " + root.motifName(m.motif) + ": " + first(m.line) : m.allowed ? "Your move allowed a " + root.motifName(m.allowed) + ": " + first(m.refutation) : ""; } }
                Text { Layout.fillWidth: true; visible: !!root.current() && !!root.current().line; text: root.current() ? "Engine line: " + root.current().line : ""; color: app.muted; wrapMode: Text.Wrap; font.pixelSize: 12 }
                Flow { Layout.fillWidth: true; spacing: 6
                    Repeater {
                        model: root.categories
                        ActionButton { required property string modelData; required property int index; compact: true; theme: app; label: modelData; hint: String(index + 1)
                            kind: root.current() && root.current().tag === modelData ? "primary" : "normal"; onClicked: root.tag(modelData) }
                    }
                }
                Text { text: "a / ↵ accept suggestion (" + (root.current() ? root.current().suggested : "") + ") · 0 clears · j/k move"; color: app.faint; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true }
                Item { Layout.fillHeight: true }
            }
        }
    }
}
