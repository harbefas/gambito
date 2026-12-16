import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Book reader (Academy mode 5) for the books of the personal pack: books, chapters, readable text with the diagrams, a bookmark per book (chapter and
// position) and a link from a game chapter to its study chapter ("Logical Chess 01") that opens on the board. Keys come from ConceptsView.handleKey().
Item {
    id: root
    objectName: "bookReader"
    required property var app
    required property Item focusScope
    property string screen: "books"            // books | chapters | read
    property var books: []
    property var book: null
    property var bookmark: null
    property var chapter: null
    property var blocks: []
    property var studies: []                   // chapters of the study notebooks, for the game links
    property int index: 0
    property string restore: ""                // chapter id whose saved position is applied when it loads
    signal openStudy(string id)
    readonly property int chapterIndex: book && chapter ? book.chapters.findIndex(c => c.id === chapter.id) : -1
    readonly property var study: chapter && chapter.game ? studies.find(s => s.title.indexOf("Logical Chess " + String(chapter.game).padStart(2, "0")) >= 0) || null : null

    function load() { app.send("book_list", {}); app.send("study_list", {}); }
    function openBook(id) { app.send("book_get", {book: id}); }
    function openChapter(id) { saveMark(); app.send("book_chapter", {book: book.id, chapter: id}); }
    function openRef(ref) { const [b, c] = ref.split("/"); pending = c; app.send("book_get", {book: b}); }   // from the search
    property string pending: ""
    function saveMark() {
        if (screen !== "read" || !chapter || !book) return;
        const pos = flick.contentHeight > flick.height ? flick.contentY / (flick.contentHeight - flick.height) : 0;
        bookmark = {chapter: chapter.id, pos: pos}; app.send("book_bookmark", {book: book.id, chapter: chapter.id, pos: pos});
    }
    function scrollBy(d) { flick.contentY = Math.max(0, Math.min(Math.max(0, flick.contentHeight - flick.height), flick.contentY + d)); }
    function step(d) { const i = chapterIndex + d; if (book && i >= 0 && i < book.chapters.length) openChapter(book.chapters[i].id); }
    function handleKey(key, event) {
        const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
        if (event.key === Qt.Key_Backspace) {
            if (screen === "read") { saveMark(); screen = "chapters"; index = Math.max(0, chapterIndex); return true; }
            if (screen === "chapters") { screen = "books"; index = 0; return true; }
            return false;
        }
        if (screen === "books") {
            if (key === "j" || event.key === Qt.Key_Down) { index = Math.min(books.length - 1, index + 1); return true; }
            if (key === "k" || event.key === Qt.Key_Up) { index = Math.max(0, index - 1); return true; }
            if (enter && books[index]) { openBook(books[index].id); return true; }
            return false;
        }
        if (screen === "chapters") {
            if (key === "j" || event.key === Qt.Key_Down) { index = Math.min(book.chapters.length - 1, index + 1); chapterList.positionViewAtIndex(index, ListView.Contain); return true; }
            if (key === "k" || event.key === Qt.Key_Up) { index = Math.max(0, index - 1); chapterList.positionViewAtIndex(index, ListView.Contain); return true; }
            if (enter) { restore = book.chapters[index].id; openChapter(restore); return true; }
            if (key === "c" && bookmark) { restore = bookmark.chapter; openChapter(restore); return true; }
            return false;
        }
        if (note.handleKey(key, event)) return true;
        if (key === "j" || event.key === Qt.Key_Down) { scrollBy(70); return true; }
        if (key === "k" || event.key === Qt.Key_Up) { scrollBy(-70); return true; }
        if (key === " " || event.key === Qt.Key_PageDown) { scrollBy(flick.height * 0.9); return true; }
        if (key === "b" || event.key === Qt.Key_PageUp) { scrollBy(-flick.height * 0.9); return true; }
        if (key === "]") { step(1); return true; }
        if (key === "[") { step(-1); return true; }
        if (key === "s" && study) { saveMark(); openStudy(study.id); return true; }
        return false;
    }
    Component.onCompleted: load()
    Component.onDestruction: saveMark()
    Connections {
        target: root.app
        function onReplied(cmd, d, failure) {
            if (!d) return;
            if (cmd === "book_list") root.books = d.books;
            else if (cmd === "study_list") root.studies = d.library.chapters;
            else if (cmd === "book_get") {
                root.book = d.book; root.bookmark = d.bookmark;
                if (root.pending) { const id = root.pending; root.pending = ""; root.restore = ""; root.app.send("book_chapter", {book: d.book.id, chapter: id}); }
                else { root.screen = "chapters"; root.index = Math.max(0, d.book.chapters.findIndex(c => d.bookmark && c.id === d.bookmark.chapter)); }
            }
            else if (cmd === "book_chapter") {
                root.chapter = d.chapter; root.blocks = d.blocks; root.screen = "read"; flick.contentY = 0;
                if (root.bookmark && root.restore === d.chapter.id && root.bookmark.chapter === d.chapter.id) restoreTimer.restart();
                root.restore = "";
            }
        }
    }
    Timer { id: restoreTimer; interval: 250; onTriggered: flick.contentY = root.bookmark.pos * Math.max(0, flick.contentHeight - flick.height) }

    ListView {
        id: bookList
        visible: root.screen === "books" && root.books.length > 0; anchors.fill: parent; clip: true; spacing: 2; model: root.books
        delegate: Rectangle {
            required property var modelData
            required property int index
            width: bookList.width; height: 54; radius: 8; color: index === root.index ? root.app.raised : "transparent"
            Column { anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 12 } spacing: 2
                Text { color: root.app.fg; font { pixelSize: 14; weight: Font.DemiBold } text: modelData.title }
                Text { color: root.app.muted; font.pixelSize: 12; text: modelData.author + " · " + modelData.chapters + " chapters" + (modelData.bookmark ? " · bookmarked" : "") }
            }
            MouseArea { anchors.fill: parent; onClicked: { root.index = index; root.focusScope.forceActiveFocus(); root.openBook(modelData.id); } }
        }
    }
    EmptyState { visible: root.screen === "books" && root.books.length === 0; anchors.centerIn: parent; theme: root.app; title: "No books installed"
        detail: "Books come from the personal pack (<data>/content/books/<id>/book.json). The open course ships none." }
    ColumnLayout {
        visible: root.screen === "chapters" && !!root.book; anchors.fill: parent; spacing: 6
        Text { Layout.fillWidth: true; color: root.app.fg; font { pixelSize: 16; weight: Font.DemiBold } text: root.book ? root.book.title + " · " + root.book.author : "" }
        ListView {
            id: chapterList
            Layout.fillWidth: true; Layout.fillHeight: true; clip: true; spacing: 2; model: root.book ? root.book.chapters : []
            delegate: Rectangle {
                required property var modelData
                required property int index
                width: chapterList.width; height: 32; radius: 6; color: index === root.index ? root.app.raised : "transparent"
                Text { anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 10; rightMargin: 10 } elide: Text.ElideRight; color: root.app.fg; font.pixelSize: 13
                    text: modelData.title + (root.bookmark && root.bookmark.chapter === modelData.id ? "   ▸ last read" : "") }
                MouseArea { anchors.fill: parent; onClicked: { root.index = index; root.focusScope.forceActiveFocus(); root.restore = modelData.id; root.openChapter(modelData.id); } }
            }
        }
        Text { Layout.fillWidth: true; color: root.app.muted; font.pixelSize: 12; text: "j/k move · Enter read · c continue where you stopped · Backspace back" }
    }
    ColumnLayout {
        visible: root.screen === "read" && !!root.chapter; anchors.fill: parent; spacing: 6
        RowLayout { Layout.fillWidth: true
            Text { Layout.fillWidth: true; elide: Text.ElideRight; color: root.app.fg; font { pixelSize: 16; weight: Font.DemiBold } text: root.chapter ? root.chapter.title : "" }
            ActionButton { theme: root.app; compact: true; visible: !!root.study; label: "Study chapter"; hint: "s"; onClicked: { root.saveMark(); root.openStudy(root.study.id); } }
        }
        Flickable {
            id: flick
            objectName: "bookFlick"
            Layout.fillWidth: true; Layout.fillHeight: true; clip: true; contentHeight: col.height; boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { }
            Column {
                id: col
                width: Math.min(flick.width - 14, 700); spacing: 10
                Repeater {
                    model: root.blocks
                    Item {
                        required property var modelData
                        width: col.width; height: modelData.t === "img" ? pic.height : txt.implicitHeight
                        Text { id: txt; visible: modelData.t === "text"; width: parent.width; wrapMode: Text.WordWrap; textFormat: Text.MarkdownText; color: root.app.fg; linkColor: root.app.accent; font.pixelSize: 15; lineHeight: 1.2
                            text: modelData.t === "text" ? modelData.md : ""; onLinkActivated: link => Qt.openUrlExternally(link) }
                        Image { id: pic; visible: modelData.t === "img"; width: Math.min(parent.width, 420); height: implicitWidth > 0 ? width * implicitHeight / implicitWidth : 0
                            source: modelData.t === "img" ? modelData.src : ""; fillMode: Image.PreserveAspectFit; asynchronous: true }
                    }
                }
            }
        }
        NotePanel { id: note; app: root.app; focusScope: root.focusScope; noteKey: root.book && root.chapter ? "book:" + root.book.id + "/" + root.chapter.id : "" }
        Text { Layout.fillWidth: true; color: root.app.muted; font.pixelSize: 12; text: "j/k scroll · Space/b page · ] [ chapter · s study chapter · N note · Backspace chapters" }
    }
}
