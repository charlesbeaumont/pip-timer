import AppKit

/// Traditional Japanese colours, with the values from nipponcolors.com. Soft tones that still read on light and dark menu bars.
extension NSColor {
    static let yanagizome = nippon(0x91AD70)
    static let biwacha = nippon(0xB17844)
    static let kakishibu = nippon(0xA35E47)
    static let chigusa = nippon(0x3A8FB7)
    static let fujinezumi = nippon(0x6E75A4)
    static let cyohsyun = nippon(0xBF6766)
    static let sabiseiji = nippon(0x86A697)
    static let ginnezumi = nippon(0x91989F)

    private static func nippon(_ hex: Int) -> NSColor {
        NSColor(srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
    }
}

enum StatusItemRenderer {
    /// The app icon's clappers: the left one shows the standup colour, the right one the category.
    static func clappersImage(standup: NSColor, category: NSColor?) -> NSImage {
        let image = NSImage(size: NSSize(width: 17, height: 18))
        image.lockFocus()
        fillStick(middle: NSPoint(x: 4.8, y: 8.4), degrees: 12, color: standup)
        fillStick(middle: NSPoint(x: 12.2, y: 9.6), degrees: -9, color: category ?? .ginnezumi.withAlphaComponent(0.5))
        image.unlockFocus()
        image.isTemplate = false
        return image
    }

    private static func fillStick(middle: NSPoint, degrees: CGFloat, color: NSColor) {
        let stick = NSBezierPath(roundedRect: NSRect(x: -2, y: -7, width: 4, height: 14), xRadius: 0.6, yRadius: 0.6)
        var transform = AffineTransform(translationByX: middle.x, byY: middle.y)
        transform.rotate(byDegrees: degrees)
        stick.transform(using: transform)
        color.setFill()
        stick.fill()
    }

    static func symbol(_ name: String) -> NSImage? {
        NSImage(systemSymbolName: name, accessibilityDescription: nil)
    }
}
