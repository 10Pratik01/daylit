import SwiftUI
#if os(macOS)
import AppKit
#else
import UIKit
#endif

struct YearView: View {
    @Environment(AppModel.self) private var model
    @State private var viewYear: Int? = nil
    #if os(iOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
    private var phone: Bool { sizeClass == .compact }
    #else
    private let phone = false
    #endif

    var body: some View {
        let y = viewYear ?? model.data.planYear
        ScrollView {
            VStack(spacing: 14) {
                YearNav(year: $viewYear)
                if y <= (Int(model.today.prefix(4)) ?? y) { YearNumbersCard(year: y) }
                let row = phone ? AnyLayout(VStackLayout(spacing: 14)) : AnyLayout(HStackLayout(alignment: .top, spacing: 14))
                row {
                    VStack(spacing: 14) {
                        WordCard(year: y)
                        RateCard(year: y)
                    }
                    .frame(maxWidth: .infinity)
                    WheelCard(year: y).frame(maxWidth: .infinity).frame(maxWidth: 520)
                }
                HStack(alignment: .top, spacing: 14) {
                    GoalsCard(year: y).frame(maxWidth: .infinity)
                }
                YearGridCard(forYear: y)
            }
            .padding(.horizontal, phone ? 10 : 22).padding(.bottom, 28)
        }
        .scrollIndicators(.never)
    }
}

struct WordCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    let year: Int
    @State private var copied = false

    var body: some View {
        let plan = model.data.yearPlan(year)
        Card(title: "My word for \(String(year))", icon: "scope", hero: true) {
            InlineField(placeholder: "YOUR WORD", value: plan.word, font: Fonts.display(96)) { v in
                model.updateYear(year) { $0.word = v.uppercased() }
            }
            .lineLimit(1)
            InlineField(placeholder: "A line that says what it means to you", value: plan.tagline, font: Fonts.body(14)) { v in
                model.updateYear(year) { $0.tagline = v }
            }
            Divider().overlay(t.stroke)
            HStack(spacing: 12) {
                AccentButton(title: copied ? "Copied — paste it into Claude" : "Plan \(String(year)) with Claude", icon: copied ? "checkmark" : "doc.on.doc") {
                    #if os(macOS)
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(prompt(plan), forType: .string)
                    #else
                    UIPasteboard.general.string = prompt(plan)
                    #endif
                    withAnimation { copied = true }
                    DispatchQueue.main.asyncAfter(deadline: .now() + 3) { withAnimation { copied = false } }
                }
                Text("Copies your word, wheel and goals. Paste it into Claude and it will ask you the rest.")
                    .font(Fonts.body(11)).foregroundStyle(t.muted)
            }
        }
    }

    func prompt(_ p: YearPlan) -> String {
        let ratings = LifeAreas.all.map { "- \($0): \(p.ratings[$0].map(String.init) ?? "not rated")/10" }.joined(separator: "\n")
        let goals = model.data.liveGoals(year).map { g in
            "- \(g.title)" + (g.steps.isEmpty ? "" : "\n" + g.steps.map { "  - [\($0.done ? "x" : " ")] \($0.title)" }.joined(separator: "\n"))
        }.joined(separator: "\n")
        return """
        Help me plan \(year). Ask me questions one at a time, then give me a simple plan I can put in my planner \
        (habits with the days they count, weekly routines, and goals broken into small steps).

        My word for \(year): \(p.word.isEmpty ? "(not chosen yet — help me pick one)" : p.word)\(p.tagline.isEmpty ? "" : " — \(p.tagline)")

        How I rate my life right now (1–10):
        \(ratings)

        My goals so far:
        \(goals.isEmpty ? "- none yet" : goals)
        """
    }
}

struct RateCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    let year: Int
    var body: some View {
        let r = model.data.yearPlan(year).ratings
        Card(title: "Rate each area, 1 to 10", icon: "slider.horizontal.below.rectangle", trailing: { Text("tap a bar") }) {
            Grid(horizontalSpacing: 28, verticalSpacing: 14) {
                ForEach(0..<4, id: \.self) { row in
                    GridRow {
                        ForEach(0..<2, id: \.self) { col in
                            let area = LifeAreas.all[row + col * 4]
                            RatingRow(area: area, value: r[area] ?? 0) { v in
                                model.updateYear(year) { $0.ratings[area] = v }
                            }
                        }
                    }
                }
            }
        }
    }
}

