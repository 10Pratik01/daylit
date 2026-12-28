import WidgetKit
import SwiftUI
import AppIntents

@main
struct PlannerWidgets: WidgetBundle {
    var body: some Widget {
        TodayWidget()
        WaterWidget()
        HabitsWidget()
        HabitGraphWidget()
        UpNextWidget()
    }
}

// MARK: Timeline

struct PlannerEntry: TimelineEntry {
    let date: Date
    let data: PlannerData
    var device = DeviceSettings()
    var theme: Theme { Theme(data.lookPrefs(device)) }
    var today: String { DateKey.key(date) }
}

struct PlannerProvider: TimelineProvider {
    static func current(_ date: Date = Date()) -> PlannerEntry {
        let device = Store.loadDevice()
        return PlannerEntry(date: date, data: Store.load(env: device.env) ?? PlannerData(), device: device)
    }
    func placeholder(in context: Context) -> PlannerEntry { PlannerEntry(date: Date(), data: PlannerData()) }
    func getSnapshot(in context: Context, completion: @escaping (PlannerEntry) -> Void) { completion(Self.current()) }
    func getTimeline(in context: Context, completion: @escaping (Timeline<PlannerEntry>) -> Void) {
        let now = Date()
        // Refresh every 15 minutes (next-up, ring) and right after midnight.
        let next = min(now.addingTimeInterval(15 * 60), DateKey.cal.startOfDay(for: now.addingTimeInterval(86_400)).addingTimeInterval(5))
        completion(Timeline(entries: [Self.current(now)], policy: .after(next)))
    }
}

/// Mutations from widget buttons: read → change → write, coordinated with the app.
enum WidgetStore {
    static func change(_ f: (inout PlannerData, String) -> Void) {
        let env = Store.loadDevice().env
        let k = DateKey.today
        Store.update(env: env) { d in f(&d, k) }
    }
}

// MARK: Intents

struct AddWaterIntent: AppIntent {
    static var title: LocalizedStringResource = "Log water"
    @Parameter(title: "Glasses") var delta: Int
    init() { delta = 1 }
    init(delta: Int) { self.delta = delta }
    func perform() async throws -> some IntentResult {
        WidgetStore.change { d, k in
            if let i = d.days.firstIndex(where: { $0.id == k }) {
                d.days[i].water = max(0, d.days[i].water + delta); d.days[i].updatedAt = nowMs()
            } else {
                var log = DayLog(id: k); log.water = max(0, delta); log.updatedAt = nowMs(); d.days.append(log)
            }
        }
        return .result()
    }
}

struct ToggleHabitIntent: AppIntent {
    static var title: LocalizedStringResource = "Toggle habit"
    @Parameter(title: "Habit ID") var habitId: String
    init() { habitId = "" }
    init(habitId: String) { self.habitId = habitId }
    func perform() async throws -> some IntentResult {
        WidgetStore.change { d, k in
            guard let i = d.habits.firstIndex(where: { $0.id == habitId }) else { return }
            if let j = d.habits[i].doneDates.firstIndex(of: k) { d.habits[i].doneDates.remove(at: j) } else { d.habits[i].doneDates.append(k) }
            d.habits[i].updatedAt = nowMs()
        }
        return .result()
    }
}

struct ToggleItemIntent: AppIntent {
    static var title: LocalizedStringResource = "Toggle plan item"
    @Parameter(title: "Item ID") var itemId: String
    init() { itemId = "" }
    init(itemId: String) { self.itemId = itemId }
    func perform() async throws -> some IntentResult {
        WidgetStore.change { d, k in
            guard let i = d.items.firstIndex(where: { $0.id == itemId }) else { return }
            if let j = d.items[i].doneDates.firstIndex(of: k) { d.items[i].doneDates.remove(at: j) } else { d.items[i].doneDates.append(k) }
            d.items[i].updatedAt = nowMs()
        }
        return .result()
    }
}

// MARK: Shared widget chrome

struct WidgetBG: View {
    let t: Theme
    var body: some View {
        ZStack {
            t.bg
            RadialGradient(colors: [t.accent.opacity(t.isLight ? 0.2 : 0.35), .clear], center: .topLeading, startRadius: 0, endRadius: 260)
        }
    }
}

struct WLabel: View {
    let text: String
    let t: Theme
    var body: some View {
        Text(text.uppercased()).font(Fonts.label(9)).tracking(1.4).foregroundStyle(t.text.opacity(0.6))
    }
}

struct WRing: View {
    let progress: Double
    let t: Theme
    var width: CGFloat = 7
    var body: some View {
        ZStack {
            Circle().stroke(t.text.opacity(0.1), lineWidth: width)
            Circle().trim(from: 0, to: max(0.001, min(1, progress)))
                .stroke(t.accent, style: StrokeStyle(lineWidth: width, lineCap: .round)).rotationEffect(.degrees(-90))
        }
    }
}

