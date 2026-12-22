import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes

Item {
    id: root
    required property var app
    property string fen: ""
    property bool flipped: false
    property int selected: -1
    property var targets: []
    property var arrows: []         // [{from: "e2", to: "e4", color: optional (default accent)}]
    property var highlights: []     // square names
    property color highlightColor: app.accent
    property string dragSide: ""    // "white" | "black": that side's pieces can be dragged ("" = none)
    property int dragFrom: -1       // square of the piece being dragged
    signal squareClicked(int square)
    signal dragStarted(int square)
    signal dropped(int from, int to)

    readonly property var board: fen ? app.decodeFen(fen) : []
    readonly property real cell: Math.min(width, height) / 8
    function displaySquare(index) { return flipped ? 63 - index : index; }
    function squareAt(x, y) {
        const c = Math.floor(x / cell), r = Math.floor(y / cell);
        return c < 0 || c > 7 || r < 0 || r > 7 ? -1 : displaySquare(r * 8 + c);
    }
    function squareName(index) { return "abcdefgh"[index % 8] + (8 - Math.floor(index / 8)); }

    Grid {
        id: grid
        anchors.centerIn: parent
        width: root.cell * 8
        height: width
        columns: 8
        Repeater {
            model: 64
            Rectangle {
                required property int index
                readonly property int square: root.displaySquare(index)
                readonly property bool light: (Math.floor(index / 8) + index % 8) % 2 === 0
                readonly property string piece: root.board[square] || ""
                readonly property bool target: root.targets.indexOf(square) >= 0
                width: grid.width / 8; height: width
                readonly property bool lifted: square === root.dragFrom
                color: square === root.selected ? root.app.mix(light ? root.app.squareLight : root.app.squareDark, root.app.selection, 0.55) : light ? root.app.squareLight : root.app.squareDark
                Image {
                    anchors.fill: parent; anchors.margins: parent.width * 0.04
                    visible: !parent.lifted && !!source; source: root.app.pieceUrl(parent.piece)
                    sourceSize { width: width; height: height } smooth: true; mipmap: true
                }
                Text {
                    anchors.centerIn: parent
                    visible: !parent.lifted && !root.app.cosmetics.pieces
                    text: root.app.glyph(parent.piece)
                    color: parent.piece === parent.piece.toUpperCase() ? "#fbf8ee" : "#1f2629"
                    style: Text.Outline
                    styleColor: parent.piece === parent.piece.toUpperCase() ? "#2b3533" : "#55615c"
                    font { family: "DejaVu Sans"; pixelSize: parent.width * 0.8 }
                }
                Rectangle { visible: root.highlights.indexOf(root.squareName(parent.square)) >= 0; anchors.fill: parent; color: root.app.alpha(root.highlightColor, 0.45) }
                Rectangle { visible: parent.target && !parent.piece; anchors.centerIn: parent; width: parent.width * 0.28; height: width; radius: width / 2; color: "#50202820" }
                Rectangle { visible: parent.target && !!parent.piece; anchors.fill: parent; anchors.margins: 2; radius: width / 2; color: "transparent"; border.width: 3; border.color: "#60202820" }
                Text { visible: index % 8 === 0; anchors { left: parent.left; top: parent.top; leftMargin: 3; topMargin: 1 } text: root.squareName(square)[1]; color: light ? root.app.squareDark : root.app.squareLight; font.pixelSize: Math.max(9, parent.width * 0.18) }
                Text { visible: index >= 56; anchors { right: parent.right; bottom: parent.bottom; rightMargin: 3 } text: root.squareName(square)[0]; color: light ? root.app.squareDark : root.app.squareLight; font.pixelSize: Math.max(9, parent.width * 0.18) }
            }
        }
    }
    MouseArea {
        id: mouse
        objectName: "boardMouse"
        anchors.fill: grid
        property int pressedSquare: -1
        property real startX: 0
        property real startY: 0
        function ownPiece(sq) {
            const p = sq >= 0 ? root.board[sq] || "" : "";
            return !!p && root.dragSide !== "" && (p === p.toUpperCase()) === (root.dragSide === "white");
        }
        onPressed: mouse => { pressedSquare = root.squareAt(mouse.x, mouse.y); startX = mouse.x; startY = mouse.y; }
        onPositionChanged: mouse => {
            ghost.x = mouse.x - ghost.width / 2; ghost.y = mouse.y - ghost.height / 2;
            if (root.dragFrom < 0 && pressedSquare >= 0 && ownPiece(pressedSquare) && Math.hypot(mouse.x - startX, mouse.y - startY) > root.cell * 0.12) {
                root.dragFrom = pressedSquare; root.dragStarted(pressedSquare);
            }
        }
        onReleased: mouse => {
            const to = root.squareAt(mouse.x, mouse.y), from = root.dragFrom;
            root.dragFrom = -1;
            if (from >= 0) { if (to >= 0 && to !== from) root.dropped(from, to); }
            else if (pressedSquare >= 0 && to === pressedSquare) root.squareClicked(to);
            pressedSquare = -1;
        }
        onCanceled: { root.dragFrom = -1; pressedSquare = -1; }
    }
    Image {
        parent: grid; z: 10; x: ghost.x; y: ghost.y; width: root.cell; height: root.cell
        visible: root.dragFrom >= 0 && !!source; source: root.dragFrom >= 0 ? root.app.pieceUrl(root.board[root.dragFrom] || "") : ""
        sourceSize { width: width; height: height } smooth: true
    }
    Text {
        id: ghost
        opacity: root.app.cosmetics.pieces ? 0 : 1
        visible: root.dragFrom >= 0
        parent: grid; z: 10; width: root.cell; height: root.cell
        horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
        text: root.dragFrom >= 0 ? root.app.glyph(root.board[root.dragFrom] || "") : ""
        readonly property string piece: root.dragFrom >= 0 ? root.board[root.dragFrom] || "" : ""
        color: piece === piece.toUpperCase() ? "#fbf8ee" : "#1f2629"
        style: Text.Outline
        styleColor: piece === piece.toUpperCase() ? "#2b3533" : "#55615c"
        font { family: "DejaVu Sans"; pixelSize: root.cell * 0.8 }
    }
    Item {
        id: arrowLayer
        anchors.fill: grid
        readonly property real size: width / 8
        function center(sq) {
            let i = (8 - Number(sq[1])) * 8 + sq.charCodeAt(0) - 97;
            if (root.flipped) i = 63 - i;
            return Qt.point((i % 8 + 0.5) * size, (Math.floor(i / 8) + 0.5) * size);
        }
        Repeater {
            model: root.arrows
            Shape {
                required property var modelData
                readonly property point from: arrowLayer.center(modelData.from)
                readonly property point to: arrowLayer.center(modelData.to)
                readonly property real angle: Math.atan2(to.y - from.y, to.x - from.x)
                readonly property real head: arrowLayer.size * 0.42
                readonly property point base: Qt.point(to.x - Math.cos(angle) * head, to.y - Math.sin(angle) * head)
                readonly property color tint: root.app.alpha(modelData.color || root.app.accent, 0.85)
                anchors.fill: parent
                ShapePath {
                    strokeColor: tint; strokeWidth: arrowLayer.size * 0.16; fillColor: "transparent"; capStyle: ShapePath.FlatCap
                    startX: from.x; startY: from.y
                    PathLine { x: base.x; y: base.y }
                }
                ShapePath {
                    strokeWidth: -1; fillColor: tint
                    startX: to.x; startY: to.y
                    PathLine { x: base.x + Math.sin(angle) * head * 0.6; y: base.y - Math.cos(angle) * head * 0.6 }
                    PathLine { x: base.x - Math.sin(angle) * head * 0.6; y: base.y + Math.cos(angle) * head * 0.6 }
                    PathLine { x: to.x; y: to.y }
                }
            }
        }
    }
}