struct RatingRow: View {
    @Environment(\.theme) private var t
    let area: String
    let value: Int
    let set: (Int) -> Void
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(area).font(Fonts.body(13, .semibold))
                Spacer()
                Text(value == 0 ? "–" : "\(value)").font(Fonts.display(24))
            }
            HStack(spacing: 3) {
                ForEach(1...10, id: \.self) { i in
                    Button { set(value == i ? i - 1 : i) } label: {
                        Capsule().fill(i <= value ? t.accent : t.text.opacity(0.12)).frame(height: 6)
                            .frame(maxWidth: .infinity).padding(.vertical, 4).contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Rate \(area) \(i)")
                }
            }
        }
    }
}

struct WheelCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    let year: Int
    var body: some View {
        let r = model.data.yearPlan(year).ratings
        let rated = LifeAreas.all.compactMap { r[$0] }.filter { $0 > 0 }
        let avg = rated.isEmpty ? nil : Double(rated.reduce(0, +)) / Double(rated.count)
        let lowest = LifeAreas.all.filter { (r[$0] ?? 0) > 0 }.min { (r[$0] ?? 0) < (r[$1] ?? 0) }
        Card(title: "Life wheel", icon: "circle.hexagongrid", trailing: { Text(avg.map { String(format: "avg %.1f", $0) } ?? "") }) {
            Radar(values: LifeAreas.all.map { Double(r[$0] ?? 0) / 10 }, labels: LifeAreas.all)
                .frame(maxWidth: .infinity).frame(height: 330)
            if let lowest {
                (Text("Lowest right now: ").foregroundStyle(t.muted) + Text(lowest).bold() + Text(". Start there.").foregroundStyle(t.muted))
                    .font(Fonts.body(12))
            } else {
                Text("Rate each area to draw your wheel.").font(Fonts.body(12)).foregroundStyle(t.muted)
            }
        }
    }
}

struct Radar: View {
    @Environment(\.theme) private var t
    let values: [Double]
    let labels: [String]
    var body: some View {
        GeometryReader { g in
            let c = CGPoint(x: g.size.width / 2, y: g.size.height / 2)
            let radius = min(g.size.width, g.size.height) / 2 - 34
            let n = values.count
            let pt = { (i: Int, f: Double) -> CGPoint in
                let a = Double(i) / Double(n) * 2 * .pi - .pi / 2
                return CGPoint(x: c.x + cos(a) * radius * f, y: c.y + sin(a) * radius * f)
            }
            ZStack {
                ForEach([0.25, 0.5, 0.75, 1.0], id: \.self) { f in
                    Path { p in
                        for i in 0..<n { i == 0 ? p.move(to: pt(i, f)) : p.addLine(to: pt(i, f)) }
                        p.closeSubpath()
                    }
                    .stroke(t.text.opacity(0.12), lineWidth: 1)
                }
                Path { p in for i in 0..<n { p.move(to: c); p.addLine(to: pt(i, 1)) } }.stroke(t.text.opacity(0.08))
                Path { p in
                    for i in 0..<n { i == 0 ? p.move(to: pt(i, values[i])) : p.addLine(to: pt(i, values[i])) }
                    p.closeSubpath()
                }
                .fill(t.accent.opacity(0.35))
                .overlay(Path { p in
                    for i in 0..<n { i == 0 ? p.move(to: pt(i, values[i])) : p.addLine(to: pt(i, values[i])) }
                    p.closeSubpath()
                }.stroke(t.accent, lineWidth: 2))
                .shadow(color: t.accent.opacity(0.5), radius: 10)
                ForEach(0..<n, id: \.self) { i in
                    Circle().fill(t.accent).frame(width: 9, height: 9)
                        .overlay(Circle().stroke(t.text.opacity(0.9), lineWidth: 1.5))
                        .position(pt(i, values[i]))
                    Text(labels[i].uppercased()).font(Fonts.label(10)).tracking(1).foregroundStyle(t.muted)
                        .position(pt(i, 1.17))
                }
            }
            .animation(.spring(duration: 0.5), value: values)
        }
    }
}

struct GoalsCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    let year: Int
    var body: some View {
        let goals = model.data.liveGoals(year)
        Card(title: "Goals for \(String(year))", icon: "mountain.2.fill", trailing: { Text("\(goals.count) goals") }) {
            if goals.isEmpty {
                Text("Break each goal into steps and tick them off.").font(Fonts.body(12)).foregroundStyle(t.muted)
            }
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 300), spacing: 14, alignment: .top)], alignment: .leading, spacing: 14) {
                ForEach(goals) { g in GoalBox(goal: g) }
            }
            EntryField(placeholder: "New goal — e.g. Run a half marathon") { model.add(\.goals, Goal(year: year, title: NLParser.capitalized($0))) }
        }
    }
}

