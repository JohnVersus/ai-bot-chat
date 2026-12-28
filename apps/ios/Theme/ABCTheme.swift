// AI Bot Chat design tokens for SwiftUI. Generated from design/tokens.json; keep in sync.
// Use semantic names (ABCColor.accent, ...) and let them resolve light/dark automatically.

import SwiftUI
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

enum ABCColor {
    static let bg = Color.abcDynamic(light: 0xF7F6F3, dark: 0x111315)
    static let surface = Color.abcDynamic(light: 0xFFFFFF, dark: 0x1A1D20)
    static let surfaceSunken = Color.abcDynamic(light: 0xEEECE7, dark: 0x0C0E10)
    static let border = Color.abcDynamic(light: 0xE1DED7, dark: 0x2C3136)
    static let text = Color.abcDynamic(light: 0x1B1D1F, dark: 0xECEDEF)
    static let textMuted = Color.abcDynamic(light: 0x5F6368, dark: 0xA3A8AE)
    static let accent = Color.abcDynamic(light: 0x0F6E6B, dark: 0x5CC8C2)
    static let onAccent = Color.abcDynamic(light: 0xFFFFFF, dark: 0x06201F)
    static let bubbleOutgoing = Color.abcDynamic(light: 0xD8EEEB, dark: 0x1E3F3D)
    static let bubbleIncoming = Color.abcDynamic(light: 0xFFFFFF, dark: 0x23272B)
    static let agent = Color.abcDynamic(light: 0x7A4E0D, dark: 0xF0BE6A)
    static let agentContainer = Color.abcDynamic(light: 0xFBEFD9, dark: 0x3A2E17)
    static let verified = Color.abcDynamic(light: 0x1E7A46, dark: 0x6FD39A)
    static let warning = Color.abcDynamic(light: 0x8A5A00, dark: 0xF0BE6A)
    static let danger = Color.abcDynamic(light: 0xB3261E, dark: 0xFF8A80)
}

enum ABCSpacing {
    static let xxs: CGFloat = 2
    static let xs: CGFloat = 4
    static let sm: CGFloat = 8
    static let md: CGFloat = 12
    static let lg: CGFloat = 16
    static let xl: CGFloat = 24
    static let xxl: CGFloat = 32
}

enum ABCRadius {
    static let sm: CGFloat = 6
    static let md: CGFloat = 10
    static let lg: CGFloat = 16
    static let bubble: CGFloat = 18
    static let pill: CGFloat = 999
}

enum ABCMotion {
    static let fast: Double = 0.12
    static let standard: Double = 0.2
    static let emphasized: Double = 0.32
}

private extension Color {
    static func abcDynamic(light: UInt32, dark: UInt32) -> Color {
        #if canImport(UIKit)
        return Color(UIColor { traits in
            UIColor(abcHex: traits.userInterfaceStyle == .dark ? dark : light)
        })
        #elseif canImport(AppKit)
        return Color(NSColor(name: nil) { appearance in
            let isDark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            return NSColor(abcHex: isDark ? dark : light)
        })
        #else
        return Color(abcHex: light)
        #endif
    }

    init(abcHex hex: UInt32) {
        self.init(
            .sRGB,
            red: Double((hex >> 16) & 0xFF) / 255,
            green: Double((hex >> 8) & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255,
            opacity: 1
        )
    }
}

#if canImport(UIKit)
private extension UIColor {
    convenience init(abcHex hex: UInt32) {
        self.init(
            red: CGFloat((hex >> 16) & 0xFF) / 255,
            green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255,
            alpha: 1
        )
    }
}
#elseif canImport(AppKit)
private extension NSColor {
    convenience init(abcHex hex: UInt32) {
        self.init(
            srgbRed: CGFloat((hex >> 16) & 0xFF) / 255,
            green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255,
            alpha: 1
        )
    }
}
#endif
