// Pip's app icon: hyoshigi, the two wooden clappers struck to mark time in Japan, printed in one ink on washi paper.
// Same paper, ink and texture as the Cassini and Second Brain icons, so the three belong together.
//
// Colours are traditional Japanese colours (dentō-shoku) as catalogued by nipponcolors.com.
// The random numbers are seeded, so every render is identical.
//
// Usage: swift scripts/icon-pip.swift <out-dir> [name …]   (no names: all variants)
import AppKit
import CoreGraphics

struct Variant { let name: String; let tile: UInt32; let ink: UInt32; let note: String }
let variants: [Variant] = [
    Variant(name: "1-bengara-shironeri", tile: 0xFCFAF2, ink: 0x9A5034, note: "Bengara (red iron oxide) on Shironeri (silk-white)"),
    Variant(name: "2-syojyohi-shironeri", tile: 0xFCFAF2, ink: 0xE83015, note: "Syojyohi (hanko vermilion) on Shironeri"),
    Variant(name: "3-kuchiba-shironeri", tile: 0xFCFAF2, ink: 0xE2943B, note: "Kuchiba (fallen leaves) on Shironeri"),
    Variant(name: "4-uguisu-shironeri", tile: 0xFCFAF2, ink: 0x6C6A2D, note: "Uguisu (bush warbler) on Shironeri"),
    Variant(name: "5-sumi-kinari", tile: 0xFBFAF5, ink: 0x1C1C1C, note: "Sumi (ink) on Kinari (unbleached paper)"),
    Variant(name: "6-kakishibu-torinoko", tile: 0xDAC9A6, ink: 0xA35E47, note: "Kakishibu (persimmon tannin) on Torinoko (eggshell)"),
    Variant(name: "7-shironeri-bengara", tile: 0x9A5034, ink: 0xFCFAF2, note: "Shironeri on Bengara"),
    Variant(name: "8-kuchiba-kon", tile: 0x0F2540, ink: 0xE2943B, note: "Kuchiba on Kon (navy)"),
]

let args = Array(CommandLine.arguments.dropFirst())
let outDir = args.first ?? "."
let wanted = Set(args.dropFirst())

let size: CGFloat = 1024
let body = CGRect(x: 100, y: 100, width: 824, height: 824)
let radius: CGFloat = 185

func rgb(_ hex: UInt32, _ a: CGFloat = 1) -> CGColor {
    CGColor(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: a)
}
/// Slightly darker/lighter version of a colour, for the tile's faint vertical gradient.
func shade(_ hex: UInt32, _ f: CGFloat) -> CGColor {
    let r = CGFloat((hex >> 16) & 0xFF) / 255, g = CGFloat((hex >> 8) & 0xFF) / 255, b = CGFloat(hex & 0xFF) / 255
    return CGColor(srgbRed: min(1, r * f), green: min(1, g * f), blue: min(1, b * f), alpha: 1)
}
func luminance(_ hex: UInt32) -> CGFloat {
    0.2126 * CGFloat((hex >> 16) & 0xFF) / 255 + 0.7152 * CGFloat((hex >> 8) & 0xFF) / 255 + 0.0722 * CGFloat(hex & 0xFF) / 255
}

/// Deterministic random numbers (xorshift), so the texture is the same on every build.
struct RNG { var s: UInt64; mutating func next() -> CGFloat { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return CGFloat(s % 1_000_000) / 1_000_000 } }

/// A closed outline with softened corners and edges that wander a few pixels, like a hand-cut stamp.
func handCut(_ corners: [CGPoint], rng: inout RNG) -> CGPath {
    var points: [CGPoint] = []
    for i in corners.indices {
        let a = corners[i], b = corners[(i + 1) % corners.count]
        let steps = max(1, Int(hypot(b.x - a.x, b.y - a.y) / 5))
        for k in 0..<steps {
            let f = CGFloat(k) / CGFloat(steps)
            points.append(CGPoint(x: a.x + (b.x - a.x) * f, y: a.y + (b.y - a.y) * f))
        }
    }
    let n = points.count
    for _ in 0..<3 {
        let old = points
        for i in 0..<n {
            let p = old[(i + n - 1) % n], q = old[(i + 1) % n]
            points[i] = CGPoint(x: (p.x + 2 * old[i].x + q.x) / 4, y: (p.y + 2 * old[i].y + q.y) / 4)
        }
    }
    let waves: [(count: CGFloat, height: CGFloat, phase: CGFloat)] =
        [(2, 2.4), (3, 1.92), (5, 1.08), (9, 0.432)].map { ($0.0, $0.1, rng.next() * 2 * .pi) }
    let path = CGMutablePath()
    path.addLines(between: (0..<n).map { i in
        let a = points[(i + n - 1) % n], b = points[(i + 1) % n], length = max(0.01, hypot(b.x - a.x, b.y - a.y))
        let t = CGFloat(i) / CGFloat(n) * 2 * .pi
        let offset = waves.reduce(0) { $0 + sin($1.count * t + $1.phase) * $1.height }
        return CGPoint(x: points[i].x - (b.y - a.y) / length * offset, y: points[i].y + (b.x - a.x) / length * offset)
    })
    path.closeSubpath()
    return path
}

/// One wooden stick, tilted around its middle, with each corner nudged a little.
func stick(_ middle: CGPoint, width: CGFloat, height: CGFloat, degrees: CGFloat, rng: inout RNG) -> CGPath {
    let a = degrees * .pi / 180
    let corners = [(-width / 2, -height / 2), (width / 2, -height / 2), (width / 2, height / 2), (-width / 2, height / 2)].map { x, y in
        let u = x + (rng.next() - 0.5) * 14, v = y + (rng.next() - 0.5) * 14
        return CGPoint(x: middle.x + u * cos(a) - v * sin(a), y: middle.y + u * sin(a) + v * cos(a))
    }
    return handCut(corners, rng: &rng)
}

