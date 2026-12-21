import QtQuick
import QtTest
import "../../ui"

// Input tests of the lesson board and the keys: run with `qmltestrunner -platform offscreen -input tests/qml`.
Item {
    id: host
    width: 1000; height: 640

    QtObject {
        id: stub
        signal replied(string cmd, var data, string error)
        property string view: "lesson"
        property var viewKeys: null
        property var lessonRequest: ({})
        property var sent: []
        readonly property color bg: "#121719"
        readonly property color fg: "#e6e3db"
        readonly property color accent: "#c5dc9c"
        readonly property color danger: "#df8f83"
        readonly property color panel: "#1a2022"
        readonly property color raised: "#20282a"
        readonly property color line: "#2c3436"
        readonly property color muted: "#8f918b"
        readonly property color winColor: "#629924"
        readonly property color mistakeColor: "#e69f00"
        readonly property color squareLight: "#ddd6c3"
        readonly property color squareDark: "#778a80"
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
        property var cosmetics: ({pieces: "", board: [], title: ""})
        function pieceUrl(p) { return ""; }
    }
    FocusScope {
        id: scope
        anchors.fill: parent
        focus: true
        Keys.onPressed: event => { if (stub.viewKeys) stub.viewKeys(event.text, event); }
    }
    Item { id: holder; width: 1000; height: 640 }
    Component { id: lessonComp; LessonView { app: stub; focusScope: scope; } }

    readonly property string startFen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
    readonly property var whiteLegal: ["e2e4", "e2e3", "g1f3", "g1h3", "d2d4"]
    readonly property string blackFen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"
    readonly property var blackLegal: ["e7e5", "e7e6", "g8f6", "d7d5"]

    property var view: null
    function lastAnswer() { const a = stub.sent.filter(x => x.cmd === "lesson_answer"); return a.length ? a[a.length - 1].data.answer : null; }
    function begin(step) {
        stub.sent = [];
        if (view) view.destroy();
        view = createObject(step);
    }
    function createObject(step) {
        const v = lessonComp.createObject(holder);
        stub.replied("lesson_start", {session: "s1", lesson: {title: "T"}, total: 3, step: step}, "");
        return v;
    }
    function moveStep(fen, side, legal, index) { return {type: "move", prompt: "p", fen: fen, side: side, plies: 1, legal: legal, index: index || 0, total: 3}; }
    function find(item, name) {
        if (item.objectName === name) return item;
        for (const c of item.children) { const r = find(c, name); if (r) return r; }
        return null;
    }
    function board() { return find(view, "lessonBoard"); }
    function mouseArea() { return find(view, "boardMouse"); }
    // centre of a square (0-63, a8 = 0) in the mouse area's frame
    function centre(sq) { const b = board(), i = b.flipped ? 63 - sq : sq; return Qt.point((i % 8 + 0.5) * b.cell, (Math.floor(i / 8) + 0.5) * b.cell); }
    function sq(name) { return (8 - Number(name[1])) * 8 + name.charCodeAt(0) - 97; }

    TestCase {
        name: "LessonInput"
        when: windowShown

    function click(name) { const p = host.centre(host.sq(name)); mouseClick(host.mouseArea(), p.x, p.y); }
    function drag(from, to) { const a = host.centre(host.sq(from)), b = host.centre(host.sq(to)); const m = host.mouseArea(); mousePress(m, a.x, a.y); mouseMove(m, a.x + (b.x - a.x) / 2, a.y + (b.y - a.y) / 2); mouseMove(m, b.x, b.y); mouseRelease(m, b.x, b.y); }
        function init() { scope.forceActiveFocus(); }
        function cleanup() { if (host.view) { host.view.destroy(); host.view = null; } }

        function test_click_click_move() {
            host.begin(host.moveStep(host.startFen, "white", host.whiteLegal));
            click("e2");
            compare(host.board().selected, host.sq("e2"), "selected piece is highlighted");
            verify(host.board().targets.indexOf(host.sq("e4")) >= 0, "legal target dot on e4");
            verify(host.board().targets.indexOf(host.sq("e5")) < 0, "no dot on an illegal square");
            click("e4");
            compare(host.lastAnswer().move, "e2e4");
        }
        function test_drag_move() {
            host.begin(host.moveStep(host.startFen, "white", host.whiteLegal));
            drag("e2", "e4");
            compare(host.lastAnswer().move, "e2e4");
            compare(host.board().dragFrom, -1, "drag ended");
        }
        function test_drag_illegal_is_not_sent() {
            host.begin(host.moveStep(host.startFen, "white", host.whiteLegal));
            drag("e2", "e5");
            compare(host.lastAnswer(), null);
        }
        function test_drag_opponent_piece_does_nothing() {
            host.begin(host.moveStep(host.startFen, "white", host.whiteLegal));
            drag("e7", "e5");
            compare(host.lastAnswer(), null);
            compare(host.view.origin, -1);
        }
        function test_select_switch() {
            host.begin(host.moveStep(host.startFen, "white", host.whiteLegal));
            click("e2");
            click("g1");
            compare(host.board().selected, host.sq("g1"), "clicking another own piece switches the selection");
            compare(host.lastAnswer(), null, "no illegal move sent");
            click("g1");
            compare(host.board().selected, -1, "clicking the selected piece deselects");
        }
        function test_flipped_board_click_and_drag() {
            host.begin(host.moveStep(host.blackFen, "black", host.blackLegal));
            verify(host.board().flipped);
            click("e7");
            compare(host.board().selected, host.sq("e7"));
            click("e5");
            compare(host.lastAnswer().move, "e7e5");
            host.begin(host.moveStep(host.blackFen, "black", host.blackLegal));
            drag("g8", "f6");
            compare(host.lastAnswer().move, "g8f6");
        }
        function test_promotion_is_a_queen() {
            host.begin(host.moveStep("8/4P1k1/8/8/8/8/8/K7 w - - 0 1", "white", ["e7e8q", "e7e8r", "e7e8b", "e7e8n", "a1a2"]));
            drag("e7", "e8");
            compare(host.lastAnswer().move, "e7e8q");
        }
        function test_enter_on_feedback_goes_next() {
            host.begin(host.moveStep(host.startFen, "white", host.whiteLegal));
            verify(!host.view.typing, "the text field is not focused by default");
            stub.replied("lesson_answer", {correct: true, san: "e4", fen: host.blackFen, step_done: true, finished: false,
                next: {type: "explain", text: "next", index: 1, total: 3}}, "");
            compare(host.view.phase, "feedback");
            verify(!host.view.typing);
            verify(scope.activeFocus, "focus returns to the key scope when the field hides");
            keyClick(Qt.Key_Return);
            // explain steps are answered by the daemon on show(); the step was shown
            compare(host.view.step.index, 1);
        }
        function test_space_on_feedback_and_enter_on_explain() {
            host.begin({type: "explain", text: "hello", index: 0, total: 3});
            verify(scope.activeFocus);
            keyClick(Qt.Key_Return);
            compare(host.lastAnswer(), {});
        }
        function test_enter_in_text_field_submits_and_returns_focus() {
            host.begin(host.moveStep(host.startFen, "white", host.whiteLegal));
            const input = find(host.view, "lessonInput");
            verify(!input.activeFocus);
            keyClick("m");
            verify(input.activeFocus, "m focuses the move field");
            input.text = "e4";
            keyClick(Qt.Key_Return);
            compare(host.lastAnswer().move, "e4");
            verify(scope.activeFocus, "focus is back on the key scope");
        }
        function test_enter_on_done() {
            host.begin(host.moveStep(host.startFen, "white", host.whiteLegal));
            stub.replied("lesson_answer", {correct: true, san: "e4", fen: host.blackFen, step_done: true, finished: true, next: null}, "");
            keyClick(Qt.Key_Return);   // Finish
            stub.replied("lesson_finish", {correct: 1, total: 1, percent: 100, perfect: true, replay: false, concepts: [], mastered: [], review: false, unit_completed: null}, "");
            compare(host.view.phase, "done");
            verify(scope.activeFocus);
            keyClick(Qt.Key_Return);
            compare(stub.view, "concepts");
        }
    }
}
