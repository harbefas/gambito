import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Trophy case: achievements from real Lichess games, ratings and training (ach_status / ach_sync / ach_seen).
// Tiers just reached play an unlock animation once; opening the page marks them as seen. Loaded only while shown.
ColumnLayout {
    id: root
    objectName: "trophyView"
    required property var app
    required property Item focusScope
    anchors.fill: parent
    spacing: 10
    property var ach: null
    property string group: ""
    property bool syncing: false
    readonly property var groups: [["", "All"], ["games", "Games"], ["mates", "Mates"], ["endgames", "Endgames"], ["rating", "Rating"], ["training", "Training"], ["course", "Course"]]
    readonly property var items: ach ? ach.items.filter(i => !group || i.group === group) : []
    readonly property var medalColors: ({bronze: "#c07a3a", silver: "#aab4bd", gold: "#e0b52a", platinum: "#7fc8c8", diamond: "#8fb4ff", master: "#c58fff", legend: "#ff7a7a"})
    readonly property var rarityColors: ({common: app.muted, rare: app.inaccuracyColor, epic: app.mistakeColor, legendary: app.danger})

    function send(cmd, data) { return app.send(cmd, data || {}); }
    function sync() { if (syncing) return; syncing = true; send("ach_sync"); }
    function progress(i) {
        if (i.next === null || i.next === undefined) return 1;
        const prev = i.tier > 0 ? i.tiers[i.tier - 1] : 0;
        return Math.max(0, Math.min(1, (i.value - prev) / Math.max(1, i.next - prev)));
    }
    function when(ms) { return ms ? new Date(ms).toLocaleDateString(Qt.locale(), Locale.ShortFormat) : ""; }

    Connections {
        target: root.app
        function onReplied(cmd, d, error) {
            if (!cmd.startsWith("ach_")) return;
            if (cmd === "ach_sync") root.syncing = false;
            if (error) { root.app.tell(error, true); return; }
            if (cmd !== "ach_seen") root.ach = d;
        }
    }
    // Lets the unlock animations play before the new tiers count as seen.
    Timer { id: seenTimer; interval: 2500; onTriggered: root.send("ach_seen") }
    Component.onCompleted: {
        app.viewKeys = (key, event) => {
            const n = Number(key);
            if (n >= 1 && n <= root.groups.length) { root.group = root.groups[n - 1][0]; return true; }
            if (key === "s") { root.sync(); return true; }
            if (key === "j" || event.key === Qt.Key_Down) { grid.flick(0, -900); return true; }
            if (key === "k" || event.key === Qt.Key_Up) { grid.flick(0, 900); return true; }
            return false;
        };
        send("ach_status"); seenTimer.start();
    }
    Component.onDestruction: if (app.viewKeys) app.viewKeys = null

    PageHeader {
        theme: root.app; title: "Trophy case"
        subtitle: !root.ach ? "Loading…" : root.ach.earned + " of " + root.ach.total + " tiers · " + root.ach.games + " Lichess games scanned" + (root.ach.pending ? " · " + root.ach.pending + " wins waiting for the engine" : "")
            + (root.ach.lichess.status && root.ach.lichess.status !== "ok" ? " · sync: " + root.ach.lichess.status : "")
        primaryLabel: root.syncing ? "Syncing…" : "Sync Lichess"; primaryHint: "s"
        onPrimaryRequested: root.sync()
        onBackRequested: root.app.navigateBack()
    }
    RowLayout {
        spacing: 6
        Repeater {
            model: root.groups
            ActionButton { required property var modelData; required property int index
                theme: root.app; compact: true; kind: root.group === modelData[0] ? "primary" : "normal"; label: modelData[1]; hint: String(index + 1); onClicked: root.group = modelData[0] }
        }
    }
    GridView {
        id: grid
        objectName: "trophyGrid"
        Layout.fillWidth: true; Layout.fillHeight: true; clip: true
        cellWidth: Math.max(240, width / Math.max(1, Math.floor(width / 280))); cellHeight: 132
        model: root.items
        ScrollBar.vertical: ScrollBar {}
        delegate: Item {
            id: cell
            required property var modelData
            readonly property var it: modelData
            readonly property color medal: it.tier > 0 ? (root.medalColors[it.medal] || root.app.accent) : root.app.line
            width: grid.cellWidth; height: grid.cellHeight
            Rectangle {
                id: card
                anchors { fill: parent; margins: 5 }
                radius: 12; color: root.app.panel; border.width: cell.it.new ? 2 : 1; border.color: cell.it.new ? cell.medal : root.app.line
                opacity: cell.it.tier > 0 ? 1 : 0.72
                // Unlock animation for tiers not seen yet.
                SequentialAnimation on scale { running: cell.it.new; NumberAnimation { from: 0.6; to: 1.08; duration: 380; easing.type: Easing.OutBack } NumberAnimation { to: 1.0; duration: 200 } }
                RowLayout {
                    anchors { fill: parent; margins: 11 }
                    spacing: 12
                    Rectangle {
                        Layout.alignment: Qt.AlignTop; width: 46; height: 46; radius: 23
                        color: cell.it.tier > 0 ? Qt.alpha(cell.medal, 0.22) : "transparent"; border.width: 2; border.color: cell.medal
                        Text { anchors.centerIn: parent; text: cell.it.hidden ? "?" : cell.it.tier > 0 ? "🏆" : "🔒"; font.pixelSize: 20; color: root.app.fg }
                        SequentialAnimation on rotation { running: cell.it.new; NumberAnimation { from: -25; to: 25; duration: 160 } NumberAnimation { to: -12; duration: 140 } NumberAnimation { to: 0; duration: 120 } }
                    }
                    ColumnLayout {
                        Layout.fillWidth: true; spacing: 3
                        RowLayout { spacing: 6; Layout.fillWidth: true
                            Text { text: cell.it.name; color: root.app.fg; font { pixelSize: 14; weight: Font.DemiBold } elide: Text.ElideRight; Layout.fillWidth: true }
                            Text { text: cell.it.new ? "NEW" : cell.it.rarity; color: cell.it.new ? cell.medal : (root.rarityColors[cell.it.rarity] || root.app.muted); font { pixelSize: 10; weight: Font.DemiBold } }
                        }
                        Text { text: cell.it.desc; color: root.app.muted; font.pixelSize: 11; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight; Layout.fillWidth: true }
                        Item { Layout.fillHeight: true }
                        Rectangle { Layout.fillWidth: true; height: 6; radius: 3; color: root.app.line; visible: !cell.it.hidden
                            Rectangle { height: parent.height; radius: 3; color: cell.it.next === null ? cell.medal : root.app.accent; width: parent.width * root.progress(cell.it)
                                Behavior on width { NumberAnimation { duration: 700; easing.type: Easing.OutCubic } } } }
                        RowLayout { Layout.fillWidth: true; spacing: 4
                            Repeater { model: cell.it.hidden ? 0 : cell.it.tiers.length
                                Rectangle { required property int index; width: 8; height: 8; radius: 4; color: index < cell.it.tier ? (root.medalColors[["bronze", "silver", "gold", "platinum", "diamond", "master", "legend"][index]] || root.app.accent) : root.app.line } }
                            Text { Layout.fillWidth: true; horizontalAlignment: Text.AlignRight; color: root.app.muted; font.pixelSize: 10; visible: !cell.it.hidden
                                text: (cell.it.next === null ? "Complete · " + cell.it.medal : cell.it.value + " / " + cell.it.next) + (cell.it.tier > 0 ? " · " + root.when(cell.it.unlocked[cell.it.tier - 1]) : "") }
                        }
                    }
                }
            }
        }
    }
}
