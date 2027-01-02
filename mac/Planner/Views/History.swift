import SwiftUI

/// Today's day navigator: step back through past days; every card then reads and writes that day.
struct DayNav: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t

    var body: some View {
        let k = model.day, real = model.today, past = k < real
        HStack(spacing: 10) {
            Button { go(DateKey.add(-1, to: k)) } label: { Label(past ? "Previous" : "Yesterday", systemImage: "chevron.left") }
            Text(past ? (DateKey.date(k)?.formatted(.dateTime.weekday(.wide).month(.abbreviated).day()) ?? k) : "Today")
                .font(Fonts.body(14, .semibold))
            DatePicker("", selection: Binding(get: { DateKey.date(k) ?? Date() }, set: { go(DateKey.key($0)) }),
                       in: ...(DateKey.date(real) ?? Date()), displayedComponents: .date).labelsHidden().fixedSize()
            if past {
                Button { go(DateKey.add(1, to: k)) } label: { Label("Next", systemImage: "chevron.right") }
                Button("Back to today") { go(real) }.buttonStyle(.borderedProminent).tint(t.accent)
                Text("Looking back: changes are saved to this day.").font(Fonts.body(11)).foregroundStyle(t.muted)
            }
        }
        .buttonStyle(.bordered)
        .padding(past ? 10 : 0)
        .background(RoundedRectangle(cornerRadius: 12).fill(past ? t.accent.opacity(0.10) : .clear))
    }
    func go(_ k: String) { model.viewDay = k >= model.today ? nil : k }
}

/// Day record: what was added and done on the day Today is showing.
struct RecordCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t

    var body: some View {
        let k = model.day, r = model.data.record(on: k), l = r.log
        let facts = [l.water > 0 ? "\(l.water) glasses of water" : nil, l.sleep.map { "\($0.formatted())h sleep" },
                     l.move.isEmpty ? nil : "\(l.move.reduce(0, +)) min moving", l.pages > 0 ? "\(l.pages) pages read" : nil,
                     l.mood.map { "mood \($0)/5" }].compactMap { $0 }
        let done = r.doneItems.map(\.title) + r.habitsDone.map { "\($0.name) (habit)" }
        Card(title: "Day record", icon: "archivebox") {
            if facts.isEmpty && done.isEmpty && r.addedItems.isEmpty && r.addedList.isEmpty && r.addedNotes.isEmpty {
                Text("Nothing recorded for this day yet.").font(Fonts.body(12)).foregroundStyle(t.muted)
            }
            if !facts.isEmpty { Text(facts.joined(separator: " · ")).font(Fonts.body(12)) }
            group("Done", done)
            group("Added to the plan", r.addedItems.map(\.title))
            group("Added to The List", r.addedList.map(\.title))
            group("Notes written", r.addedNotes.map { $0.title.isEmpty ? "Untitled note" : $0.title })
            if !l.line.isEmpty { group("One line", [l.line]) }
        }
    }
    @ViewBuilder func group(_ title: String, _ xs: [String]) -> some View {
        if !xs.isEmpty {
            Text(title.uppercased()).font(Fonts.label(10)).foregroundStyle(t.muted).padding(.top, 4)
            ForEach(Array(xs.enumerated()), id: \.offset) { _, x in Text("· \(x)").font(Fonts.body(12)) }
        }
    }
}

