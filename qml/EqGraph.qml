import QtQuick
import QtQuick.Controls
import org.pwfx

// Frequency response of an equalizer. The curve is computed in Rust (Backend.eqResponse).
// Drag a band's point to change its frequency and gain, scroll over it to
// change its Q, and double-click empty space to add a band there.
Canvas {
    id: graph

    property var effect: null
    property int selectedBand: -1
    signal bandClicked(int band)
    /// A point was dragged; `done` is true when the mouse is released.
    signal bandDragged(int band, real freq, real gain, bool done)
    signal bandQChanged(int band, real q)
    signal addBandAt(real freq, real gain)

    implicitHeight: 200
    antialiasing: true

    onEffectChanged: requestPaint()
    onSelectedBandChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()

    readonly property real fMin: 20
    readonly property real fMax: 20000
    property var handles: []
    property real leftMargin: 34
    property real range: 12
    // Plot area, from the last paint.
    property real plotTop: 8
    property real plotW: 10
    property real plotH: 10
    // While dragging, the dB scale stays put so the point doesn't jump.
    property bool dragging: false

    function xOf(f, plotW) { return leftMargin + plotW * Math.log(f / fMin) / Math.log(fMax / fMin) }
    function freqAt(x) {
        const t = Math.max(0, Math.min(1, (x - leftMargin) / plotW))
        return fMin * Math.pow(fMax / fMin, t)
    }
    function dbAt(y) { return (plotTop + plotH / 2 - y) / (plotH / 2) * range }
    function hasGain(t) { return t === "peaking" || t === "lowshelf" || t === "highshelf" }
    function round1(v) { return Math.round(v * 10) / 10 }

    function handleAt(x, y) {
        let best = -1, bestDist = 14
        for (let i = 0; i < handles.length; ++i) {
            const h = handles[i]
            if (!h) continue
            const d = Math.hypot(h.x - x, h.y - y)
            if (d < bestDist) { best = i; bestDist = d }
        }
        return best
    }

    function alpha(c, a) { return Qt.rgba(c.r, c.g, c.b, a) }

    MouseArea {
        id: mouseArea
        anchors.fill: parent
        hoverEnabled: true
        preventStealing: true
        cursorShape: band >= 0 || hoverBand >= 0 ? Qt.SizeAllCursor : Qt.CrossCursor

        property int band: -1
        property int hoverBand: -1
        property real startGain: 0
        property real startDb: 0

        function drag(mouse, done) {
            const b = graph.effect.bands[band]
            const f = Math.round(Math.max(graph.fMin, Math.min(graph.fMax, graph.freqAt(mouse.x))))
            const g = graph.hasGain(b.type)
                ? graph.round1(Math.max(-30, Math.min(30, startGain + graph.dbAt(mouse.y) - startDb)))
                : b.gain
            graph.bandDragged(band, f, g, done)
        }

        onPressed: (mouse) => {
            band = graph.handleAt(mouse.x, mouse.y)
            if (band < 0)
                return
            graph.bandClicked(band)
            startGain = graph.effect.bands[band].gain
            startDb = graph.dbAt(mouse.y)
            graph.dragging = true
        }
        onPositionChanged: (mouse) => {
            if (pressed && band >= 0)
                drag(mouse, false)
            else if (!pressed)
                hoverBand = graph.handleAt(mouse.x, mouse.y)
        }
        onReleased: (mouse) => {
            if (band >= 0)
                drag(mouse, true)
            band = -1
            graph.dragging = false
            graph.requestPaint()
        }
        onCanceled: {
            band = -1
            graph.dragging = false
            graph.requestPaint()
        }
        onDoubleClicked: (mouse) => {
            if (graph.handleAt(mouse.x, mouse.y) < 0)
                graph.addBandAt(Math.round(graph.freqAt(mouse.x)),
                                graph.round1(Math.max(-30, Math.min(30, graph.dbAt(mouse.y)))))
        }
        onWheel: (wheel) => {
            let b = graph.handleAt(wheel.x, wheel.y)
            if (b < 0)
                b = graph.selectedBand
            if (b < 0 || !graph.effect || b >= graph.effect.bands.length || wheel.angleDelta.y === 0) {
                wheel.accepted = false
                return
            }
            const q = graph.effect.bands[b].q * Math.pow(1.1, wheel.angleDelta.y / 120)
            graph.bandQChanged(b, Math.round(Math.max(0.05, Math.min(30, q)) * 100) / 100)
        }
    }

    onPaint: {
        const ctx = getContext("2d")
        ctx.reset()
        const pal = graph.palette
        const w = width, h = height
        const bottomMargin = 18, topMargin = 8, rightMargin = 10
        const plotW = Math.max(10, w - leftMargin - rightMargin)
        const plotH = Math.max(10, h - topMargin - bottomMargin)
        graph.plotTop = topMargin
        graph.plotW = plotW
        graph.plotH = plotH

        ctx.fillStyle = pal.base
        ctx.strokeStyle = pal.mid
        ctx.lineWidth = 1
        ctx.beginPath()
        ctx.roundedRect(0.5, 0.5, w - 1, h - 1, 3, 3)
        ctx.fill()
        ctx.stroke()

        if (!effect)
            return

        const samples = Math.max(64, Math.round(plotW))
        const r = JSON.parse(Backend.eqResponse(JSON.stringify({ preamp: effect.preamp, bands: effect.bands }),
                                                selectedBand, samples))
        let peak = 6
        for (const v of r.total) peak = Math.max(peak, Math.abs(v))
        if (!dragging)
            range = Math.min(48, Math.ceil(peak / 6) * 6)
        const yOf = (db) => topMargin + plotH / 2 - Math.max(-range, Math.min(range, db)) / range * plotH / 2

        // Grid and labels
        ctx.font = Math.round(Qt.application.font.pixelSize > 0 ? Qt.application.font.pixelSize * 0.85 : 11) + "px sans-serif"
        ctx.lineWidth = 1
        ctx.fillStyle = alpha(pal.text, 0.6)
        for (const f of [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000]) {
            const x = Math.round(xOf(f, plotW)) + 0.5
            ctx.strokeStyle = alpha(pal.text, 0.12)
            ctx.beginPath(); ctx.moveTo(x, topMargin); ctx.lineTo(x, topMargin + plotH); ctx.stroke()
            const t = f >= 1000 ? (f / 1000) + "k" : String(f)
            const tw = ctx.measureText(t).width
            ctx.fillText(t, Math.min(Math.max(x - tw / 2, leftMargin), leftMargin + plotW - tw), h - 5)
        }
        const step = range > 24 ? 12 : 6
        for (let db = -range; db <= range + 0.01; db += step) {
            const y = Math.round(yOf(db)) + 0.5
            ctx.strokeStyle = alpha(pal.text, db === 0 ? 0.3 : 0.12)
            ctx.beginPath(); ctx.moveTo(leftMargin, y); ctx.lineTo(leftMargin + plotW, y); ctx.stroke()
            const t = String(db)
            ctx.fillText(t, leftMargin - ctx.measureText(t).width - 5, y + 4)
        }

        ctx.save()
        ctx.beginPath()
        ctx.rect(leftMargin, topMargin, plotW, plotH)
        ctx.clip()

        const xAt = (i) => leftMargin + plotW * i / (samples - 1)

        if (r.selected.length) {
            ctx.strokeStyle = alpha(pal.text, 0.45)
            ctx.lineWidth = 1.5
            ctx.setLineDash([4, 3])
            ctx.beginPath()
            for (let i = 0; i < r.selected.length; ++i)
                i ? ctx.lineTo(xAt(i), yOf(r.selected[i])) : ctx.moveTo(xAt(i), yOf(r.selected[i]))
            ctx.stroke()
            ctx.setLineDash([])
        }

        const hl = pal.highlight
        ctx.beginPath()
        for (let i = 0; i < r.total.length; ++i)
            i ? ctx.lineTo(xAt(i), yOf(r.total[i])) : ctx.moveTo(xAt(i), yOf(r.total[i]))
        ctx.lineTo(xAt(samples - 1), yOf(0))
        ctx.lineTo(xAt(0), yOf(0))
        ctx.closePath()
        ctx.fillStyle = alpha(hl, 0.18)
        ctx.fill()

        ctx.beginPath()
        for (let i = 0; i < r.total.length; ++i)
            i ? ctx.lineTo(xAt(i), yOf(r.total[i])) : ctx.moveTo(xAt(i), yOf(r.total[i]))
        ctx.strokeStyle = hl
        ctx.lineWidth = 2
        ctx.stroke()

        const hs = []
        for (let b = 0; b < r.handles.length; ++b) {
            const hd = r.handles[b]
            if (!hd) { hs.push(null); continue }
            const x = xOf(hd.freq, plotW), y = yOf(hd.db)
            hs.push({ x: x, y: y })
            const sel = b === selectedBand
            ctx.beginPath()
            ctx.arc(x, y, sel ? 5 : 4, 0, 2 * Math.PI)
            ctx.fillStyle = sel ? hl : pal.base
            ctx.fill()
            ctx.strokeStyle = hl
            ctx.lineWidth = 1.5
            ctx.stroke()
        }
        handles = hs
        ctx.restore()
    }
}