struct GoalBox: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    let goal: Goal
    var body: some View {
        let done = goal.steps.filter(\.done).count
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                InlineField(placeholder: "Goal", value: goal.title, font: Fonts.body(14, .bold)) { v in
                    model.update(\.goals, goal.id) { $0.title = v }
                }
                Text("\(done)/\(goal.steps.count)").font(Fonts.label(10)).foregroundStyle(t.muted)
                Menu {
                    Button("Delete goal", role: .destructive) { model.delete(\.goals, goal.id) }
                } label: { Image(systemName: "ellipsis") }
                    .menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden).fixedSize()
            }
            Bar(progress: goal.steps.isEmpty ? 0 : Double(done) / Double(goal.steps.count), height: 4)
            ForEach(goal.steps) { s in
                HStack(spacing: 8) {
                    CheckCircle(done: s.done, size: 17) {
                        model.update(\.goals, goal.id) { g in
                            if let i = g.steps.firstIndex(where: { $0.id == s.id }) { g.steps[i].done.toggle() }
                        }
                    }
                    Text(s.title).font(Fonts.body(12)).strikethrough(s.done, color: t.muted).foregroundStyle(s.done ? t.muted : t.text)
                    Spacer()
                    Button { model.update(\.goals, goal.id) { $0.steps.removeAll { $0.id == s.id } } } label: {
                        Image(systemName: "xmark").font(.system(size: 9, weight: .bold)).foregroundStyle(t.muted)
                    }
                    .buttonStyle(.plain).accessibilityLabel("Remove step")
                }
            }
            EntryField(placeholder: "Add a step") { v in model.update(\.goals, goal.id) { $0.steps.append(GoalStep(title: NLParser.capitalized(v))) } }
        }
        .padding(14)
        .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(t.faint))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(t.stroke))
    }
}

struct YearGridCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var hover: String?
    var forYear: Int? = nil

    var body: some View {
        let k = model.today
        let year = min(forYear ?? Int(k.prefix(4)) ?? 2026, Int(k.prefix(4)) ?? 2026)
        let first = String(format: "%04d-01-01", year)
        let start = DateKey.weekStart(first)
        let weeks = (DateKey.daysBetween(start, String(format: "%04d-12-31", year)) / 7) + 1
        let scores: [String: Double] = Dictionary(uniqueKeysWithValues: (0..<(weeks * 7)).map { i in
            let d = DateKey.add(i, to: start)
            return (d, d <= k && d.hasPrefix(String(year)) ? model.data.scoreFraction(on: d) : 0)
        })
        let logged = scores.filter { $0.value > 0 }.count
        Card(title: "\(String(year)) in days", icon: "calendar", trailing: {
            Text(hover.map { h in "\(DateKey.date(h)?.formatted(date: .abbreviated, time: .omitted) ?? h) · \(Int((scores[h] ?? 0) * 100))%" } ?? "\(logged) logged")
        }) {
            GeometryReader { g in
                let gap: CGFloat = 3
                let size = min(18, (g.size.width - gap * CGFloat(weeks - 1)) / CGFloat(weeks))
                HStack(alignment: .top, spacing: gap) {
                    ForEach(0..<weeks, id: \.self) { w in
                        VStack(spacing: gap) {
                            ForEach(0..<7, id: \.self) { d in
                                let key = DateKey.add(w * 7 + d, to: start)
                                let inYear = key.hasPrefix(String(year))
                                let s = scores[key] ?? 0
                                RoundedRectangle(cornerRadius: 3, style: .continuous)
                                    .fill(s > 0 ? t.accent.opacity(0.25 + 0.75 * s) : t.text.opacity(key > k ? 0.04 : 0.09))
                                    .frame(width: size, height: size)
                                    .overlay(RoundedRectangle(cornerRadius: 3).strokeBorder(key == k ? t.text : .clear, lineWidth: 1.5))
                                    .shadow(color: s > 0.6 ? t.accent.opacity(0.6) : .clear, radius: 4)
                                    .opacity(inYear ? 1 : 0)
                                    .onHover { h in hover = h && inYear ? key : (hover == key ? nil : hover) }
                            }
                        }
                    }
                }
            }
            .frame(height: 7 * 18 + 6 * 3)
        }
    }
}