/// Habits tab: habits down the side, the week's days across; a ticked box = that habit done that day.
struct HabitsView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var weekStart: String? = nil
    @State private var reorder = false
    #if os(iOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
    private var phone: Bool { sizeClass == .compact }
    #else
    private let phone = false
    #endif

    var body: some View {
        let real = model.today, start = weekStart ?? DateKey.weekStart(real)
        let days = (0..<7).map { DateKey.add($0, to: start) }
        let hs = model.data.liveHabits
        ScrollView {
            Card(title: "Habit checks", icon: "checkmark.square") {
                HStack(spacing: 10) {
                    Button { weekStart = DateKey.add(-7, to: start) } label: { Image(systemName: "chevron.left") }
                    Text("\(label(days[0])) – \(label(days[6]))").font(Fonts.body(14, .semibold))
                    Button { let n = DateKey.add(7, to: start); weekStart = n >= DateKey.weekStart(real) ? nil : n } label: { Image(systemName: "chevron.right") }
                        .disabled(weekStart == nil)
                    if weekStart != nil { Button(phone ? "Now" : "This week") { weekStart = nil }.buttonStyle(.borderedProminent).tint(t.accent) }
                    Spacer(minLength: 0)
                    if hs.count > 1 {
                        Button { withAnimation(.snappy) { reorder.toggle() } } label: {
                            Label(reorder ? "Done" : "Reorder", systemImage: reorder ? "checkmark" : "arrow.up.arrow.down")
                                .labelStyle(phone ? AnyLabelStyle(.iconOnly) : AnyLabelStyle(.titleAndIcon))
                        }
                        .tint(reorder ? t.accent : nil)
                        .help("Change the order of your habits")
                    }
                }
                .buttonStyle(.bordered)
                if hs.isEmpty {
                    Text("No habits yet. Add them on Today in the Habits card.").font(Fonts.body(12)).foregroundStyle(t.muted)
                } else {
                    Grid(horizontalSpacing: phone ? 4 : 8, verticalSpacing: phone ? 6 : 8) {
                        GridRow {
                            Text("")
                            ForEach(days, id: \.self) { k in
                                VStack(spacing: 2) {
                                    Text(DateKey.weekdayShort[DateKey.weekday(k) - 1].prefix(phone ? 1 : 3)).font(Fonts.label(10))
                                    Text(k.suffix(2).replacingOccurrences(of: "^0", with: "", options: .regularExpression)).font(Fonts.display(phone ? 16 : 20))
                                }
                                .foregroundStyle(k == real ? t.accent : t.muted)
                            }
                            if !phone { Text("") }
                        }
                        ForEach(hs) { hb in
                            GridRow {
                                HStack(spacing: 8) {
                                    if reorder, let i = hs.firstIndex(where: { $0.id == hb.id }) {
                                        VStack(spacing: 2) {
                                            Button { withAnimation(.snappy) { model.moveHabit(hb.id, by: -1) } } label: { Image(systemName: "chevron.up") }
                                                .disabled(i == 0).accessibilityLabel("Move \(hb.name) up")
                                            Button { withAnimation(.snappy) { model.moveHabit(hb.id, by: 1) } } label: { Image(systemName: "chevron.down") }
                                                .disabled(i == hs.count - 1).accessibilityLabel("Move \(hb.name) down")
                                        }
                                        .buttonStyle(.borderless).font(.system(size: 11, weight: .bold))
                                        Text("\(i + 1)").font(Fonts.display(22)).foregroundStyle(t.accent).frame(width: 22)
                                    }
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(hb.name).font(Fonts.body(phone ? 12 : 13, .semibold)).lineLimit(2)
                                        Text("\(hb.streak(upTo: real))d streak").font(Fonts.body(10)).foregroundStyle(t.muted)
                                    }
                                }
                                .frame(minWidth: phone ? 0 : 160, maxWidth: phone ? 96 : nil, alignment: .leading)
                                ForEach(days, id: \.self) { k in cell(hb, k, real: real) }
                                let due = days.filter { hb.isDue(on: $0) && $0 <= real }.count
                                if !phone { Text("\(days.filter { hb.doneDates.contains($0) }.count)/\(due)").font(Fonts.label(10)).foregroundStyle(t.muted) }
                            }
                        }
                    }
                    Text(reorder ? "Use the arrows to rank your habits. The order is used everywhere, Today and widgets too."
                         : "Tick a box to mark that habit done on that day. Faded boxes are days the habit isn't scheduled.")
                        .font(Fonts.body(11)).foregroundStyle(t.muted)
                }
            }
            .padding(.horizontal, sidePadding).padding(.bottom, 28)
        }
        .scrollIndicators(.never)
    }
    func label(_ k: String) -> String { DateKey.date(k)?.formatted(.dateTime.month(.abbreviated).day()) ?? k }
    func cell(_ hb: Habit, _ k: String, real: String) -> some View {
        let on = hb.doneDates.contains(k), due = hb.isDue(on: k), future = k > real
        return Button {
            model.update(\.habits, hb.id) { $0.doneDates = on ? $0.doneDates.filter { $0 != k } : $0.doneDates + [k] }
        } label: {
            RoundedRectangle(cornerRadius: 9)
                .fill(on ? t.accent : t.faint)
                .overlay { if on { Image(systemName: "checkmark").font(.system(size: 15, weight: .bold)).foregroundStyle(t.onAccent) } }
                .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(k == real ? t.accent.opacity(0.7) : t.stroke, lineWidth: k == real ? 2 : 1))
                .frame(minWidth: phone ? 26 : 38, maxWidth: .infinity, minHeight: phone ? 30 : 38, maxHeight: phone ? 30 : 38)
                .opacity(future ? 0.2 : (due || on ? 1 : 0.35))
        }
        .buttonStyle(.plain).disabled(future)
        .accessibilityLabel("\(hb.name), \(k): \(on ? "done" : due ? "not done" : "not scheduled")")
    }
}