struct WCheck: View {
    let done: Bool
    let t: Theme
    var body: some View {
        ZStack {
            Circle().strokeBorder(done ? t.accent : t.text.opacity(0.35), lineWidth: 1.5).background(Circle().fill(done ? t.accent : .clear))
            if done { Image(systemName: "checkmark").font(.system(size: 8, weight: .heavy)).foregroundStyle(t.onAccent) }
        }
        .frame(width: 16, height: 16)
    }
}

// MARK: Today

struct TodayWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "today", provider: PlannerProvider()) { e in
            TodayWidgetView(e: e).containerBackground(for: .widget) { WidgetBG(t: e.theme) }.widgetURL(URL(string: "planner://today"))
        }
        .configurationDisplayName("Today")
        .description("Your day at a glance: progress ring, next up and Top 3.")
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
    }
}

struct TodayWidgetView: View {
    @Environment(\.widgetFamily) private var family
    let e: PlannerEntry
    var body: some View {
        let t = e.theme, d = e.data, k = e.today
        let frac = d.scoreFraction(on: k)
        let next = d.nextUp(on: k, after: DateKey.minutesNow(e.date))
        let top = d.day(k).top3.filter { !$0.text.isEmpty }
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 0) {
                    WLabel(text: e.date.formatted(.dateTime.weekday(.wide)), t: t)
                    HStack(spacing: 4) {
                        Text(e.date.formatted(.dateTime.month(.abbreviated)).uppercased())
                        Text(e.date.formatted(.dateTime.day())).foregroundStyle(t.accent)
                    }
                    .font(Fonts.display(family == .systemSmall ? 34 : 44)).foregroundStyle(t.text)
                }
                Spacer(minLength: 0)
                ZStack {
                    WRing(progress: frac, t: t)
                    Text("\(Int(frac * 100))%").font(Fonts.display(15)).foregroundStyle(t.text)
                }
                .frame(width: family == .systemSmall ? 42 : 52, height: family == .systemSmall ? 42 : 52)
            }
            if let next {
                VStack(alignment: .leading, spacing: 1) {
                    WLabel(text: "Next up", t: t)
                    Text(next.title).font(Fonts.body(12, .semibold)).foregroundStyle(t.text).lineLimit(1)
                    if let tm = next.time { Text(DateKey.timeLabel(tm)).font(Fonts.label(10)).foregroundStyle(t.accent) }
                }
            } else if family == .systemSmall {
                Text(d.dayStatus(on: k)).font(Fonts.body(11)).foregroundStyle(t.muted)
            }
            if family != .systemSmall && !top.isEmpty {
                WLabel(text: "Top 3", t: t)
                ForEach(Array(top.enumerated()), id: \.offset) { _, s in
                    HStack(spacing: 6) {
                        WCheck(done: s.done, t: t)
                        Text(s.text).font(Fonts.body(11)).foregroundStyle(s.done ? t.muted : t.text).strikethrough(s.done).lineLimit(1)
                    }
                }
            }
            if family == .systemLarge {
                WLabel(text: "Today's plan", t: t).padding(.top, 4)
                ForEach(d.items(on: k).prefix(7)) { it in
                    Button(intent: ToggleItemIntent(itemId: it.id)) {
                        HStack(spacing: 6) {
                            WCheck(done: it.isDone(on: k), t: t)
                            Text(it.time.map(DateKey.timeLabel) ?? "—").font(Fonts.label(9)).foregroundStyle(t.muted).frame(width: 44, alignment: .leading)
                            Text(it.title).font(Fonts.body(11, .medium)).foregroundStyle(it.isDone(on: k) ? t.muted : t.text).strikethrough(it.isDone(on: k)).lineLimit(1)
                            Spacer(minLength: 0)
                        }
                    }
                    .buttonStyle(.plain)
                }
            }
            Spacer(minLength: 0)
        }
    }
}

// MARK: Water

struct WaterWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "water", provider: PlannerProvider()) { e in
            WaterWidgetView(e: e).containerBackground(for: .widget) { WidgetBG(t: e.theme) }
        }
        .configurationDisplayName("Water")
        .description("Tap + to log a glass.")
        .supportedFamilies([.systemSmall])
    }
}

