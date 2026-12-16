import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Timeline of world champions and schools (Academy mode 6): eras left to right, each with its champions and famous games. A game with its moves
// in the content opens on the board. Keys come from ConceptsView.handleKey().
Item {
    id: root
    objectName: "timelineView"
    required property var app
    required property Item focusScope
    property var eras: []
    property int era: 0
    property int game: 0
    property bool onBoard: false
    property int ply: 0
    signal openStage(string id)
    readonly property var cur: eras[era] || null
    readonly property var g: cur && cur.games[game] ? cur.games[game] : null
    readonly property bool playable: !!g && g.moves.length > 0

    function load() { app.send("ref_timeline", {}); }
    function selectEra(i) { if (!eras.length) return; era = Math.max(0, Math.min(eras.length - 1, i)); game = 0; eraList.positionViewAtIndex(era, ListView.Contain); }
    function focusEra(id) { const i = eras.findIndex(e => e.stage === id); if (i >= 0) selectEra(i); }
    function handleKey(key, event) {
        const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
        if (event.key === Qt.Key_Backspace) { if (onBoard) { onBoard = false; return true; } return false; }
        if (onBoard) {
            if (event.key === Qt.Key_Right || key === "l") { ply = Math.min(g.moves.length, ply + 1); return true; }
            if (event.key === Qt.Key_Left || key === "h") { ply = Math.max(0, ply - 1); return true; }
            return false;
        }
        if (event.key === Qt.Key_Right || key === "l") { selectEra(era + 1); return true; }
        if (event.key === Qt.Key_Left || key === "h") { selectEra(era - 1); return true; }
        if (key === "j" || event.key === Qt.Key_Down) { if (cur) game = Math.min(cur.games.length - 1, game + 1); return true; }
        if (key === "k" || event.key === Qt.Key_Up) { game = Math.max(0, game - 1); return true; }
        if (enter && playable) { ply = 0; onBoard = true; return true; }
        if (key === "s" && cur) { openStage(cur.stage); return true; }
        return false;
    }
    Component.onCompleted: load()
    Connections { target: root.app; function onReplied(cmd, d, failure) { if (cmd === "ref_timeline" && d) { root.eras = d.eras; root.selectEra(0); } } }

    ColumnLayout {
        visible: !root.onBoard; anchors.fill: parent; spacing: 8
        ListView {
            id: eraList
            Layout.fillWidth: true; Layout.preferredHeight: 84; orientation: ListView.Horizontal; spacing: 8; clip: true; model: root.eras
            delegate: Rectangle {
                required property var modelData
                required property int index
                width: 170; height: 80; radius: 10; color: index === root.era ? root.app.raised : root.app.panel
                border.width: index === root.era ? 2 : 1; border.color: index === root.era ? root.app.accent : root.app.line
                Column { anchors { fill: parent; margins: 8 } spacing: 2
                    Text { width: parent.width; elide: Text.ElideRight; color: root.app.fg; font { pixelSize: 13; weight: Font.DemiBold } text: modelData.name }
                    Text { color: root.app.accent; font.pixelSize: 12; text: modelData.years }
                    Text { width: parent.width; elide: Text.ElideRight; color: root.app.muted; font.pixelSize: 11; text: modelData.champions.map(c => c.name.split(" ").pop()).join(" · ") }
                }
                MouseArea { anchors.fill: parent; onClicked: { root.focusScope.forceActiveFocus(); root.selectEra(index); } }
            }
        }
        Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.fg; font.pixelSize: 13; text: root.cur ? root.cur.summary : "" }
        Text { Layout.fillWidth: true; color: root.app.muted; font { pixelSize: 12; weight: Font.DemiBold } text: root.cur ? "World champions" : "" }
        Repeater { model: root.cur ? root.cur.champions : []
            Text { required property var modelData; Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.fg; font.pixelSize: 13; text: "• " + modelData.name + " — " + modelData.years } }
        Text { Layout.fillWidth: true; color: root.app.muted; font { pixelSize: 12; weight: Font.DemiBold } text: root.cur ? "Famous games (j/k, Enter opens on the board)" : "" }
        Repeater { model: root.cur ? root.cur.games : []
            Rectangle {
                required property var modelData
                required property int index
                Layout.fillWidth: true; height: 30; radius: 6; color: index === root.game ? root.app.raised : "transparent"
                Text { anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 8; rightMargin: 8 } elide: Text.ElideRight; color: root.app.fg; font.pixelSize: 13
                    text: modelData.year + " · " + modelData.title + " · " + modelData.white + " – " + modelData.black + " · " + modelData.event + (modelData.moves.length ? "  ▶" : "  (moves not included)") }
                MouseArea { anchors.fill: parent; onClicked: { root.focusScope.forceActiveFocus(); root.game = index; if (modelData.moves.length) { root.ply = 0; root.onBoard = true; } } }
            }
        }
        Item { Layout.fillHeight: true }
        Text { Layout.fillWidth: true; color: root.app.muted; font.pixelSize: 12; text: "h/l era · j/k game · Enter board · s the season's stage screen" }
    }
    RowLayout {
        visible: root.onBoard && !!root.g; anchors.fill: parent; spacing: 18
        StudyBoard { Layout.fillWidth: true; Layout.fillHeight: true; Layout.minimumWidth: 220; app: root.app; fen: root.g && root.g.fens.length ? root.g.fens[root.ply] : "" }
        ColumnLayout { Layout.preferredWidth: 360; Layout.maximumWidth: 360; Layout.fillHeight: true; spacing: 8
            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.fg; font { pixelSize: 15; weight: Font.DemiBold } text: root.g ? root.g.title : "" }
            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.muted; font.pixelSize: 12; text: root.g ? root.g.white + " – " + root.g.black + ", " + root.g.event + ", " + root.g.year : "" }
            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: root.app.muted; font { family: root.app.mono; pixelSize: 12 }
                text: root.g ? root.g.moves.map((m, i) => (i % 2 === 0 ? (i / 2 + 1) + ". " : "") + (i === root.ply - 1 ? "[" + m + "]" : m)).join(" ") : "" }
            RowLayout { spacing: 6
                ActionButton { theme: root.app; compact: true; label: "◀"; hint: "h"; onClicked: root.handleKey("h", {key: Qt.Key_H}) }
                ActionButton { theme: root.app; compact: true; label: "▶"; hint: "l"; onClicked: root.handleKey("l", {key: Qt.Key_L}) }
            }
            Text { Layout.fillWidth: true; color: root.app.muted; font.pixelSize: 12; text: "Backspace returns to the timeline" }
            Item { Layout.fillHeight: true }
        }
    }
    Text { visible: !root.eras.length; anchors.centerIn: parent; color: root.app.muted; text: "No timeline in the course content." }
}
