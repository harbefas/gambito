import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Play-out drills, sparring and the bot ladder against local Stockfish: sets (or bots), a set's drills, then the board.
Item {
    id: root
    objectName: "drillsView"
    required property var app
    required property Item focusScope
    anchors.fill: parent
    property string mode: "sets"   // sets | set | bots | play
    property var sets: []
    property var setData: null
    property var drills: []
    property var session: null
    property var bots: null
    property string botSide: "random"
    property bool busy: false
    property int index: 0
    property int origin: -1
    property string error: ""
    readonly property bool narrow: width < 820
    readonly property var list: mode === "sets" ? sets : mode === "bots" ? (bots ? bots.bots.concat(bots.bosses) : []) : drills
    readonly property bool done: !!session && session.status === "done"

    function send(cmd, data) { error = ""; return app.send(cmd, data || {}); }
    function squareName(i) { return "abcdefgh"[i % 8] + (8 - Math.floor(i / 8)); }
    function openSet(id) { index = 0; mode = "set"; send("drill_set", {set: id}); }
    function start(id) { busy = true; origin = -1; mode = "play"; send("drill_start", {drill: id}); }
    function startNext() { if (setData && setData.set) send("drill_next", {set: setData.set.id}); }
    function openBots() { index = 0; mode = "bots"; send("drill_bots"); }
    function startBot(b) { if (!b.unlocked) { error = "Beat the previous bot first."; return; } busy = true; origin = -1; mode = "play"; send("drill_start", {bot: b.id, side: botSide}); }
    function retry() { if (!session) return; busy = true; origin = -1; if (session.bot) send("drill_start", {bot: session.bot, side: session.side}); else if (session.drill) send("drill_start", {drill: session.drill}); else send("drill_start", {fen: session.start_fen, side: session.side, goal: session.goal, moves: session.limit || 0, elo: session.elo || 0, skill: session.skill === null ? undefined : session.skill, title: session.title}); }
    function spar() { busy = true; mode = "play"; const elo = Number(sparElo.text); send("drill_start", {fen: sparFen.text.trim(), goal: "play", elo: elo > 0 ? elo : 0, title: "Sparring"}); }
    function leave() {
        if (mode === "play") { const bot = session && session.bot; if (session) app.send("drill_close", {session: session.session, quiet: true}); session = null; busy = false; if (bot) { mode = "bots"; send("drill_bots"); return; } mode = setData ? "set" : "sets"; send(setData ? "drill_set" : "drill_sets", setData ? {set: setData.set.id} : {}); }
        else if (mode === "set" || mode === "bots") { mode = "sets"; index = 0; send("drill_sets"); }
        else app.view = "";
    }
    function move(notation) { if (busy || !session || session.status !== "playing") return; busy = true; app.send("drill_move", {session: session.session, notation: notation}); }
    function select(sq) {
        if (!session || busy || session.turn !== "user") return;
        const board = app.decodeFen(session.fen), piece = board[sq] || "";
        if (origin < 0) { if (piece && session.legal.some(u => u.slice(0, 2) === squareName(sq))) origin = sq; return; }
        const from = squareName(origin); origin = -1;
        if (from !== squareName(sq)) move(from + squareName(sq));
    }
    function targets() { if (origin < 0 || !session) return []; const f = squareName(origin); return session.legal.filter(u => u.slice(0, 2) === f).map(u => (8 - Number(u[3])) * 8 + u.charCodeAt(2) - 97); }
    function statusColor(s) { return s === "mastered" ? app.winColor : s === "failed" ? app.danger : s === "learning" ? app.accent : app.muted; }

    Connections {
        target: root.app
        function onDrillsStartChanged() { if (root.app.drillsStart === "bots") { root.app.drillsStart = ""; root.openBots(); } }
        function onReplied(cmd, data, failure) {
            if (!cmd.startsWith("drill_")) return;
            root.busy = false;
            if (failure) { root.error = failure; return; }
            if (cmd === "drill_sets") root.sets = data.sets;
            else if (cmd === "drill_bots") { root.bots = data; if (root.index === 0) root.index = Math.max(0, data.bots.findIndex(b => b.unlocked && !b.won)); }
            else if (cmd === "drill_examples" || cmd === "drill_import") root.app.send("drill_sets", {});
            else if (cmd === "drill_set") { root.setData = data; root.drills = data.drills; const n = data.drills.findIndex(d => d.id === data.next); if (root.index === 0 && n > 0) root.index = n; }
            else if (cmd === "drill_next") { if (data.drill) root.start(data.drill.id); else root.error = "Every drill in this set is mastered."; }
            else if (cmd === "drill_start" || cmd === "drill_move" || cmd === "drill_resign") { root.session = data; root.mode = "play"; }
            else if (cmd === "drill_analyse") root.app.selectedId = data.game;
            else if (cmd === "drill_study") root.error = "Saved as a study chapter.";
        }
    }
    Component.onCompleted: {
        app.viewKeys = handleKey;
        if (app.drillsStart === "bots") { app.drillsStart = ""; openBots(); } else send("drill_sets");
        Qt.callLater(function() { root.focusScope.forceActiveFocus(); });
    }
    Component.onDestruction: if (app.viewKeys) app.viewKeys = null
    function handleKey(key, event) {
        if (event.key === Qt.Key_Backspace) { leave(); return true; }
        if (mode !== "play") {
            const last = list.length - 1;
            if (key === "j" || event.key === Qt.Key_Down) index = Math.min(Math.max(0, last), index + 1);
            else if (key === "k" || event.key === Qt.Key_Up) index = Math.max(0, index - 1);
            else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { const x = list[index]; if (!x) return true; if (mode === "sets") openSet(x.id); else if (mode === "bots") startBot(x); else start(x.id); }
            else if (key === "b" && mode === "sets") openBots();
            else if (key === "c" && mode === "bots") botSide = botSide === "random" ? "white" : botSide === "white" ? "black" : "random";
            else if (key === "n" && mode === "set") startNext();
            else if (key === "e" && mode === "sets") send("drill_examples");
            else if (key === "p" && mode === "sets") spar();
            else if (key === "m" && mode === "sets") { sparFen.forceActiveFocus(); }
            else return false;
            return true;
        }
        if (key === "y") retry();
        else if (key === "n" && session && session.drill && done) startNext();
        else if (key === "r" && session && !done) { busy = true; send("drill_resign", {session: session.session}); }
        else if (key === "a" && session) send("drill_analyse", {session: session.session});
        else if (key === "s" && session && session.goal === "play" || key === "s" && done) send("drill_study", {session: session.session});
        else if (key === "m") typed.forceActiveFocus();
        else return false;
        return true;
    }

    ColumnLayout {
        anchors.fill: parent; spacing: 12
        PageHeader {
            theme: root.app
            title: root.mode === "play" && root.session ? root.session.title : root.mode === "set" && root.setData ? root.setData.set.title : root.mode === "bots" ? "Bot ladder" : "Drills"
            subtitle: root.mode === "sets" ? "Play positions out against Stockfish. Failed drills come back first. b opens the bot ladder." : root.mode === "set" ? "Enter starts a drill · n starts the next due one."
                : root.mode === "bots" ? (root.bots ? root.bots.beaten + " of " + root.bots.total + " beaten · " : "") + "beat a bot to unlock the next · c side: " + root.botSide : "You play " + (root.session ? root.session.side : "") + "."
            secondaryLabel: root.mode === "sets" ? "Examples" : ""
            secondaryHint: root.narrow ? "" : "e"
            onBackRequested: root.leave()
            onSecondaryRequested: root.send("drill_examples")
        }
        Text { Layout.fillWidth: true; visible: !!root.error; text: root.error; color: root.error.startsWith("Saved") ? root.app.winColor : root.app.danger; wrapMode: Text.Wrap }

        // Sets and drills
        RowLayout {
            visible: root.mode !== "play"; Layout.fillWidth: true; Layout.fillHeight: true; spacing: 12
            Panel {
                theme: root.app; Layout.fillWidth: true; Layout.fillHeight: true
                ListView {
                    id: items; objectName: "drillList"; anchors { fill: parent; margins: 12 } clip: true; spacing: 6
                    model: root.list; currentIndex: root.index
                    onCurrentIndexChanged: positionViewAtIndex(currentIndex, ListView.Contain)
                    delegate: Item {
                        id: row
                        required property var modelData; required property int index
                        readonly property bool bot: root.mode === "bots"
                        // The bosses start a section of their own under the ladder.
                        readonly property bool firstBoss: bot && !!modelData.boss && index > 0 && !root.list[index - 1].boss
                        width: items.width; height: 62 + (firstBoss ? 34 : 0)
                        Text { visible: row.firstBoss; y: 8; text: "Bosses · stage exams and famous games"; color: root.app.mistakeColor; font { pixelSize: 13; weight: Font.DemiBold } }
                        Rectangle {
                            anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 62
                            radius: 10; color: row.index === root.index ? root.app.raised : "transparent"; border.color: row.index === root.index ? root.app.accent : root.app.line
                            // Rating badge: brighter the stronger the bot.
                            Rectangle {
                                id: badge; visible: row.bot; anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter } width: 44; height: 44; radius: row.modelData.boss ? 10 : 22
                                opacity: row.bot && !row.modelData.unlocked ? 0.4 : 1
                                color: root.app.mix(root.app.panel, row.modelData.boss ? root.app.mistakeColor : root.app.accent, row.bot ? Math.min(0.85, 0.2 + (row.modelData.rating - 800) / 2400) : 0)
                                Text { anchors.centerIn: parent; color: root.app.bg; font { pixelSize: 12; weight: Font.Bold } text: row.bot ? (row.modelData.unlocked ? (row.modelData.estimate ? "≈" : "") + row.modelData.rating : "🔒") : "" }
                            }
                            Column { anchors { fill: parent; margins: 10; leftMargin: row.bot ? 66 : 10 } spacing: 4
                                opacity: row.bot && !row.modelData.unlocked ? 0.5 : 1
                                Text { width: parent.width; elide: Text.ElideRight; color: root.app.fg; font.weight: Font.DemiBold
                                    text: row.bot ? (row.modelData.boss ? "👑 " : "") + row.modelData.name + (row.modelData.won ? "  ✓ beaten" : "") : row.modelData.title }
                                Text { width: parent.width; elide: Text.ElideRight; color: root.mode === "sets" || row.bot ? root.app.muted : root.statusColor(row.modelData.status); font.pixelSize: 11
                                    text: root.mode === "sets" ? row.modelData.total + " drills · " + row.modelData.mastered + " mastered · " + row.modelData.failed + " failed · " + row.modelData.new + " new"
                                        : row.bot ? row.modelData.style + (row.modelData.side ? " · you play " + row.modelData.side : "") + (row.modelData.won + row.modelData.drawn + row.modelData.lost ? " · " + row.modelData.won + "W " + row.modelData.drawn + "D " + row.modelData.lost + "L" : "")
                                        : row.modelData.status + " · " + row.modelData.goal + " as " + row.modelData.side + (row.modelData.moves ? " · " + row.modelData.moves + " moves" : "") + (row.modelData.source ? " · " + row.modelData.source : "") }
                            }
                            MouseArea { anchors.fill: parent; onClicked: { root.index = row.index; root.focusScope.forceActiveFocus(); if (root.mode === "sets") root.openSet(row.modelData.id); else if (row.bot) root.startBot(row.modelData); else root.start(row.modelData.id); } }
                        }
                    }
                    EmptyState { anchors.centerIn: parent; visible: items.count === 0 && root.mode === "sets"; theme: root.app; title: "No drill sets yet"; detail: "Load the classic endgames or import a PGN with FEN, Goal and Side headers."; action: "Load examples"; onActivated: root.send("drill_examples") }
                }
            }
            Panel {
                visible: root.mode === "sets" && !root.narrow; theme: root.app; Layout.fillHeight: true; Layout.preferredWidth: 320
                ColumnLayout { anchors { fill: parent; margins: 14 } spacing: 10
                    Text { text: "Sparring"; color: root.app.fg; font { pixelSize: 16; weight: Font.DemiBold } }
                    Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: root.app.muted; font.pixelSize: 12; text: "Play any position against a weakened Stockfish, then analyse the game or save it as a study chapter." }
                    ThemedTextField { id: sparFen; Layout.fillWidth: true; theme: root.app; placeholderText: "FEN (empty: start position)"; Keys.onEscapePressed: { focus = false; root.focusScope.forceActiveFocus(); } }
                    ThemedTextField { id: sparElo; Layout.fillWidth: true; theme: root.app; placeholderText: "Engine Elo, 1320-3190 (empty: full strength)"; Keys.onEscapePressed: { focus = false; root.focusScope.forceActiveFocus(); } }
                    ActionButton { Layout.fillWidth: true; theme: root.app; label: "Spar"; hint: "p"; onClicked: root.spar() }
                    ActionButton { Layout.fillWidth: true; theme: root.app; label: "Bot ladder"; hint: "b"; onClicked: root.openBots() }
                    Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: root.app.faint; font.pixelSize: 11; text: "m edits the FEN · j k pick · enter opens · e examples" }
                    Item { Layout.fillHeight: true }
                }
            }
        }

        // Board
        GridLayout {
            visible: root.mode === "play"; Layout.fillWidth: true; Layout.fillHeight: true; columns: root.narrow ? 1 : 2; columnSpacing: 12; rowSpacing: 12
            Panel {
                theme: root.app; Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: root.narrow ? 0 : 500
                StudyBoard {
                    anchors.centerIn: parent; width: Math.min(parent.width - 28, parent.height - 28); height: width
                    app: root.app; fen: root.session ? root.session.fen : ""; flipped: !!root.session && root.session.side === "black"
                    selected: root.origin; targets: root.targets()
                    onSquareClicked: square => { root.focusScope.forceActiveFocus(); root.select(square); }
                }
            }
            Panel {
                theme: root.app; Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: root.narrow ? 0 : 340
                ColumnLayout { anchors { fill: parent; margins: 16 } spacing: 10
                    Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: root.app.fg; font { pixelSize: 15; weight: Font.DemiBold }
                        text: !root.session ? "" : root.session.bot ? (root.session.famous ? root.session.title : "Beat " + root.session.title) : root.session.goal === "win" ? "Goal: win" : root.session.goal === "draw" ? "Goal: hold the draw" : "Sparring" + (root.session.elo ? " · engine " + root.session.elo : "") }
                    Text { Layout.fillWidth: true; wrapMode: Text.Wrap; visible: !!root.session && !!root.session.famous; color: root.session && root.session.left_book ? root.app.danger : root.app.muted; font.pixelSize: 12
                        text: root.session && root.session.left_book ? "You left the historical line: the engine defends now. Still win it." : "Play the winner's moves; the bot answers as in the real game." }
                    Text { visible: !!root.session && !!root.session.limit; color: root.app.muted; font.pixelSize: 13; text: root.session && root.session.limit ? root.session.moves_left + " of " + root.session.limit + " moves left" : "" }
                    Text { visible: !!root.session && root.session.eval_label !== undefined && root.session.eval_label !== null; color: root.app.muted; font.pixelSize: 12; text: root.session && root.session.eval_label ? "Engine eval for you: " + root.session.eval_label : "" }
                    Text { objectName: "drillThinking"; visible: root.busy && !root.done; color: root.app.accent; font.pixelSize: 13; text: "Stockfish is thinking…" }
                    Text { visible: !root.busy && !!root.session && root.session.status === "playing"; color: root.app.muted; font.pixelSize: 12; text: "Your move." }
                    Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: root.app.muted; font { family: root.app.mono; pixelSize: 12 } text: root.session ? root.session.sans.join(" ") : "" }
                    Rectangle {
                        objectName: "drillResult"; visible: root.done; Layout.fillWidth: true; implicitHeight: banner.implicitHeight + 24; radius: 10
                        readonly property string outcome: root.done && root.session.result ? root.session.result.outcome : ""
                        color: root.app.mix(root.app.panel, outcome === "success" ? root.app.winColor : outcome === "fail" ? root.app.danger : root.app.accent, 0.18)
                        border.color: outcome === "success" ? root.app.winColor : outcome === "fail" ? root.app.danger : root.app.accent
                        Column { id: banner; anchors { left: parent.left; right: parent.right; top: parent.top; margins: 12 } spacing: 3
                            Text { text: root.session && root.session.bot ? (parent.parent.outcome === "success" ? "You won" : "Not this time") : parent.parent.outcome === "success" ? "Solved" : parent.parent.outcome === "fail" ? "Not this time" : "Game over"; color: root.app.fg; font { pixelSize: 16; weight: Font.DemiBold } }
                            Text { width: parent.width; wrapMode: Text.Wrap; color: root.app.muted; font.pixelSize: 12; text: (root.done && root.session.result ? root.session.result.reason : "") + (root.done && root.session.first_win ? (root.session.boss ? " · boss defeated for the first time" : " · first win, the next bot is unlocked") : "") }
                        }
                    }
                    Item { Layout.fillHeight: true }
                    ThemedTextField {
                        id: typed; Layout.fillWidth: true; theme: root.app; placeholderText: "Type a move (SAN or UCI)"
                        onAccepted: { root.move(text); text = ""; }
                        Keys.onEscapePressed: { focus = false; root.focusScope.forceActiveFocus(); }
                    }
                    Flow { Layout.fillWidth: true; spacing: 7
                        ActionButton { compact: true; theme: root.app; label: "Retry"; hint: "y"; onClicked: root.retry() }
                        ActionButton { compact: true; visible: root.done && !!root.session && !!root.session.drill; theme: root.app; label: "Next"; hint: "n"; onClicked: root.startNext() }
                        ActionButton { compact: true; visible: !root.done; theme: root.app; kind: "danger"; label: root.session && root.session.goal === "play" ? "End" : "Give up"; hint: "r"; onClicked: { root.busy = true; root.send("drill_resign", {session: root.session.session}); } }
                        ActionButton { compact: true; theme: root.app; label: "Analyse"; hint: "a"; onClicked: root.send("drill_analyse", {session: root.session.session}) }
                        ActionButton { compact: true; visible: root.done || (!!root.session && root.session.goal === "play"); theme: root.app; label: "Save to study"; hint: "s"; onClicked: root.send("drill_study", {session: root.session.session}) }
                    }
                }
            }
        }
    }
}
