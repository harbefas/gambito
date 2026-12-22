import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Shop and collection: piece sets, board themes and titles bought with gems, dropped by chests or earned by achievements
// (quest_status / quest_buy / quest_equip). Cosmetics only. Loaded only while shown.
ColumnLayout {
    id: root
    objectName: "collectionView"
    required property var app
    required property Item focusScope
    anchors.fill: parent
    spacing: 10
    property var quests: null
    property string tab: "shop"
    readonly property var tabs: [["shop", "Shop"], ["pieces", "Pieces"], ["board", "Boards"], ["title", "Titles"]]
    readonly property var items: !quests ? [] : tab === "shop" ? quests.shop.map(id => quests.items.find(i => i.id === id)) : quests.items.filter(i => i.kind === tab)
    readonly property var rarityColors: ({common: app.muted, rare: app.inaccuracyColor, epic: app.mistakeColor, legendary: app.danger})

    function send(cmd, data) { return app.send(cmd, data || {}); }
    Connections {
        target: root.app
        function onReplied(cmd, d, error) {
            if (!cmd.startsWith("quest_")) return;
            if (error) { root.app.tell(error, true); return; }
            if (d && d.items) root.quests = d;
            if (cmd === "quest_buy") root.app.tell("Added to your collection.", false);
        }
    }
    Component.onCompleted: {
        app.viewKeys = (key, event) => {
            const n = Number(key);
            if (n >= 1 && n <= root.tabs.length) { root.tab = root.tabs[n - 1][0]; return true; }
            if (key === "j" || event.key === Qt.Key_Down) { grid.flick(0, -900); return true; }
            if (key === "k" || event.key === Qt.Key_Up) { grid.flick(0, 900); return true; }
            return false;
        };
        send("quest_status");
    }
    Component.onDestruction: if (app.viewKeys) app.viewKeys = null

    PageHeader {
        theme: root.app; title: "Shop & collection"
        subtitle: !root.quests ? "Loading…" : "💎 " + root.quests.gems + " · " + root.quests.items.filter(i => i.owned).length + " of " + root.quests.items.length + " owned · the shop changes every day"
        onBackRequested: root.app.navigateBack()
    }
    RowLayout {
        spacing: 6
        Repeater {
            model: root.tabs
            ActionButton { required property var modelData; required property int index
                theme: root.app; compact: true; kind: root.tab === modelData[0] ? "primary" : "normal"; label: modelData[1]; hint: String(index + 1); onClicked: root.tab = modelData[0] }
        }
    }
    Text { visible: root.tab === "shop" && root.items.length === 0 && !!root.quests; color: root.app.muted; text: "You own everything the shop sells. Chests still drop the rest." }
    GridView {
        id: grid
        objectName: "collectionGrid"
        Layout.fillWidth: true; Layout.fillHeight: true; clip: true
        cellWidth: Math.max(230, width / Math.max(1, Math.floor(width / 260))); cellHeight: 176
        model: root.items
        ScrollBar.vertical: ScrollBar {}
        delegate: Item {
            id: cell
            required property var modelData
            readonly property var it: modelData
            width: grid.cellWidth; height: grid.cellHeight
            Rectangle {
                anchors { fill: parent; margins: 5 }
                radius: 12; color: root.app.panel; border.width: cell.it.equipped ? 2 : 1; border.color: cell.it.equipped ? root.app.accent : root.app.line
                ColumnLayout {
                    anchors { fill: parent; margins: 11 } spacing: 6
                    // Preview
                    Item {
                        Layout.fillWidth: true; Layout.preferredHeight: 68
                        Row {
                            anchors.centerIn: parent; spacing: 0; visible: cell.it.kind === "pieces"
                            Repeater {
                                model: ["K", "Q", "N", "p", "b"]
                                // Previewed on board squares, so both colours stay readable on the dark card.
                                Rectangle {
                                    required property string modelData; required property int index
                                    width: 46; height: 46; color: index % 2 ? root.app.squareDark : root.app.squareLight
                                    Image { anchors.fill: parent; visible: cell.it.set !== "glyph"; sourceSize { width: 46; height: 46 } smooth: true
                                        source: cell.it.kind === "pieces" && cell.it.set !== "glyph" ? Qt.resolvedUrl("pieces/" + cell.it.set + "/" + (modelData === modelData.toUpperCase() ? "w" : "b") + modelData.toUpperCase() + ".svg") : "" }
                                    Text { anchors.centerIn: parent; visible: cell.it.set === "glyph"; text: root.app.glyph(modelData); style: Text.Outline; font { family: "DejaVu Sans"; pixelSize: 38 }
                                        color: modelData === modelData.toUpperCase() ? "#fbf8ee" : "#1f2629"; styleColor: modelData === modelData.toUpperCase() ? "#2b3533" : "#55615c" }
                                }
                            }
                        }
                        Grid {
                            anchors.centerIn: parent; columns: 4; visible: cell.it.kind === "board"
                            Repeater {
                                model: 8
                                Rectangle {
                                    required property int index
                                    readonly property var cols: cell.it.colors ? cell.it.colors.split(",") : [root.app.squareLight, root.app.squareDark]
                                    width: 32; height: 32; color: (Math.floor(index / 4) + index % 4) % 2 === 0 ? cols[0] : cols[1]
                                }
                            }
                        }
                        Text { anchors.centerIn: parent; visible: cell.it.kind === "title"; color: root.app.fg; font { pixelSize: 20; weight: Font.DemiBold; italic: true }
                            text: cell.it.id === "title-none" ? "—" : "“" + cell.it.name + "”" }
                    }
                    RowLayout { Layout.fillWidth: true; spacing: 6
                        Text { text: cell.it.name; color: root.app.fg; font { pixelSize: 14; weight: Font.DemiBold } elide: Text.ElideRight; Layout.fillWidth: true }
                        Text { text: cell.it.rarity; color: root.rarityColors[cell.it.rarity] || root.app.muted; font { pixelSize: 10; weight: Font.DemiBold } }
                    }
                    RowLayout { Layout.fillWidth: true; spacing: 6
                        Text { Layout.fillWidth: true; color: root.app.muted; font.pixelSize: 11; elide: Text.ElideRight
                            text: cell.it.equipped ? "Equipped" : cell.it.owned ? "In your collection" : cell.it.in_shop ? "💎 " + cell.it.price : cell.it.how }
                        ActionButton { theme: root.app; compact: true; visible: cell.it.owned && !cell.it.equipped; label: "Equip"; onClicked: root.send("quest_equip", {id: cell.it.id}) }
                        ActionButton { theme: root.app; compact: true; kind: "primary"; visible: !cell.it.owned && cell.it.in_shop; enabled: !!root.quests && root.quests.gems >= cell.it.price
                            label: "Buy"; onClicked: root.send("quest_buy", {id: cell.it.id}) }
                    }
                }
            }
        }
    }
}