struct WaterWidgetView: View {
    let e: PlannerEntry
    var body: some View {
        let t = e.theme, goal = max(1, e.data.prefs.waterGoal), n = e.data.day(e.today).water
        VStack(alignment: .leading, spacing: 6) {
            WLabel(text: "Water", t: t)
            HStack(alignment: .firstTextBaseline, spacing: 2) {
                Text("\(n)").font(Fonts.display(44)).foregroundStyle(t.text)
                Text("/\(goal)").font(Fonts.label(12)).foregroundStyle(t.muted)
            }
            GeometryReader { g in
                ZStack(alignment: .leading) {
                    Capsule().fill(t.text.opacity(0.12))
                    Capsule().fill(t.accent).frame(width: max(6, g.size.width * min(1, Double(n) / Double(goal))))
                }
            }
            .frame(height: 6)
            Spacer(minLength: 0)
            HStack {
                Button(intent: AddWaterIntent(delta: -1)) {
                    Image(systemName: "minus").font(.system(size: 12, weight: .bold)).frame(width: 30, height: 30)
                        .background(Circle().fill(t.text.opacity(0.1))).foregroundStyle(t.text)
                }
                .buttonStyle(.plain)
                Spacer()
                Button(intent: AddWaterIntent(delta: 1)) {
                    Image(systemName: "plus").font(.system(size: 14, weight: .bold)).frame(width: 38, height: 38)
                        .background(Circle().fill(t.accent)).foregroundStyle(t.onAccent)
                }
                .buttonStyle(.plain)
            }
        }
    }
}

// MARK: Habits

struct HabitsWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "habits", provider: PlannerProvider()) { e in
            HabitsWidgetView(e: e).containerBackground(for: .widget) { WidgetBG(t: e.theme) }
        }
        .configurationDisplayName("Habits")
        .description("Tick off today's habits.")
        .supportedFamilies([.systemMedium, .systemLarge])
    }
}

struct HabitsWidgetView: View {
    @Environment(\.widgetFamily) private var family
    let e: PlannerEntry
    var body: some View {
        let t = e.theme, k = e.today
        let due = e.data.liveHabits.filter { $0.isDue(on: k) }
        let done = due.filter { $0.doneDates.contains(k) }.count
        VStack(alignment: .leading, spacing: 7) {
            HStack {
                WLabel(text: "Habits", t: t)
                Spacer()
                Text("\(done)/\(due.count) today").font(Fonts.label(9)).foregroundStyle(t.muted)
            }
            if due.isEmpty { Text("No habits due today").font(Fonts.body(12)).foregroundStyle(t.muted) }
            ForEach(due.prefix(family == .systemLarge ? 10 : 4)) { h in
                Button(intent: ToggleHabitIntent(habitId: h.id)) {
                    HStack(spacing: 8) {
                        WCheck(done: h.doneDates.contains(k), t: t)
                        Text(h.name).font(Fonts.body(12, .semibold)).foregroundStyle(t.text).lineLimit(1)
                        Spacer(minLength: 0)
                        Text("\(h.streak(upTo: k))d").font(Fonts.label(9)).foregroundStyle(t.muted)
                    }
                }
                .buttonStyle(.plain)
            }
            Spacer(minLength: 0)
        }
    }
}

// MARK: Habit graph

struct HabitGraphWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "habitgraph", provider: PlannerProvider()) { e in
            HabitGraphView(e: e).containerBackground(for: .widget) { WidgetBG(t: e.theme) }
        }
        .configurationDisplayName("Habit graph")
        .description("Every day as a square, like GitHub: the brighter, the more habits you did.")
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
    }
}

struct HabitGraphView: View {
    @Environment(\.widgetFamily) private var family
    let e: PlannerEntry
    var body: some View {
        let t = e.theme, k = e.today, d = e.data
        let weeks = family == .systemSmall ? 9 : 20
        let first = DateKey.add(-7 * (weeks - 1), to: DateKey.weekStart(k))
        let cols = (0..<weeks).map { w in (0..<7).map { DateKey.add(w * 7 + $0, to: first) } }
        let checks = d.liveHabits.reduce(0) { n, h in n + h.doneDates.filter { $0 >= first && $0 <= k }.count }
        VStack(alignment: .leading, spacing: 7) {
            HStack {
                WLabel(text: family == .systemSmall ? "Habits" : "Habit graph", t: t)
                Spacer()
                Text("\(checks) check-ins").font(Fonts.label(9)).foregroundStyle(t.muted)
            }
            HeatGrid(cols: cols, today: k, t: t, gap: family == .systemSmall ? 2.5 : 3) { d.habitLevel(on: $0) }
                .frame(maxHeight: family == .systemLarge ? 120 : .infinity)
            if family != .systemSmall {
                HStack(spacing: 4) {
                    Text(DateKey.date(first)?.formatted(.dateTime.month(.abbreviated).day()) ?? "").font(Fonts.label(8)).foregroundStyle(t.muted)
                    Spacer()
                    Text("Less").font(Fonts.label(8)).foregroundStyle(t.muted)
                    ForEach(0..<5, id: \.self) { l in RoundedRectangle(cornerRadius: 2).fill(HeatGrid.shade(l, t)).frame(width: 8, height: 8) }
                    Text("More").font(Fonts.label(8)).foregroundStyle(t.muted)
                }
            }
            if family == .systemLarge {
                // one strip per habit: the last 3 weeks
                let recent = (0..<21).map { DateKey.add($0 - 20, to: k) }
                ForEach(d.liveHabits.prefix(6)) { h in
                    HStack(spacing: 6) {
                        Text(h.name).font(Fonts.body(11, .semibold)).foregroundStyle(t.text).lineLimit(1).frame(width: 96, alignment: .leading)
                        HStack(spacing: 2) {
                            ForEach(recent, id: \.self) { day in
                                RoundedRectangle(cornerRadius: 2)
                                    .fill(h.doneDates.contains(day) ? t.accent : t.text.opacity(h.isDue(on: day) ? 0.1 : 0.04))
                                    .aspectRatio(1, contentMode: .fit)
                            }
                        }
                        Text("\(h.streak(upTo: k))d").font(Fonts.label(9)).foregroundStyle(t.muted).frame(width: 26, alignment: .trailing)
                    }
                }
            }
            Spacer(minLength: 0)
        }
    }
}