func clappers(_ c: CGPoint, rng: inout RNG) -> CGPath {
    let left = stick(CGPoint(x: c.x - 122, y: c.y - 22), width: 146, height: 520, degrees: 12, rng: &rng)
    let right = stick(CGPoint(x: c.x + 124, y: c.y + 26), width: 136, height: 520, degrees: -9, rng: &rng)
    return left.union(right)
}

func render(_ v: Variant) -> CGImage {
    var rng = RNG(s: 0x5EED_CA55)
    let ctx = CGContext(data: nil, width: Int(size), height: Int(size), bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let tile = CGPath(roundedRect: body, cornerWidth: radius, cornerHeight: radius, transform: nil)
    let darkTile = luminance(v.tile) < 0.45

    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -10), blur: 24, color: rgb(0x000000, 0.28))
    ctx.addPath(tile); ctx.setFillColor(rgb(v.tile)); ctx.fillPath()
    ctx.restoreGState()

    ctx.saveGState()
    ctx.addPath(tile); ctx.clip()
    let grad = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB),
                          colors: [shade(v.tile, 0.95), shade(v.tile, 1.03)] as CFArray, locations: [0, 1])!
    ctx.drawLinearGradient(grad, start: CGPoint(x: 0, y: 100), end: CGPoint(x: 0, y: 924), options: [])

    // Washi: fine grain…
    for _ in 0..<70_000 {
        let x = 100 + rng.next() * 824, y = 100 + rng.next() * 824, s = 1 + rng.next() * 2.2
        let light = rng.next() > 0.5
        ctx.setFillColor(light ? rgb(0xFFFFFF, 0.05 + rng.next() * 0.05) : rgb(0x5A4630, 0.035 + rng.next() * 0.04))
        ctx.fill(CGRect(x: x, y: y, width: s, height: s))
    }
    // …and a few long kozo fibres.
    ctx.setLineCap(.round)
    for _ in 0..<70 {
        let x = 100 + rng.next() * 824, y = 100 + rng.next() * 824
        let len = 60 + rng.next() * 170, ang = rng.next() * .pi
        let bend = (rng.next() - 0.5) * 50
        ctx.move(to: CGPoint(x: x, y: y))
        ctx.addQuadCurve(to: CGPoint(x: x + cos(ang) * len, y: y + sin(ang) * len),
                         control: CGPoint(x: x + cos(ang) * len / 2 + bend, y: y + sin(ang) * len / 2 - bend))
        ctx.setStrokeColor(darkTile ? rgb(0xFFFFFF, 0.06) : rgb(0x6B5536, 0.07 + rng.next() * 0.05))
        ctx.setLineWidth(1.2 + rng.next() * 1.4)
        ctx.strokePath()
    }

    // The printed mark.
    let c = CGPoint(x: 512, y: 512)
    let shape = clappers(c, rng: &rng)
    ctx.saveGState()
    ctx.addPath(shape); ctx.clip()
    ctx.setFillColor(rgb(v.ink)); ctx.fill(body)
    // Ink density varies a little across the print (a broad, soft mottling)…
    for _ in 0..<260 {
        let x = 200 + rng.next() * 624, y = 200 + rng.next() * 624, r = 30 + rng.next() * 90
        // Light ink on dark paper: mottle towards white and towards the paper's own colour, never grey.
        if darkTile {
            ctx.setFillColor(rng.next() > 0.5 ? rgb(0xFFFFFF, 0.05) : rgb(v.tile, 0.035))
        } else {
            ctx.setFillColor(rng.next() > 0.5 ? rgb(0xFFFFFF, 0.025) : rgb(0x000000, 0.03))
        }
        ctx.fillEllipse(in: CGRect(x: x - r, y: y - r, width: r * 2, height: r * 2))
    }
    // …and paper shows through where the pigment didn't take (fine speckle).
    for _ in 0..<26_000 {
        let x = 200 + rng.next() * 624, y = 200 + rng.next() * 624, s = 1 + rng.next() * 2.6
        ctx.setFillColor(rgb(v.tile, darkTile ? 0.05 + rng.next() * 0.12 : 0.10 + rng.next() * 0.22))
        ctx.fill(CGRect(x: x, y: y, width: s, height: s))
    }
    ctx.restoreGState()
    // A thin, slightly darker rim where ink pools at the edge of a stamp.
    ctx.addPath(shape)
    ctx.setStrokeColor(darkTile ? rgb(v.tile, 0.25) : rgb(0x000000, 0.10))
    ctx.setLineWidth(3)
    ctx.strokePath()
    ctx.restoreGState()

    ctx.addPath(CGPath(roundedRect: body.insetBy(dx: 1.5, dy: 1.5), cornerWidth: radius - 1, cornerHeight: radius - 1, transform: nil))
    ctx.setStrokeColor(rgb(0xFFFFFF, darkTile ? 0.16 : 0.0)); ctx.setLineWidth(3); ctx.strokePath()
    return ctx.makeImage()!
}

for v in variants where wanted.isEmpty || wanted.contains(v.name) {
    let url = URL(fileURLWithPath: outDir).appendingPathComponent("\(v.name).png")
    try! NSBitmapImageRep(cgImage: render(v)).representation(using: .png, properties: [:])!.write(to: url)
    print("\(v.name)  \(v.note)")
}
