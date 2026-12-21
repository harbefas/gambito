import QtQuick
import QtTest
import "../../ui"

// Reference screens driven with a stub app (daemon replies are fed by hand): stages and exam, book reader, timeline, search, notes.
Item {
    id: host
    width: 1000; height: 640
    QtObject {
        id: stub
        signal replied(string cmd, var data, string error)
        property string view: "concepts"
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
    FocusScope { id: scope; anchors.fill: parent; focus: true }
    Item { id: holder; width: 1000; height: 640 }
    Component { id: stagesC; StageView { app: stub; focusScope: scope } }
    Component { id: booksC; BookReader { app: stub; focusScope: scope } }
    Component { id: timelineC; TimelineView { app: stub; focusScope: scope } }
    Component { id: searchC; SearchPanel { app: stub; focusScope: scope; visible: false } }
    Component { id: noteC; NotePanel { app: stub; focusScope: scope; noteKey: "concept:garfo" } }

    TestCase {
        name: "Reference"
        when: windowShown
        property var view: null
        function make(comp) { stub.sent = []; if (view) view.destroy(); view = comp.createObject(holder, {width: 1000, height: 640}); return view; }
        function cmds() { return stub.sent.map(x => x.cmd); }
        function last(cmd) { const a = stub.sent.filter(x => x.cmd === cmd); return a.length ? a[a.length - 1].data : null; }
        function key(v, k, code) { return v.handleKey(k, {key: code || 0}); }
        function cleanup() { if (view) { view.destroy(); view = null; } }

        function test_stage_screen_and_exam() {
            const v = make(stagesC);
            compare(cmds()[0], "ref_list");
            stub.replied("ref_list", {stages: [{id: "1", title: "Etapa 1", season: "Era", rating: "800 → 1200", focus: "f", units: 3, exam_total: 2}], about: true}, "");
            compare(v.stages.length, 1);
            v.index = 1; key(v, "", Qt.Key_Return);
            compare(last("ref_stage").stage, "1");
            stub.replied("ref_stage", {stage: {id: "1", title: "Etapa 1", season: "Era", rating: "800 → 1200", focus: "f", goals: ["g1"], topics: ["Princípios"], concepts: [{id: "garfo", name: "Garfo", mastery: 2}],
                books: [{title: "T", author: "A", notes: "n", calibre: ""}], exam_done: 1,
                exam: [{id: "e1", text: "auto item", auto: true, ok: true, detail: "tactics 80%", checked: false, done: true}, {id: "e4", text: "manual item", auto: false, ok: null, detail: "", checked: false, done: false}]}}, "");
            compare(v.screen, "stage");
            compare(v.rows.filter(r => r.kind === "exam").length, 2);
            compare(v.rows[v.index].kind, "concept", "selection starts on the first selectable row");
            key(v, "j"); compare(v.rows[v.index].kind, "exam");
            key(v, "x"); verify(cmds().indexOf("ref_exam_set") < 0, "an auto item with data cannot be ticked by hand");
            key(v, "j"); key(v, "x");
            compare(last("ref_exam_set").item, "e4");
            compare(last("ref_exam_set").checked, true);
            key(v, "k"); key(v, "k");
            let opened = ""; v.openConcept.connect(id => opened = id);
            key(v, "", Qt.Key_Return); compare(opened, "garfo");
            verify(key(v, "", Qt.Key_Backspace)); compare(v.screen, "list");
            verify(!key(v, "", Qt.Key_Backspace), "Backspace on the list leaves the Academy");
            v.index = 0; key(v, "", Qt.Key_Return); compare(cmds().indexOf("ref_about") >= 0, true);
            stub.replied("ref_about", {about: [{title: "Honestidade", text: "texto"}]}, ""); compare(v.about.length, 1);
        }
        function test_book_reader_chapter_study_link_and_bookmark() {
            const v = make(booksC);
            stub.replied("book_list", {books: [{id: "lc", title: "Logical Chess", author: "Chernev", chapters: 2, bookmark: null}]}, "");
            stub.replied("study_list", {library: {chapters: [{id: "st1", title: "Logical Chess 01"}]}}, "");
            key(v, "", Qt.Key_Return); compare(last("book_get").book, "lc");
            stub.replied("book_get", {book: {id: "lc", title: "Logical Chess", author: "Chernev", chapters: [{id: "01", title: "Game 1 — A", game: 1}, {id: "02", title: "Game 2 — B", game: 2}]}, bookmark: {chapter: "01", pos: 0.5}}, "");
            compare(v.screen, "chapters");
            key(v, "", Qt.Key_Return); compare(last("book_chapter").chapter, "01");
            stub.replied("book_chapter", {book: "lc", chapter: {id: "01", title: "Game 1 — A", game: 1}, blocks: [{t: "text", md: "**1 e4** is [good](https://lichess.org)"}, {t: "img", src: "file:///nonexistent.jpg"}, {t: "text", md: "more"}]}, "");
            compare(v.screen, "read");
            compare(v.study.id, "st1", "game 1 links to the study chapter Logical Chess 01");
            let opened = ""; v.openStudy.connect(id => opened = id);
            key(v, "s"); compare(opened, "st1");
            key(v, "]"); compare(last("book_chapter").chapter, "02");
            verify(last("book_bookmark") !== null && last("book_bookmark").chapter === "01", "leaving a chapter saves the bookmark");
            stub.replied("book_chapter", {book: "lc", chapter: {id: "02", title: "Game 2 — B", game: 2}, blocks: [{t: "text", md: "x"}]}, "");
            compare(v.study, null, "no study chapter for game 2");
        }
        function test_timeline_opens_a_game_on_the_board() {
            const v = make(timelineC);
            const fens = ["rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"];
            stub.replied("ref_timeline", {eras: [{id: "r", name: "Romântica", years: "x", stage: "1", summary: "s", champions: [{name: "A B", years: "1"}],
                games: [{id: "g0", title: "no moves", white: "W", black: "B", year: 1851, event: "E", moves: [], fens: []}, {id: "g1", title: "with moves", white: "W", black: "B", year: 1852, event: "E", moves: ["e4"], fens: fens}]},
                {id: "s", name: "Steinitz", years: "y", stage: "2", summary: "s", champions: [], games: []}]}, "");
            key(v, "", Qt.Key_Return); compare(v.onBoard, false, "a game without moves does not open");
            key(v, "j"); key(v, "", Qt.Key_Return); compare(v.onBoard, true);
            key(v, "l"); compare(v.ply, 1);
            key(v, "", Qt.Key_Backspace); compare(v.onBoard, false);
            key(v, "l"); compare(v.era, 1);
            let stage = ""; v.openStage.connect(id => stage = id);
            key(v, "s"); compare(stage, "2");
        }
        function test_search_panel_choose() {
            const v = make(searchC);
            let got = "";
            v.chosen.connect((k, id) => got = k + ":" + id);
            v.open(); verify(v.visible);
            stub.replied("search_all", {results: [{kind: "concept", id: "garfo", title: "Garfo", snippet: "s"}, {kind: "book", id: "lc/01", title: "T", snippet: ""}]}, "");
            compare(v.results.length, 2);
            v.index = 1; v.choose();
            compare(got, "book:lc/01"); verify(!v.visible);
        }
        function test_note_panel_edit_and_save() {
            const v = make(noteC);
            compare(last("note_get").key, "concept:garfo");
            stub.replied("note_get", {key: "concept:garfo", text: "old"}, ""); compare(v.body, "old");
            verify(v.handleKey("N", {})); verify(v.editing);
            v.save(); compare(last("note_set").text, "old"); compare(v.editing, false);
        }
    }
}
