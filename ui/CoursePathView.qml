import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Trilha: the course as a winding path of lesson nodes, grouped by season (stage) and unit. Used by ConceptsView (mode "path").
// Node states come from the daemon (course_get): locked | available | done | mastered | cracked. Tier lessons are circles (Master: rounded
// squares), checkpoints are diamonds (test-out when their unit is locked). Keys are handled by handleKey(), called from ConceptsView.
Item {
    id: root
    objectName: "pathView"
    required property var app
    required property Item focusScope
    property var course: null
    property var rows: []
    property int index: 0                      // selected node row
    property string seasonSeen: ""             // stage whose unlock screen was dismissed (before the daemon confirms)
    property string notice: ""
    signal start(var request)
    readonly property var node: rows[index] && rows[index].kind === "node" ? rows[index] : null
    readonly property var season: course && course.new_seasons.length && course.new_seasons[0] !== seasonSeen ? course.stages.find(s => s.id === course.new_seasons[0]) : null
    readonly property var tierNames: ({learn: "Learn", practice: "Practice", master: "Master"})
    readonly property real amp: Math.min(90, width / 5)

    function stateColor(s) { return s === "locked" ? app.line : s === "cracked" ? app.danger : s === "mastered" ? app.mistakeColor : s === "done" || s === "available" ? app.accent : app.line; }
    function stateGlyph(n) { return n.state === "locked" ? "–" : n.state === "mastered" ? "★" : n.state === "cracked" ? "!" : n.state === "done" ? "✓" : n.checkpoint ? "⚑" : "▶"; }
    function kindName(n) { return n.checkpoint ? (n.testout ? "Checkpoint (test out)" : "Checkpoint") : tierNames[n.tier] || "Contrast"; }
    // Kind, then mastery dots once mastery counts; until then the best score, so a finished lesson does not look empty.
    function nodeDetail(n) {
        let t = kindName(n);
        if (n.state !== "locked" && !n.checkpoint && n.concepts.length && n.mastery > 0) t += " " + dots(n.mastery);
        else if (n.best) t += " · ✓ " + n.best + "%";
        return t + (n.missed ? " · missed " + n.missed + "× in your games" : "");
    }
    function dots(m) { return "●".repeat(m) + "○".repeat(5 - m); }
    function build() {
        const out = []; let i = 0, prev = null;
        for (const s of course.stages) {
            if (!s.units.length) continue;
            out.push({kind: "stage", stage: s});
            for (const u of s.units) {
                out.push({kind: "unit", unit: u});
                for (const l of u.lessons) {
                    const off = Math.round(Math.sin(i * 0.95) * amp); i++;
                    out.push({kind: "node", stage: s.id, id: l.id, title: l.title, state: l.state, tier: l.tier, checkpoint: l.checkpoint, testout: l.testout, mastery: l.mastery, cracked: l.cracked, concepts: l.concepts, best: l.best, steps: l.steps, missed: l.missed || 0, off: off, prev: prev});
                    prev = off;
                }
            }
            out.push({kind: "boss", stage: s}); prev = null;
        }
        rows = out;
        const cur = course.current ? out.findIndex(r => r.kind === "node" && r.id === course.current.lesson) : -1;
        index = cur >= 0 ? cur : Math.max(0, out.findIndex(r => r.kind === "node"));
        Qt.callLater(() => list.positionViewAtIndex(index, ListView.Center));
    }
    onCourseChanged: if (course) build()
    onAmpChanged: if (course && rows.length) build()
    function move(d) {
        let i = index;
        do { i += d; } while (i >= 0 && i < rows.length && rows[i].kind !== "node");
        if (i >= 0 && i < rows.length) { index = i; list.positionViewAtIndex(index, ListView.Contain); }
    }
    // The open lesson on the concept missed most often in your games (unfixed mistakes).
    function goWeak() {
        let best = -1;
        rows.forEach((r, i) => { if (r.kind === "node" && r.missed && r.state !== "locked" && (best < 0 || r.missed > rows[best].missed)) best = i; });
        if (best < 0) { notice = course && course.weak && course.weak.length ? "The lessons on " + course.weak[0].name + " are still locked." : "No tactic from your games to work on."; return; }
        notice = ""; index = best; list.positionViewAtIndex(best, ListView.Center);
    }
    function goCurrent() { if (course && course.current) { const i = rows.findIndex(r => r.kind === "node" && r.id === course.current.lesson); if (i >= 0) { index = i; list.positionViewAtIndex(i, ListView.Center); } } }
    function enter() {
        const n = node; if (!n) return;
        if (n.state === "locked") { notice = "Locked: finish the lesson before it, or pass the unit's checkpoint (" + course.unlock_percent + "%) to jump ahead."; return; }
        notice = ""; start({lesson: n.id});
    }
    function review() {
        const n = node; if (!n || !n.cracked.length) { notice = "Nothing to review on this node."; return; }
        notice = ""; start({review: n.cracked[0]});
    }
    function dismissSeason() { if (!season) return; seasonSeen = season.id; app.send("course_season_seen", {stage: season.id}); }
    function handleKey(key, event) {
        const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
        if (season) { if (enter || key === " ") { dismissSeason(); return true; } return false; }
        if (key === "j" || event.key === Qt.Key_Down) { move(1); return true; }
        if (key === "k" || event.key === Qt.Key_Up) { move(-1); return true; }
        if (enter) { root.enter(); return true; }
        if (key === "r") { review(); return true; }
        if (key === "c") { goCurrent(); return true; }
        if (key === "w") { goWeak(); return true; }
        return false;
    }

    ListView {
        id: list
        anchors { top: parent.top; left: parent.left; right: parent.right; bottom: footer.top; bottomMargin: 6 }
        clip: true; spacing: 0; model: root.rows
        delegate: Item {
            id: row
            required property var modelData
            required property int index
            readonly property string kind: modelData.kind
            readonly property bool sel: kind === "node" && index === root.index
            width: list.width
            height: kind === "node" ? 68 : kind === "stage" ? 96 : kind === "unit" ? 38 : 64

            // Stage header: the season
            Column {
                visible: row.kind === "stage"; anchors { left: parent.left; right: parent.right; leftMargin: 12; rightMargin: 12; verticalCenter: parent.verticalCenter } spacing: 3
                Text { color: root.app.accent; font { pixelSize: 11; weight: Font.DemiBold; capitalization: Font.AllUppercase } text: row.kind === "stage" ? "Season " + modelData.stage.id + (modelData.stage.unlocked ? "" : " · locked") : "" }
                Text { color: root.app.fg; font { pixelSize: 20; weight: Font.Bold } text: row.kind === "stage" ? modelData.stage.season || modelData.stage.title : "" }
                Text { width: parent.width; wrapMode: Text.WordWrap; maximumLineCount: 3; elide: Text.ElideRight; color: root.app.muted; font.pixelSize: 12; text: row.kind === "stage" ? modelData.stage.title + (modelData.stage.intro ? " — " + modelData.stage.intro : "") : "" }
            }
            // Unit header
            Text {
                visible: row.kind === "unit"; anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
                color: row.kind === "unit" && modelData.unit.unlocked ? root.app.fg : root.app.muted; font { pixelSize: 13; weight: Font.DemiBold }
                text: row.kind === "unit" ? modelData.unit.title + (modelData.unit.complete ? "  ✓ complete" : !modelData.unit.unlocked ? "  · locked, test out with its checkpoint" : "") : ""
            }
            // Node: connector, shape, label
            Rectangle {
                visible: row.kind === "node" && modelData.prev !== null
                readonly property real cx: list.width / 2 + (row.kind === "node" ? modelData.off : 0)
                readonly property real dx: (row.kind === "node" && modelData.prev !== null ? modelData.prev - modelData.off : 0)
                readonly property real dy: -row.height
                readonly property real dist: Math.sqrt(dx * dx + dy * dy)
                readonly property real ang: Math.atan2(dy, dx)
                x: cx + 24 * Math.cos(ang); y: row.height / 2 + 24 * Math.sin(ang) - 1.5
                width: Math.max(0, dist - 48); height: 3; radius: 1.5; transformOrigin: Item.Left; rotation: ang * 180 / Math.PI
                color: row.kind === "node" && modelData.state === "locked" ? root.app.line : root.app.accent; opacity: 0.55
            }
            Rectangle {
                id: shape
                visible: row.kind === "node"
                width: 44; height: 44; x: list.width / 2 + (row.kind === "node" ? modelData.off : 0) - 22; y: (row.height - 44) / 2
                radius: row.kind === "node" && modelData.tier === "master" ? 11 : row.kind === "node" && modelData.checkpoint ? 6 : 22
                rotation: row.kind === "node" && modelData.checkpoint ? 45 : 0
                color: row.kind === "node" ? (modelData.state === "locked" ? root.app.panel : root.stateColor(modelData.state)) : "transparent"
                border.width: row.sel ? 3 : row.kind === "node" && modelData.tier === "practice" ? 2 : 1
                border.color: row.sel ? root.app.fg : row.kind === "node" && modelData.state === "locked" ? root.app.line : root.app.panel
                Text { anchors.centerIn: parent; rotation: shape.rotation ? -45 : 0; color: row.kind === "node" && modelData.state === "locked" ? root.app.muted : root.app.bg; font { pixelSize: 18; weight: Font.Bold } text: row.kind === "node" ? root.stateGlyph(modelData) : "" }
            }
            Column {
                visible: row.kind === "node"; spacing: 1; width: Math.max(60, list.width / 2 - root.amp - 48)
                readonly property bool alignRight: row.kind !== "node" || modelData.off <= 0
                x: alignRight ? list.width / 2 + (row.kind === "node" ? modelData.off : 0) + 34 : list.width / 2 + (row.kind === "node" ? modelData.off : 0) - 34 - width
                anchors.verticalCenter: parent.verticalCenter
                Text { width: parent.width; horizontalAlignment: parent.alignRight ? Text.AlignLeft : Text.AlignRight; elide: Text.ElideRight; color: row.kind === "node" && modelData.state === "locked" ? root.app.muted : root.app.fg; font.pixelSize: 13; text: row.kind === "node" ? modelData.title : "" }
                Text { width: parent.width; horizontalAlignment: parent.alignRight ? Text.AlignLeft : Text.AlignRight; elide: Text.ElideRight; color: row.kind === "node" && modelData.state === "cracked" ? root.app.danger : root.app.muted; font.pixelSize: 11
                    text: row.kind !== "node" ? "" : modelData.state === "cracked" ? "Cracked · review (r)" : root.nodeDetail(modelData) }
            }
            // Stage exam placeholder
            Rectangle {
                visible: row.kind === "boss"; width: 44; height: 44; radius: 22; x: list.width / 2 - 22; y: 10; color: root.app.panel; border.width: 1; border.color: root.app.line; opacity: 0.6
                Text { anchors.centerIn: parent; color: root.app.muted; font.pixelSize: 18; text: "♛" }
            }
            Text { visible: row.kind === "boss"; anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 52 } color: root.app.muted; font.pixelSize: 11; text: "Stage boss · Drills, b" }

            MouseArea { anchors.fill: parent; enabled: row.kind === "node"; onClicked: { root.index = row.index; root.focusScope.forceActiveFocus(); root.enter(); } }
        }
    }
    Text {
        id: footer
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 34; wrapMode: Text.WordWrap; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
        color: root.notice ? root.app.danger : root.app.muted; font.pixelSize: 12
        text: root.notice || (root.node ? root.node.title + " · " + root.kindName(root.node) + " · " + root.node.state + (root.node.best ? " · best " + root.node.best + "%" : "") + "   Enter start · r review · c current" + (root.course && root.course.weak && root.course.weak.length ? " · w your weak spot (" + root.course.weak[0].name + ")" : "") + " · i stage · N note · j/k move" : "")
    }

    // Season unlock screen
    Rectangle {
        visible: !!root.season; anchors.fill: parent; color: root.app.bg; z: 5
        ColumnLayout {
            anchors.centerIn: parent; width: Math.min(parent.width - 32, 460); spacing: 12
            Text { Layout.alignment: Qt.AlignHCenter; color: root.app.accent; font { pixelSize: 13; weight: Font.DemiBold; capitalization: Font.AllUppercase } text: root.season ? "Season " + root.season.id + " unlocked" : "" }
            Text { Layout.alignment: Qt.AlignHCenter; Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; color: root.app.fg; font { pixelSize: 32; weight: Font.Bold } text: root.season ? root.season.season : "" }
            Text { Layout.alignment: Qt.AlignHCenter; color: root.app.muted; font.pixelSize: 13; text: root.season ? root.season.title : "" }
            Text { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; color: root.app.fg; font.pixelSize: 15; lineHeight: 1.2; text: root.season ? root.season.intro : "" }
            ActionButton { Layout.alignment: Qt.AlignHCenter; theme: root.app; kind: "primary"; label: "Begin"; hint: "Enter"; onClicked: { root.focusScope.forceActiveFocus(); root.dismissSeason(); } }
        }
    }
}