/// Year tab header: step back to past years and see that year in numbers.
struct YearNav: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @Binding var year: Int?

    var body: some View {
        let plan = model.data.planYear, y = year ?? plan
        HStack(spacing: 10) {
            Button("‹ \(String(y - 1))") { year = y - 1 }
            Text(String(y)).font(Fonts.display(28))
            if y < plan { Button("\(String(y + 1)) ›") { year = y + 1 == plan ? nil : y + 1 } }
            if year != nil { Button("Back to \(String(plan))") { year = nil }.buttonStyle(.borderedProminent).tint(t.accent) }
        }
        .buttonStyle(.bordered)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct YearNumbersCard: View {
    @Environment(AppModel.self) private var model
    let year: Int

    var body: some View {
        let cur = Int(model.today.prefix(4)) ?? year
        let s = model.data.yearStats(year, today: model.today)
        let items: [(String, String)] = [
            ("\(s.activeDays)", "days logged"), ("\(Int((s.avgScore * 100).rounded()))%", "avg day score"), ("\(s.habitChecks)", "habit check-ins"),
            ("\(s.itemsDone)", "plan items done"), (s.avgSleep.map { String(format: "%.1f", $0) } ?? "–", "avg sleep (h)"), ("\(s.water)", "glasses of water"),
            ("\(s.pages)", "pages read"), ("\(s.moveMin)", "minutes moving"), ("\(s.lines)", "one-liners written"), ("\(s.goalsDone)/\(s.goals)", "goals completed"),
        ]
        Card(title: "\(String(year)) in numbers", icon: "number") {
            Text(year < cur ? "The year that was" : "So far").font(Fonts.body(11)).foregroundStyle(.secondary)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 130), alignment: .leading)], alignment: .leading, spacing: 12) {
                ForEach(items, id: \.1) { v, l in
                    VStack(alignment: .leading, spacing: 2) { Text(v).font(Fonts.display(30)); Text(l).font(Fonts.body(11)).foregroundStyle(.secondary) }
                }
            }
        }
    }
}

/// Picks a label style at run time (icon only on a phone).
struct AnyLabelStyle: LabelStyle {
    private let make: (Configuration) -> AnyView
    init<S: LabelStyle>(_ style: S) { make = { AnyView(style.makeBody(configuration: $0)) } }
    func makeBody(configuration: Configuration) -> some View { make(configuration) }
}
