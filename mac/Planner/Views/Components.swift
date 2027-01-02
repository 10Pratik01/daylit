import SwiftUI

// MARK: Card

struct Card<Content: View, Trailing: View>: View {
    @Environment(\.theme) private var t
    let title: String
    let icon: String
    var hero = false
    @ViewBuilder var trailing: Trailing
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if !title.isEmpty {
                HStack(spacing: 10) {
                    IconBadge(icon: icon)
                    Text(title.uppercased())
                        .font(Fonts.label(11)).tracking(1.6)
                        .foregroundStyle(t.text.opacity(0.85))
                    Spacer(minLength: 4)
                    trailing.font(Fonts.label(10)).foregroundStyle(t.muted)
                }
            }
            content
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .background(CardBackground(hero: hero))
    }
}

extension Card where Trailing == EmptyView {
    init(title: String, icon: String, hero: Bool = false, @ViewBuilder content: () -> Content) {
        self.title = title; self.icon = icon; self.hero = hero
        self.trailing = EmptyView(); self.content = content()
    }
}

struct CardBackground: View {
    @Environment(\.theme) private var t
    var hero = false
    var body: some View {
        let shape = RoundedRectangle(cornerRadius: t.corner, style: .continuous)
        shape.fill(t.surface.opacity(max(0.15, 0.92 - t.glass * 3)))
            .overlay {
                if hero {
                    shape.fill(LinearGradient(colors: [t.accent.opacity(0.55), t.accent.opacity(0.12), .clear],
                                              startPoint: .topLeading, endPoint: .bottomTrailing))
                }
            }
            .overlay(shape.fill(LinearGradient(colors: [t.text.opacity(0.05), .clear], startPoint: .top, endPoint: .center)))
            .overlay(shape.strokeBorder(hero ? t.accent.opacity(0.35) : t.stroke, lineWidth: 1))
    }
}

struct IconBadge: View {
    @Environment(\.theme) private var t
    let icon: String
    var body: some View {
        Image(systemName: icon)
            .font(.system(size: 11, weight: .bold))
            .foregroundStyle(t.accent)
            .frame(width: 26, height: 26)
            .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(t.accent.opacity(0.16)))
            .overlay(RoundedRectangle(cornerRadius: 7, style: .continuous).strokeBorder(t.accent.opacity(0.25)))
    }
}

// MARK: Controls

struct Ring: View {
    @Environment(\.theme) private var t
    var progress: Double
    var lineWidth: CGFloat = 8
    var body: some View {
        ZStack {
            Circle().stroke(t.faint, lineWidth: lineWidth)
            Circle().trim(from: 0, to: max(0.001, min(1, progress)))
                .stroke(t.accent, style: StrokeStyle(lineWidth: lineWidth, lineCap: .round))
                .rotationEffect(.degrees(-90))
                .shadow(color: t.accent.opacity(0.6), radius: 6)
        }
        .animation(.spring(duration: 0.5), value: progress)
    }
}

struct CheckCircle: View {
    @Environment(\.theme) private var t
    var done: Bool
    var size: CGFloat = 20
    var action: () -> Void
    var body: some View {
        Button(action: action) {
            ZStack {
                Circle().strokeBorder(done ? t.accent : t.text.opacity(0.35), lineWidth: 1.5)
                    .background(Circle().fill(done ? t.accent : .clear))
                if done {
                    Image(systemName: "checkmark").font(.system(size: size * 0.5, weight: .heavy)).foregroundStyle(t.onAccent)
                }
            }
            .frame(width: size, height: size)
            .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(done ? "Mark not done" : "Mark done")
    }
}

struct RoundIconButton: View {
    @Environment(\.theme) private var t
    let icon: String
    var filled = false
    var size: CGFloat = 28
    var label: String
    let action: () -> Void
    var body: some View {
        Button(action: action) {
            Image(systemName: icon)
                .font(.system(size: size * 0.42, weight: .bold))
                .foregroundStyle(filled ? t.onAccent : t.text)
                .frame(width: size, height: size)
                .background(Circle().fill(filled ? t.accent : t.faint))
                .overlay(Circle().strokeBorder(filled ? .clear : t.stroke))
                .shadow(color: filled ? t.accent.opacity(0.5) : .clear, radius: 8)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
    }
}

struct AccentButton: View {
    @Environment(\.theme) private var t
    let title: String
    var icon: String? = nil
    var filled = true
    let action: () -> Void
    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                Text(title)
                if let icon { Image(systemName: icon) }
            }
            .font(Fonts.body(12, .semibold))
            .foregroundStyle(filled ? t.onAccent : t.text)
            .padding(.horizontal, 14).padding(.vertical, 8)
            .background(Capsule().fill(filled ? t.accent : t.faint))
            .overlay(Capsule().strokeBorder(filled ? .clear : t.stroke))
            .shadow(color: filled ? t.accent.opacity(0.45) : .clear, radius: 10)
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
    }
}

struct Chip: View {
    @Environment(\.theme) private var t
    let text: String
    var action: (() -> Void)? = nil
    var body: some View {
        let label = Text(text).font(Fonts.body(11)).foregroundStyle(t.muted).lineLimit(1)
            .padding(.horizontal, 10).padding(.vertical, 5)
            .background(Capsule().fill(t.faint))
            .overlay(Capsule().strokeBorder(t.stroke))
        if let action { Button(action: action) { label }.buttonStyle(.plain) } else { label }
    }
}