/// Weeks as columns, Monday…Sunday down; future days are left empty.
struct HeatGrid: View {
    let cols: [[String]]
    let today: String
    let t: Theme
    var gap: CGFloat = 3
    let level: (String) -> Int
    static func shade(_ l: Int, _ t: Theme) -> Color { l == 0 ? t.text.opacity(0.09) : t.accent.opacity([0.3, 0.5, 0.75, 1][min(3, l - 1)]) }
    var body: some View {
        GeometryReader { g in
            let n = CGFloat(cols.count)
            let side = max(2, min((g.size.width - gap * (n - 1)) / n, (g.size.height - gap * 6) / 7))
            HStack(alignment: .top, spacing: gap) {
                ForEach(cols.indices, id: \.self) { c in
                    VStack(spacing: gap) {
                        ForEach(cols[c], id: \.self) { day in
                            RoundedRectangle(cornerRadius: side * 0.25)
                                .fill(day > today ? .clear : Self.shade(level(day), t))
                                .overlay { if day == today { RoundedRectangle(cornerRadius: side * 0.25).strokeBorder(t.text.opacity(0.7), lineWidth: 1) } }
                                .frame(width: side, height: side)
                        }
                    }
                }
            }
            .frame(width: g.size.width, height: g.size.height)
        }
    }
}

// MARK: Up next

struct UpNextWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "upnext", provider: PlannerProvider()) { e in
            UpNextView(e: e).containerBackground(for: .widget) { WidgetBG(t: e.theme) }.widgetURL(URL(string: "planner://week"))
        }
        .configurationDisplayName("Up next")
        .description("What's coming up today and tomorrow.")
        .supportedFamilies([.systemMedium, .systemLarge])
    }
}

struct UpNextView: View {
    @Environment(\.widgetFamily) private var family
    let e: PlannerEntry
    var body: some View {
        let t = e.theme, k = e.today, now = DateKey.minutesNow(e.date)
        let tomorrow = DateKey.add(1, to: k)
        let today = e.data.items(on: k).filter { !$0.isDone(on: k) && ($0.time ?? 24 * 60) >= now || (!$0.isDone(on: k) && $0.time == nil) }
        let next = e.data.items(on: tomorrow)
        let limit = family == .systemLarge ? 12 : 4
        let rows: [(String, PlanItem)] = (today.map { ("Today", $0) } + next.map { ("Tomorrow", $0) }).prefix(limit).map { $0 }
        VStack(alignment: .leading, spacing: 6) {
            WLabel(text: "Up next", t: t)
            if rows.isEmpty { Text("Nothing coming up").font(Fonts.body(12)).foregroundStyle(t.muted) }
            ForEach(Array(rows.enumerated()), id: \.offset) { i, r in
                if i == 0 || rows[i - 1].0 != r.0 {
                    Text(r.0.uppercased()).font(Fonts.label(8)).tracking(1.2).foregroundStyle(r.0 == "Today" ? t.accent : t.muted)
                }
                HStack(spacing: 8) {
                    Text(r.1.time.map(DateKey.timeLabel) ?? "any").font(Fonts.label(10)).foregroundStyle(t.muted).frame(width: 50, alignment: .leading)
                    Text(r.1.title).font(Fonts.body(12, .semibold)).foregroundStyle(t.text).lineLimit(1)
                }
            }
            Spacer(minLength: 0)
        }
    }
}
