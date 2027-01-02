import SwiftUI

struct ThemePreset: Identifiable {
    let id: String
    let name: String
    let colors: ThemeColors
}

enum Themes {
    static let presets: [ThemePreset] = [
        .init(id: "ember", name: "Ember", colors: .init(bg: "#0B0B0C", surface: "#1A1A1C", text: "#F5F2EE", accent: "#FF5A1F")),
        .init(id: "ocean", name: "Ocean", colors: .init(bg: "#060B12", surface: "#111A24", text: "#EAF2FA", accent: "#2EA8FF")),
        .init(id: "forest", name: "Forest", colors: .init(bg: "#070C09", surface: "#121A15", text: "#ECF4EE", accent: "#3DDC84")),
        .init(id: "violet", name: "Violet", colors: .init(bg: "#0A0812", surface: "#17132A", text: "#F0ECFA", accent: "#8B5CF6")),
        .init(id: "rose", name: "Rose", colors: .init(bg: "#0F080B", surface: "#1E1217", text: "#FAEEF2", accent: "#FF4D8D")),
        .init(id: "mono", name: "Mono", colors: .init(bg: "#000000", surface: "#141414", text: "#FFFFFF", accent: "#E6E6E6")),
        .init(id: "sand", name: "Sand", colors: .init(bg: "#F3EDE4", surface: "#FFFDF9", text: "#1E1A16", accent: "#E8590C")),
        .init(id: "paper", name: "Paper", colors: .init(bg: "#F5F6F8", surface: "#FFFFFF", text: "#111418", accent: "#2563EB")),
    ]

    static func colors(_ p: Prefs) -> ThemeColors {
        if p.themeId == "custom", let c = p.custom { return c }
        return presets.first { $0.id == p.themeId }?.colors ?? presets[0].colors
    }
}

/// Resolved theme passed through the environment.
struct Theme: Equatable {
    var bg: Color, surface: Color, text: Color, accent: Color
    var glass: Double, corner: Double
    var isLight: Bool

    init(_ p: Prefs) {
        let c = Themes.colors(p)
        bg = Color(hex: c.bg); surface = Color(hex: c.surface); text = Color(hex: c.text); accent = Color(hex: c.accent)
        glass = p.glass; corner = p.corner
        isLight = Color.luminance(hex: c.bg) > 0.5
    }

    var muted: Color { text.opacity(0.55) }
    var faint: Color { text.opacity(0.08) }
    var stroke: Color { text.opacity(isLight ? 0.10 : 0.08) }
    /// Text color that reads on the accent color.
    var onAccent: Color { Color.luminance(of: accent) > 0.6 ? .black : .white }
}

private struct ThemeKey: EnvironmentKey { static let defaultValue = Theme(Prefs()) }
extension EnvironmentValues {
    var theme: Theme { get { self[ThemeKey.self] } set { self[ThemeKey.self] = newValue } }
}

extension Color {
    init(hex: String) {
        let s = hex.trimmingCharacters(in: CharacterSet(charactersIn: "# "))
        let v = UInt64(s, radix: 16) ?? 0
        let r, g, b: Double
        if s.count == 3 {
            r = Double((v >> 8) & 0xF) / 15; g = Double((v >> 4) & 0xF) / 15; b = Double(v & 0xF) / 15
        } else {
            r = Double((v >> 16) & 0xFF) / 255; g = Double((v >> 8) & 0xFF) / 255; b = Double(v & 0xFF) / 255
        }
        self.init(.sRGB, red: r, green: g, blue: b, opacity: 1)
    }

    static func luminance(hex: String) -> Double {
        let s = hex.trimmingCharacters(in: CharacterSet(charactersIn: "# "))
        let v = UInt64(s, radix: 16) ?? 0
        let r = Double((v >> 16) & 0xFF) / 255, g = Double((v >> 8) & 0xFF) / 255, b = Double(v & 0xFF) / 255
        return 0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    static func luminance(of c: Color) -> Double {
        #if canImport(AppKit)
        guard let n = NSColor(c).usingColorSpace(.sRGB) else { return 0 }
        return 0.2126 * n.redComponent + 0.7152 * n.greenComponent + 0.0722 * n.blueComponent
        #else
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        UIColor(c).getRed(&r, green: &g, blue: &b, alpha: &a)
        return 0.2126 * r + 0.7152 * g + 0.0722 * b
        #endif
    }

    var hex: String {
        #if canImport(AppKit)
        guard let n = NSColor(self).usingColorSpace(.sRGB) else { return "#000000" }
        return String(format: "#%02X%02X%02X", Int(n.redComponent * 255), Int(n.greenComponent * 255), Int(n.blueComponent * 255))
        #else
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        UIColor(self).getRed(&r, green: &g, blue: &b, alpha: &a)
        return String(format: "#%02X%02X%02X", Int(max(0, min(1, r)) * 255), Int(max(0, min(1, g)) * 255), Int(max(0, min(1, b)) * 255))
        #endif
    }
}

/// Fonts that echo the reference: compressed heavy headlines, mono labels.
enum Fonts {
    static func display(_ size: CGFloat) -> Font { .system(size: size, weight: .heavy).width(.compressed) }
    static func label(_ size: CGFloat = 11) -> Font { .system(size: size, weight: .semibold, design: .monospaced) }
    static func body(_ size: CGFloat = 13, _ w: Font.Weight = .medium) -> Font { .system(size: size, weight: w) }
}
