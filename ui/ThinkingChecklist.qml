import QtQuick
import QtQuick.Layouts

// The five-step thinking process, as a small card. The blunder check (step 5) can be ticked; training views may require it.
Rectangle {
    id: card
    required property var theme
    property bool blunderChecked: false
    property bool mustTick: false
    signal toggled()
    readonly property var steps: [
        ["1", "What did their last move change?", "Checks, captures, threats against me, new ones for me."],
        ["2", "Evaluate", "Material, king safety, piece activity, pawn structure, space."],
        ["3", "Candidates", "Forcing moves first: checks, captures, threats."],
        ["4", "Calculate", "Follow each candidate to a quiet position."],
        ["5", "Blunder check", "What does my move leave hanging?"]
    ]
    implicitHeight: col.implicitHeight + 24
    radius: 10; color: theme.panel; border.width: 1; border.color: theme.line
    ColumnLayout {
        id: col
        anchors { fill: parent; margins: 12 } spacing: 6
        Text { text: "Thinking checklist"; color: card.theme.fg; font { pixelSize: 13; weight: Font.DemiBold } }
        Repeater {
            model: card.steps
            Item {
                id: row
                required property var modelData
                readonly property bool last: modelData[0] === "5"
                Layout.fillWidth: true; implicitHeight: line.implicitHeight
                RowLayout {
                    id: line
                    width: parent.width; spacing: 8
                    Text {
                        text: row.last ? (card.blunderChecked ? "☑" : "☐") : row.modelData[0] + "."
                        color: row.last && card.blunderChecked ? card.theme.winColor : card.theme.muted; font { family: card.theme.mono; pixelSize: 13 }
                        Layout.alignment: Qt.AlignTop
                    }
                    Text {
                        Layout.fillWidth: true; wrapMode: Text.WordWrap; textFormat: Text.PlainText
                        text: row.modelData[1] + (row.last && card.mustTick ? " (required, ctrl+b)" : row.last ? " (ctrl+b)" : "") + "\n" + row.modelData[2]
                        color: card.theme.fg; opacity: 0.85; font.pixelSize: 11
                    }
                }
                MouseArea { anchors.fill: parent; enabled: row.last; cursorShape: Qt.PointingHandCursor; onClicked: card.toggled() }
            }
        }
    }
}
