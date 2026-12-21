import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Trophy case: achievements from real Lichess games, ratings and training (ach_status / ach_sync / ach_seen),
// with the daily/weekly quests, gems and chests on top (quest_status / quest_open).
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
    property var quests: null
    property var opened: null              // last chest opened, for the reveal overlay
    readonly property var groups: [["", "All"], ["games", "Games"], ["mates", "Mates"], ["endgames", "Endgames"], ["rating", "Rating"], ["training", "Training"], ["course", "Course"]]
    readonly property var items: ach ? ach.items.filter(i => !group || i.group === group) : []
    readonly property var medalColors: ({bronze: "#c07a3a", silver: "#aab4bd", gold: "#e0b52a", platinum: "#7fc8c8", diamond: "#8fb4ff", master: "#c58fff", legend: "#ff7a7a"})
    readonly property var rarityColors: ({common: app.muted, rare: app.inaccuracyColor, epic: app.mistakeColor, legendary: app.danger})

    function send(cmd, data) { return app.send(cmd, data || {}); }
    function sync() { if (syncing) return; syncing = true; send("ach_sync"); }
    function openChest() { if (quests && quests.chests.length) send("quest_open"); }
    function progress(i) {
        if (i.next === null || i.next === undefined) return 1;
        const prev = i.tier > 0 ? i.tiers[i.tier - 1] : 0;
        return Math.max(0, Math.min(1, (i.value - prev) / Math.max(1, i.next - prev)));
    }
    function when(ms) { return ms ? new Date(ms).toLocaleDateString(Qt.locale(), Locale.ShortFormat) : ""; }

    Connections {
        target: root.app
        function onReplied(cmd, d, error) {
            if (!cmd.startsWith("ach_") && !cmd.startsWith("quest_")) return;
            if (cmd === "ach_sync") root.syncing = false;
            if (error) { root.app.tell(error, true); return; }
            if (cmd === "quest_status") root.quests = d;
            else if (cmd === "quest_open") { root.quests = d.status; root.opened = d; revealTimer.restart(); }
            else if (cmd !== "ach_seen") { root.ach = d; if (cmd === "ach_sync") root.send("quest_status"); }
        }
    }
    // Lets the unlock animations play before the new tiers count as seen.
    Timer { id: seenTimer; interval: 2500; onTriggered: root.send("ach_seen") }
    Timer { id: revealTimer; interval: 2800; onTriggered: root.opened = null }
    Component.onCompleted: {
        app.viewKeys = (key, event) => {
            const n = Number(key);
            if (n >= 1 && n <= root.groups.length) { root.group = root.groups[n - 1][0]; return true; }
            if (key === "s") { root.sync(); return true; }
            if (key === "o") { root.openChest(); return true; }
            if (key === "c") { root.app.view = "collection"; return true; }
            if (key === "j" || event.key === Qt.Key_Down) { grid.flick(0, -900); return true; }
            if (key === "k" || event.key === Qt.Key_Up) { grid.flick(0, 900); return true; }
            return false;
        };
        send("ach_status"); send("quest_status"); seenTimer.start();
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
    // Quests and wallet
    RowLayout {
        objectName: "questStrip"
        Layout.fillWidth: true; spacing: 10; visible: !!root.quests
        Repeater {
            model: root.quests ? [["Daily", root.quests.daily, root.quests.rewards.daily, "common"], ["Weekly", root.quests.weekly, root.quests.rewards.weekly, "rare"]] : []
            Rectangle {
                required property var modelData
                Layout.fillWidth: true; Layout.preferredHeight: 108; radius: 12; color: root.app.panel; border.width: 1; border.color: root.app.line
                ColumnLayout {
                    anchors { fill: parent; margins: 10 } spacing: 4
                    Text { color: root.app.fg; font { pixelSize: 13; weight: Font.DemiBold } Layout.fillWidth: true; elide: Text.ElideRight
                        text: modelData[0] + " quests · " + modelData[2] + " 💎 each" + (modelData[1].chest_given ? " · chest earned" : " · all for a " + modelData[3] + " chest") }
                    Repeater {
                        model: modelData[1].quests
                        RowLayout {
                            required property var modelData
                            Layout.fillWidth: true; spacing: 8
                            Text { text: modelData.done ? "✔" : "○"; color: modelData.done ? root.app.winColor : root.app.muted; font.pixelSize: 12 }
                            Text { text: modelData.title; color: modelData.done ? root.app.muted : root.app.fg; font.pixelSize: 12; Layout.fillWidth: true; elide: Text.ElideRight }
                            Rectangle { Layout.preferredWidth: 70; height: 5; radius: 2.5; color: root.app.line
                                Rectangle { height: parent.height; radius: 2.5; color: modelData.done ? root.app.winColor : root.app.accent; width: parent.width * Math.min(1, modelData.progress / Math.max(1, modelData.target))
                                    Behavior on width { NumberAnimation { duration: 600; easing.type: Easing.OutCubic } } } }
                            Text { text: modelData.progress + "/" + modelData.target; color: root.app.muted; font.pixelSize: 10; Layout.preferredWidth: 44; horizontalAlignment: Text.AlignRight }
                        }
                    }
                    Item { Layout.fillHeight: true }
                }
            }
        }
        Rectangle {
            Layout.preferredWidth: 170; Layout.preferredHeight: 108; radius: 12; color: root.app.panel; border.width: 1; border.color: root.app.line
            ColumnLayout {
                anchors { fill: parent; margins: 10 } spacing: 6
                Text { color: root.app.fg; font { pixelSize: 22; weight: Font.DemiBold } text: "💎 " + (root.quests ? root.quests.gems : 0) }
                Text { color: root.app.muted; font.pixelSize: 11; text: root.quests && root.quests.chests.length ? "🎁 " + root.quests.chests.length + " chest" + (root.quests.chests.length > 1 ? "s" : "") + " to open" : "No chests yet" }
                RowLayout { spacing: 6
                    ActionButton { theme: root.app; compact: true; kind: "primary"; visible: !!root.quests && root.quests.chests.length > 0; label: "Open"; hint: "o"; onClicked: root.openChest() }
                    ActionButton { theme: root.app; compact: true; label: "Shop"; hint: "c"; onClicked: root.app.view = "collection" } }
            }
        }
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
    // Chest reveal
    Rectangle {
        parent: root.parent; z: 10; visible: !!root.opened
        anchors.centerIn: parent; width: 320; height: 170; radius: 16; color: root.app.raised; border.width: 2; border.color: root.app.accent
        scale: visible ? 1 : 0.5; Behavior on scale { NumberAnimation { duration: 320; easing.type: Easing.OutBack } }
        Column {
            anchors.centerIn: parent; spacing: 6
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: "🎁"; font.pixelSize: 40 }
            Text { anchors.horizontalCenter: parent.horizontalCenter; color: root.app.fg; font { pixelSize: 18; weight: Font.DemiBold }
                text: root.opened ? root.opened.kind.charAt(0).toUpperCase() + root.opened.kind.slice(1) + " chest · +" + root.opened.gems + " 💎" : "" }
            Text { anchors.horizontalCenter: parent.horizontalCenter; color: root.app.accent; font { pixelSize: 13; weight: Font.DemiBold } visible: !!root.opened && !!root.opened.item
                text: root.opened && root.opened.item ? "✨ New " + root.opened.item.kind + ": " + root.opened.item.name : "" }
            Text { anchors.horizontalCenter: parent.horizontalCenter; color: root.app.muted; font.pixelSize: 11; text: root.opened ? root.opened.from : "" }
        }
    }
}