/// Single-line input in the card style. Calls `onSubmit` with the text and clears.
struct EntryField: View {
    @Environment(\.theme) private var t
    let placeholder: String
    var onSubmit: (String) -> Void
    @State private var text = ""
    var body: some View {
        TextField("", text: $text, prompt: Text(placeholder).foregroundStyle(t.muted.opacity(0.8)))
            .textFieldStyle(.plain)
            .font(Fonts.body(12))
            .foregroundStyle(t.text)
            .padding(.horizontal, 12).padding(.vertical, 9)
            .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(t.faint))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(t.stroke))
            .onSubmit {
                let v = text.trimmingCharacters(in: .whitespaces)
                guard !v.isEmpty else { return }
                onSubmit(v); text = ""
            }
    }
}

/// Text field bound to a model value; commits on every change (model debounces saving).
struct InlineField: View {
    @Environment(\.theme) private var t
    let placeholder: String
    let value: String
    var font: Font = Fonts.body(13)
    var multiline = false
    var onChange: (String) -> Void
    @State private var text = ""
    @FocusState private var focused: Bool
    var body: some View {
        TextField("", text: $text, prompt: Text(placeholder).foregroundStyle(t.muted.opacity(0.7)), axis: multiline ? .vertical : .horizontal)
            .textFieldStyle(.plain)
            .font(font)
            .foregroundStyle(t.text)
            .focused($focused)
            .onAppear { text = value }
            .onChange(of: value) { _, v in if !focused { text = v } }
            .onChange(of: text) { _, v in if v != value { onChange(v) } }
    }
}

/// Dots for a 7-day strip (habits).
struct DotStrip: View {
    @Environment(\.theme) private var t
    let states: [Bool?]    // nil = not due
    var highlight: Int? = nil
    var body: some View {
        HStack(spacing: 4) {
            ForEach(states.indices, id: \.self) { i in
                Circle()
                    .fill(states[i] == true ? t.accent : (states[i] == nil ? t.faint.opacity(0.5) : t.text.opacity(0.18)))
                    .frame(width: 6, height: 6)
                    .overlay(Circle().strokeBorder(i == highlight ? t.accent : .clear, lineWidth: 1.5).frame(width: 10, height: 10))
            }
        }
    }
}

// MARK: Masonry layout with column spans

struct SpanKey: LayoutValueKey { static let defaultValue = 1 }
extension View { func span(_ n: Int) -> some View { layoutValue(key: SpanKey.self, value: n) } }

struct Masonry: Layout {
    var columns: Int
    var spacing: CGFloat = 14

    func placements(_ width: CGFloat, _ subviews: Subviews) -> ([CGRect], CGFloat) {
        let colW = (width - spacing * CGFloat(columns - 1)) / CGFloat(columns)
        var heights = Array(repeating: CGFloat(0), count: columns)
        var rects: [CGRect] = []
        for v in subviews {
            let span = min(columns, max(1, v[SpanKey.self]))
            // Leftmost start column whose spanned columns have the lowest top.
            var best = 0, bestTop = CGFloat.infinity
            for c in 0...(columns - span) {
                let top = heights[c..<(c + span)].max() ?? 0
                if top < bestTop - 0.5 { best = c; bestTop = top }
            }
            let w = colW * CGFloat(span) + spacing * CGFloat(span - 1)
            let h = v.sizeThatFits(ProposedViewSize(width: w, height: nil)).height
            rects.append(CGRect(x: CGFloat(best) * (colW + spacing), y: bestTop, width: w, height: h))
            for c in best..<(best + span) { heights[c] = bestTop + h + spacing }
        }
        return (rects, max(0, (heights.max() ?? 0) - spacing))
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width ?? 1200
        return CGSize(width: w, height: placements(w, subviews).1)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let (rects, _) = placements(bounds.width, subviews)
        for (v, r) in zip(subviews, rects) {
            v.place(at: CGPoint(x: bounds.minX + r.minX, y: bounds.minY + r.minY), proposal: ProposedViewSize(r.size))
        }
    }
}

// MARK: Floating layout: cards at stored spots, pushed down so nothing overlaps (FloatLayout in Shared)

struct CardIDKey: LayoutValueKey { static let defaultValue = "" }

struct FloatingLayout: Layout {
    var columns: Int
    var spacing: CGFloat = 14
    var stored: [String: CardPos]

    func placements(_ width: CGFloat, _ subviews: Subviews) -> [CGRect] {
        let items = subviews.map { v in
            let span = v[SpanKey.self]
            let w = FloatLayout.width(span, width, columns, spacing)
            return FloatLayout.Item(id: v[CardIDKey.self], span: span, height: v.sizeThatFits(ProposedViewSize(width: w, height: nil)).height)
        }
        let r = FloatLayout.layout(items, stored: stored, width: width, cols: columns, gap: spacing)
        return items.map { r[$0.id] ?? .zero }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width ?? 1200
        return CGSize(width: w, height: placements(w, subviews).map(\.maxY).max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (v, r) in zip(subviews, placements(bounds.width, subviews)) {
            v.place(at: CGPoint(x: bounds.minX + r.minX, y: bounds.minY + r.minY), proposal: ProposedViewSize(r.size))
        }
    }
}

/// Space at the screen's sides: roomy on the Mac, tighter on a phone.
#if os(iOS)
let sidePadding: CGFloat = 12
#else
let sidePadding: CGFloat = 22
#endif
