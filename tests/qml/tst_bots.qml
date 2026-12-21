import QtQuick
import QtTest
import "../../ui"

// Bot ladder in the drills view, driven with a stub app (daemon replies fed by hand).
Item {
    id: host
    width: 1000; height: 640
    QtObject {
        id: stub
        signal replied(string cmd, var data, string error)
        property string view: "drills"
        property string drillsStart: "bots"
        property string selectedId: ""
        property var viewKeys: null
        property var sent: []
        property var cosmetics: ({pieces: "merida", board: ["#e8dcc0", "#9c7f5f"], title: ""})
        readonly property color bg: "#121719"
        readonly property color fg: "#e6e3db"
        readonly property color accent: "#c5dc9c"
        readonly property color danger: "#df8f83"
        readonly property color panel: "#1a2022"
        readonly property color raised: "#20282a"
        readonly property color line: "#2c3436"
        readonly property color muted: "#8f918b"
        readonly property color faint: "#6b6e69"
        readonly property color winColor: "#629924"
        readonly property color squareLight: cosmetics.board[0]
        readonly property color squareDark: cosmetics.board[1]
        readonly property color selection: "#b0bd68"
        readonly property string mono: "monospace"
        function mix(a, b, t) { return Qt.tint(a, Qt.rgba(b.r, b.g, b.b, t)); }
        function alpha(c, a) { return Qt.rgba(c.r, c.g, c.b, a); }
        function send(cmd, data) { sent = sent.concat([{cmd: cmd, data: data}]); return true; }
        function decodeFen(fen) {
            const r = [];
            for (const c of fen.split(" ")[0]) { if (c === "/") continue; if (c >= "1" && c <= "8") for (let n = 0; n < Number(c); n++) r.push(""); else r.push(c); }
            return r;
        }
        function glyph(p) { return ({k:"♚", q:"♛", r:"♜", b:"♝", n:"♞", p:"♟"})[(p || "").toLowerCase()] || ""; }
        function pieceUrl(p) { return p && cosmetics.pieces ? Qt.resolvedUrl("../../ui/pieces/" + cosmetics.pieces + "/" + (p === p.toUpperCase() ? "w" : "b") + p.toUpperCase() + ".svg") : ""; }
    }
    FocusScope { id: scope; anchors.fill: parent; focus: true }
    Rectangle { id: holder; width: 1000; height: 640; color: stub.bg }
    Component { id: drillsC; DrillsView { app: stub; focusScope: scope } }

    readonly property var ladder: ({beaten: 1, total: 3, bots: [
        {id: "pip", name: "Pip", rating: 800, estimate: true, style: "Still learning.", won: 1, drawn: 0, lost: 2, unlocked: true},
        {id: "rosa", name: "Rosa", rating: 1000, estimate: true, style: "Loves a quick mate.", won: 0, drawn: 0, lost: 0, unlocked: true},
        {id: "fabio", name: "Fabio", rating: 1200, estimate: true, style: "Coffeehouse Italian.", won: 0, drawn: 0, lost: 0, unlocked: false}],
        bosses: [{id: "boss-1", name: "The Gatekeeper", rating: 1200, estimate: false, style: "Stage 1 boss.", won: 0, drawn: 0, lost: 0, unlocked: true, boss: true, stage: "1", side: ""},
            {id: "opera", name: "Opera Game (1858)", rating: 2200, estimate: false, style: "Be Morphy.", won: 0, drawn: 0, lost: 0, unlocked: true, boss: true, stage: "", side: "white"}]})

    TestCase {
        name: "Bots"
        when: windowShown
        property var view: null
        function last(cmd) { const a = stub.sent.filter(x => x.cmd === cmd); return a.length ? a[a.length - 1].data : null; }
        function key(k, code) { return view.handleKey(k, {key: code || 0}); }
        property string shots: ""   // a folder to save screenshots of the ladder and a won game into
        function shot(name) {
            if (!shots) return;
            let saved = false; holder.grabToImage(r => { r.saveToFile(shots + "/" + name + ".png"); saved = true; });
            tryVerify(() => saved, 3000);
        }

        function test_ladder_flow() {
            stub.sent = [];
            view = drillsC.createObject(holder, {width: 1000, height: 640});
            compare(view.mode, "bots"); compare(stub.drillsStart, "");
            verify(last("drill_bots") !== null);
            stub.replied("drill_bots", host.ladder, "");
            compare(view.list.length, 5);
            compare(view.index, 1, "starts on the first unlocked bot not yet beaten");
            wait(50); shot("bots-ladder");

            key("c"); compare(view.botSide, "white");
            view.index = 2; key("", Qt.Key_Return);
            verify(view.error.length > 0, "locked bot refused"); compare(last("drill_start"), null);
            view.index = 1; key("", Qt.Key_Return);
            compare(last("drill_start").bot, "rosa"); compare(last("drill_start").side, "white");

            const fen = "r1bqkb1r/pppp1Qpp/2n2n2/4p3/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 0 4";
            stub.replied("drill_start", {session: "s1", bot: "rosa", title: "Rosa", goal: "win", side: "white", fen: fen, status: "done", turn: "engine", legal: [],
                sans: ["e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6", "Qxf7#"], result: {outcome: "success", reason: "checkmate"}, first_win: true}, "");
            compare(view.mode, "play");
            wait(100); shot("bots-won");
            key("y"); compare(last("drill_start").bot, "rosa");

            view.leave(); view.index = 4; key("", Qt.Key_Return); compare(last("drill_start").bot, "opera");
            stub.replied("drill_start", {session: "s2", bot: "opera", boss: true, famous: true, left_book: true, title: "Opera Game (1858)", goal: "win", side: "white", status: "playing", turn: "user", legal: ["e2e4"],
                fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", sans: [], result: null, first_win: false}, "");
            wait(100); shot("bots-opera");

            stub.sent = []; view.leave();
            compare(view.mode, "bots"); verify(last("drill_close") !== null); verify(last("drill_bots") !== null);
            view.leave(); compare(view.mode, "sets");
        }
        function test_bots_command_while_open() {
            stub.drillsStart = ""; stub.sent = [];
            view = drillsC.createObject(holder, {width: 1000, height: 640});
            compare(view.mode, "sets");
            stub.drillsStart = "bots";
            compare(view.mode, "bots"); compare(stub.drillsStart, "");
        }
        function init() { wait(0); stub.drillsStart = "bots"; }   // wait(0) flushes the deferred deletion of the previous view
        function cleanup() { if (view) { view.destroy(); view = null; } }
    }
}
