import SwiftUI

enum Cards {
    static let defaults = ["today", "dump", "top3", "plan", "water", "sleep", "move", "habits", "reading", "checkin", "list", "streaks", "oneline", "projects", "record"]
    static let names: [String: String] = [
        "today": "Today", "dump": "Clear your head", "top3": "Top 3", "plan": "Today's plan", "water": "Water", "sleep": "Sleep",
        "move": "Move", "habits": "Habits", "reading": "Reading", "checkin": "Check-in", "list": "The List", "streaks": "Streaks",
        "oneline": "One line a day", "projects": "Projects", "record": "Day record",
    ]
    static func span(_ id: String, columns: Int) -> Int {
        switch id {
        case "today": min(2, columns)
        case "habits", "oneline": columns >= 3 ? 2 : 1
        default: 1
        }
    }

    /// Saved order, then any card not yet in it (new built-ins, new trackers).
    static func ordered(_ d: PlannerData) -> [String] {
        let all = defaults + d.liveTrackers.map { "tracker:\($0.id)" }
        var out = d.prefs.cardOrder.filter(all.contains)
        out += all.filter { !out.contains($0) }
        return out
    }

    /// Default layout: fixed mode, default order, nothing hidden, no floating spots.
    static func resetLayout(_ p: inout Prefs) {
        p.layoutMode = "fixed"; p.cardOrder = []; p.hiddenCards = []; p.cardPositions = [:]
    }

    static func name(_ id: String, _ d: PlannerData) -> String {
        if id.hasPrefix("tracker:") { return d.liveTrackers.first { "tracker:\($0.id)" == id }?.name ?? "Custom card" }
        return names[id] ?? id
    }
}

struct TodayView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var showAddTracker = false
    // Arranging is a local, per-window mode: cards only move while it is on.
    @State private var editing = false
    @State private var dragId: String?
    @State private var dragOffset: CGSize = .zero
    @State private var dropTarget: String?
    @State private var frames: [String: CGRect] = [:]
    @State private var gridWidth: CGFloat = 0

    private var floating: Bool { model.data.prefs.layoutMode == "floating" }
    private let gap: CGFloat = 14

    var body: some View {
        GeometryReader { geo in
            let cols = geo.size.width >= 1300 ? 4 : geo.size.width >= 980 ? 3 : geo.size.width >= 600 ? 2 : 1   // 1 on a phone
            let ids = Cards.ordered(model.data).filter { !model.data.prefs.hiddenCards.contains($0) }
            let layout = floating ? AnyLayout(FloatingLayout(columns: cols, spacing: gap, stored: model.data.prefs.cardPositions))
                                  : AnyLayout(Masonry(columns: cols, spacing: gap))
            ScrollView {
                VStack(alignment: .trailing, spacing: 12) {
                    DayNav().frame(maxWidth: .infinity, alignment: .leading)
                    ArrangeBar(editing: $editing, floating: floating, setFloating: { setFloating($0, cols: cols) }, reset: reset)
                    layout {
                        ForEach(ids, id: \.self) { id in
                            card(id)
                                .allowsHitTesting(!editing)
                                .onGeometryChange(for: CGRect.self) { $0.frame(in: .named("today")) } action: { if dragId != id { frames[id] = $0 } }
                                .overlay { if editing { editOverlay(id, cols: cols) } }
                                .offset(dragId == id ? dragOffset : .zero)
                                .zIndex(dragId == id ? 1 : 0)
                                .span(Cards.span(id, columns: cols))
                                .layoutValue(key: CardIDKey.self, value: id)
                        }
                        if !editing {
                            AddCardTile { showAddTracker = true }.layoutValue(key: CardIDKey.self, value: "add")
                        }
                    }
                    .coordinateSpace(.named("today"))
                    .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { gridWidth = $0 }
                }
                .padding(.horizontal, sidePadding).padding(.bottom, 28)
            }
            .scrollIndicators(.never)
        }
        .sheet(isPresented: $showAddTracker) { TrackerEditor(tracker: Tracker()) }
    }

    /// While arranging, each card is covered by a drag surface so its buttons and fields stay untouched.
    func editOverlay(_ id: String, cols: Int) -> some View {
        let target = dropTarget == id
        return RoundedRectangle(cornerRadius: t.corner, style: .continuous)
            .strokeBorder(t.accent.opacity(target ? 1 : 0.6), style: StrokeStyle(lineWidth: target ? 3 : 1.5, dash: target ? [] : [7, 5]))
            .background(t.accent.opacity(dragId == id ? 0.12 : 0.04), in: RoundedRectangle(cornerRadius: t.corner, style: .continuous))
            .overlay(alignment: .topTrailing) {
                Image(systemName: "arrow.up.and.down.and.arrow.left.and.right")
                    .font(.system(size: 11, weight: .bold)).foregroundStyle(t.accent).padding(12)
            }
            .contentShape(RoundedRectangle(cornerRadius: t.corner, style: .continuous))
            #if os(macOS)
            .onHover { inside in if inside { NSCursor.openHand.push() } else { NSCursor.pop() } }
            #endif
            .gesture(
                DragGesture(minimumDistance: 3, coordinateSpace: .named("today"))
                    .onChanged { v in
                        dragId = id
                        dragOffset = v.translation
                        dropTarget = floating ? nil : frames.first { $0.key != id && $0.value.contains(v.location) }?.key
                    }
                    .onEnded { v in drop(id, translation: v.translation, at: v.location, cols: cols) }
            )
            .accessibilityElement()
            .accessibilityLabel("Move \(Cards.name(id, model.data))")
    }

    func drop(_ id: String, translation: CGSize, at location: CGPoint, cols: Int) {
        defer { dragId = nil; dragOffset = .zero; dropTarget = nil }
        if !floating {
            guard let target = frames.first(where: { $0.key != id && $0.value.contains(location) })?.key else { return }
            let order = CardOrder.swap(Cards.ordered(model.data), id, with: target)
            withAnimation(.snappy) { model.updatePrefs { $0.cardOrder = order } }
            return
        }
        guard let f = frames[id], gridWidth > 0 else { return }
        var stored = snapshot()
        stored[id] = CardPos(x: (f.minX + translation.width) / gridWidth, y: max(0, f.minY + translation.height))
        saveFloating(stored, cols: cols, first: id)
    }

    /// What is on screen now, as stored spots.
    func snapshot() -> [String: CardPos] {
        frames.filter { visible.contains($0.key) }.mapValues { CardPos(x: $0.minX / max(gridWidth, 1), y: $0.minY) }
    }

    var visible: [String] { Cards.ordered(model.data).filter { !model.data.prefs.hiddenCards.contains($0) } }

    /// Settle every card (the dropped one first, so it keeps its spot) and save spots plus the matching reading order.
    func saveFloating(_ stored: [String: CardPos], cols: Int, first: String?) {
        let items = visible.map { FloatLayout.Item(id: $0, span: Cards.span($0, columns: cols), height: Double(frames[$0]?.height ?? 200)) }
        let rects = FloatLayout.layout(items, stored: stored, width: gridWidth, cols: cols, gap: gap, first: first)
        let reading = FloatLayout.order(rects)
        let order = reading + Cards.ordered(model.data).filter { !reading.contains($0) }
        withAnimation(.snappy) {
            model.updatePrefs { p in
                p.cardPositions = rects.mapValues { CardPos(x: $0.minX / gridWidth, y: $0.minY) }
                p.cardOrder = order
            }
        }
    }

    /// Switching to floating keeps cards exactly where they are now.
    func setFloating(_ on: Bool, cols: Int) {
        if on {
            let stored = snapshot()
            model.updatePrefs { $0.layoutMode = "floating"; $0.cardPositions = stored }
        } else {
            withAnimation(.snappy) { model.updatePrefs { $0.layoutMode = "fixed" } }
        }
    }

    func reset() {
        withAnimation(.snappy) { model.updatePrefs { Cards.resetLayout(&$0) } }
    }

    @ViewBuilder func card(_ id: String) -> some View {
        switch id {
        case "today": HeroCard()
        case "dump": DumpCard()
        case "top3": Top3Card()
        case "plan": PlanCard()
        case "water": WaterCard()
        case "sleep": SleepCard()
        case "move": MoveCard()
        case "habits": HabitsCard()
        case "reading": ReadingCard()
        case "checkin": CheckInCard()
        case "list": ListCard()
        case "streaks": StreaksCard()
        case "oneline": OneLineCard()
        case "projects": ProjectsCard()
        case "record": RecordCard()
        default:
            if id.hasPrefix("tracker:"), let tr = model.data.liveTrackers.first(where: { "tracker:\($0.id)" == id }) {
                TrackerCard(tracker: tr)
            }
        }
    }
}

/// The small Arrange button; while arranging: Fixed / Floating, Reset, Done.
struct ArrangeBar: View {
    @Environment(\.theme) private var t
    @Binding var editing: Bool
    let floating: Bool
    let setFloating: (Bool) -> Void
    let reset: () -> Void

    var body: some View {
        HStack(spacing: 10) {
            if editing {
                Text(floating ? "Drag a card anywhere. Cards never overlap." : "Drop a card on another to swap places. The rest auto-arrange.")
                    .font(Fonts.body(11)).foregroundStyle(t.muted)
                Picker("Layout", selection: Binding(get: { floating }, set: setFloating)) {
                    Text("Fixed").tag(false)
                    Text("Floating").tag(true)
                }
                .pickerStyle(.segmented).labelsHidden().frame(width: 160)
                Button("Reset", action: reset).buttonStyle(.plain).font(Fonts.body(12, .semibold)).foregroundStyle(t.muted)
                    .help("Back to the default layout")
                Button { withAnimation(.snappy) { editing = false } } label: {
                    Text("Done").font(Fonts.body(12, .semibold)).padding(.horizontal, 14).padding(.vertical, 6)
                        .background(t.accent, in: Capsule()).foregroundStyle(t.onAccent)
                }.buttonStyle(.plain)
            } else {
                Button { withAnimation(.snappy) { editing = true } } label: {
                    Label("Arrange", systemImage: "square.grid.2x2").font(Fonts.body(11, .semibold))
                        .padding(.horizontal, 10).padding(.vertical, 5)
                        .background(t.text.opacity(0.07), in: Capsule()).foregroundStyle(t.muted)
                }
                .buttonStyle(.plain).help("Rearrange the Today cards")
            }
        }
    }
}

struct AddCardTile: View {
    @Environment(\.theme) private var t
    let action: () -> Void
    var body: some View {
        Button(action: action) {
            VStack(spacing: 6) {
                Image(systemName: "plus").font(.system(size: 16, weight: .bold))
                Text("Add a custom card").font(Fonts.body(12, .semibold))
                Text("Checklist, counter, number or note — daily, weekly or monthly").font(Fonts.body(10)).foregroundStyle(t.muted)
                    .multilineTextAlignment(.center)
            }
            .foregroundStyle(t.text.opacity(0.8))
            .frame(maxWidth: .infinity).padding(22)
            .background(RoundedRectangle(cornerRadius: t.corner, style: .continuous)
                .strokeBorder(t.text.opacity(0.18), style: StrokeStyle(lineWidth: 1.2, dash: [5, 5])))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

// MARK: Hero

struct HeroCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t

    var body: some View {
        let d = model.data, k = model.day, now = model.now
        let frac = d.scoreFraction(on: k)
        let year = DateKey.cal.component(.year, from: now)
        let daysLeft = DateKey.daysBetween(k, String(format: "%04d-01-01", year + 1))
        let dayOfYear = DateKey.cal.ordinality(of: .day, in: .year, for: now) ?? 1
        let daysInYear = DateKey.cal.range(of: .day, in: .year, for: now)?.count ?? 365
        let next = d.nextUp(on: k, after: DateKey.minutesNow(now))

        Card(title: "", icon: "", hero: true) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 0) {
                    Text(now.formatted(.dateTime.weekday(.wide)).uppercased()).font(Fonts.label(11)).tracking(2).foregroundStyle(t.text.opacity(0.7))
                    HStack(spacing: 10) {
                        Text(now.formatted(.dateTime.month(.abbreviated)).uppercased())
                        Text(now.formatted(.dateTime.day())).foregroundStyle(t.accent)
                    }
                    .font(Fonts.display(92))
                    .minimumScaleFactor(0.5).lineLimit(1)
                }
                Spacer()
                ZStack {
                    Ring(progress: frac, lineWidth: 9)
                    VStack(spacing: 0) {
                        HStack(alignment: .firstTextBaseline, spacing: 1) {
                            Text("\(Int((frac * 100).rounded()))").font(Fonts.display(30))
                            Text("%").font(Fonts.label(11)).foregroundStyle(t.muted)
                        }
                        Text("today").font(Fonts.label(9)).foregroundStyle(t.muted)
                    }
                }
                .frame(width: 92, height: 92)
                .padding(.top, 8)
            }
            Text(greeting(now) + (d.profile.name.isEmpty ? "." : ", \(d.profile.name)."))
                .font(Fonts.body(17, .semibold))
            Text(next.map { "Next up: \($0.title)" + ($0.time.map { " at \(DateKey.timeLabel($0))." } ?? ".") }
                 ?? d.dayStatus(on: k))
                .font(Fonts.body(12)).foregroundStyle(t.text.opacity(0.7))
            Spacer(minLength: 6)
            HStack {
                Text(verbatim: "\(daysLeft) days to \(year + 1)")
                Spacer()
                Text(now.formatted(.dateTime.month(.wide).year()))
            }
            .font(Fonts.label(10)).foregroundStyle(t.text.opacity(0.65))
            Bar(progress: Double(dayOfYear) / Double(daysInYear))
        }
        .accessibilityElement(children: .combine)
    }

    func greeting(_ d: Date) -> String {
        let h = DateKey.cal.component(.hour, from: d)
        return h < 12 ? "Good morning" : h < 17 ? "Good afternoon" : "Good evening"
    }
}

struct Bar: View {
    @Environment(\.theme) private var t
    var progress: Double
    var height: CGFloat = 5
    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .leading) {
                Capsule().fill(t.text.opacity(0.12))
                Capsule().fill(LinearGradient(colors: [t.accent.opacity(0.7), t.accent], startPoint: .leading, endPoint: .trailing))
                    .frame(width: max(height, g.size.width * min(1, max(0, progress))))
                    .shadow(color: t.accent.opacity(0.5), radius: 4)
            }
        }
        .frame(height: height)
        .animation(.spring(duration: 0.4), value: progress)
    }
}

// MARK: Clear your head

struct DumpCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @AppStorage("dumpDraft") private var draft = ""
    @FocusState private var focused: Bool
    @State private var result = ""

    let examples = ["call Mom sat 10am", "gym every mon wed fri 7am", "buy flowers"]

    var body: some View {
        Card(title: "Clear your head", icon: "brain.head.profile", trailing: { Text("one thought per line") }) {
            TextEditor(text: $draft)
                .font(Fonts.body(13))
                .scrollContentBackground(.hidden)
                .focused($focused)
                .frame(minHeight: 92)
                .padding(8)
                .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(t.faint))
                .overlay(alignment: .topLeading) {
                    if draft.isEmpty {
                        Text("dentist tue 4pm\ngym every mon wed fri 7am\nbuy flowers")
                            .font(Fonts.body(13)).foregroundStyle(t.muted.opacity(0.7))
                            .padding(.horizontal, 13).padding(.vertical, 8)
                            .allowsHitTesting(false)
                    }
                }
                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(t.stroke))
            HStack(spacing: 8) {
                RoundIconButton(icon: "mic.fill", label: "Dictate") {
                    focused = true
                    #if os(macOS)
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
                        NSApp.sendAction(Selector(("startDictation:")), to: nil, from: nil)
                    }
                    #endif   // iPhone: the keyboard's own mic button dictates
                }
                ScrollView(.horizontal) {
                    HStack(spacing: 6) {
                        ForEach(examples, id: \.self) { ex in
                            Chip(text: ex) { draft += (draft.isEmpty || draft.hasSuffix("\n") ? "" : "\n") + ex }
                        }
                    }
                }
                .scrollIndicators(.never)
                AccentButton(title: "Sort it", icon: "arrow.right") { sort() }
                    .keyboardShortcut(.return, modifiers: .command)
                    .disabled(draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            if !result.isEmpty {
                Text(result).font(Fonts.body(11)).foregroundStyle(t.accent).transition(.opacity)
            }
        }
    }

    func sort() {
        var plan = 0, list = 0
        for line in draft.split(separator: "\n") {
            guard let p = model.addEntry(String(line)) else { continue }
            if p.kind == .item { plan += 1 } else { list += 1 }
        }
        draft = ""
        withAnimation { result = "Sorted: \(plan) into your plan, \(list) into The List." }
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) { withAnimation { result = "" } }
    }
}

// MARK: Top 3

struct Top3Card: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t

    var body: some View {
        let k = model.day
        let slots = model.data.day(k).top3
        let filled = slots.filter { !$0.text.isEmpty }
        Card(title: "Top 3", icon: "flag.fill", trailing: { Text("\(filled.filter(\.done).count)/\(max(filled.count, 3))") }) {
            ForEach(0..<3, id: \.self) { i in
                let s = i < slots.count ? slots[i] : Top3Slot()
                HStack(spacing: 10) {
                    CheckCircle(done: s.done) {
                        model.updateDay(k) { d in pad(&d); d.top3[i].done.toggle() }
                    }
                    .disabled(s.text.isEmpty)
                    InlineField(placeholder: "Priority \(i + 1)", value: s.text) { v in
                        model.updateDay(k) { d in pad(&d); d.top3[i].text = v }
                    }
                    .strikethrough(s.done, color: t.muted)
                    .opacity(s.done ? 0.5 : 1)
                }
                .padding(.vertical, 4)
                if i < 2 { Divider().overlay(t.stroke) }
            }
        }
    }

    func pad(_ d: inout DayLog) { while d.top3.count < 3 { d.top3.append(Top3Slot()) } }
}

// MARK: Today's plan

struct PlanCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var editing: PlanItem?

    var body: some View {
        let k = model.day
        let items = model.data.items(on: k)
        let sections: [(String, [PlanItem])] = [
            ("Anytime", items.filter { $0.time == nil }),
            ("Morning", items.filter { ($0.time ?? -1) >= 0 && $0.time! < 720 }),
            ("Afternoon", items.filter { ($0.time ?? -1) >= 720 && $0.time! < 1020 }),
            ("Evening", items.filter { ($0.time ?? -1) >= 1020 }),
        ].filter { !$0.1.isEmpty }
        let nowMin = DateKey.minutesNow(model.now)
        let nextId = model.data.nextUp(on: k, after: nowMin)?.id

        Card(title: "Today's plan", icon: "list.bullet.rectangle", trailing: {
            Text("\(items.filter { $0.isDone(on: k) }.count) of \(items.count)")
        }) {
            if items.isEmpty {
                Text("Your day is clear. Add something below — try “lunch with Sam 1pm”.")
                    .font(Fonts.body(12)).foregroundStyle(t.muted).padding(.vertical, 6)
            }
            VStack(alignment: .leading, spacing: 4) {
                ForEach(sections, id: \.0) { title, list in
                    Text(title.uppercased()).font(Fonts.label(9)).tracking(1.5).foregroundStyle(t.muted).padding(.top, 6)
                    ForEach(list) { it in
                        PlanRow(item: it, day: k, isNext: it.id == nextId) { editing = it }
                    }
                }
            }
            EntryField(placeholder: "Add to today: lunch with Sam 1pm") { model.addEntry($0, defaultDate: k, forceItem: true) }
        }
        .sheet(item: $editing) { ItemEditor(item: $0) }
    }
}

struct PlanRow: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    let item: PlanItem
    let day: String
    var isNext = false
    var onEdit: () -> Void

    var body: some View {
        let done = item.isDone(on: day)
        HStack(alignment: .top, spacing: 10) {
            Text(item.time.map(DateKey.timeLabel) ?? "—")
                .font(Fonts.label(10)).foregroundStyle(t.muted)
                .frame(width: 54, alignment: .trailing).padding(.top, 2)
            Circle()
                .fill(done ? t.text.opacity(0.35) : (isNext ? t.accent : .clear))
                .overlay(Circle().strokeBorder(done ? .clear : t.accent, lineWidth: 1.5))
                .frame(width: 8, height: 8).padding(.top, 5)
                .shadow(color: isNext ? t.accent : .clear, radius: 5)
            VStack(alignment: .leading, spacing: 1) {
                Text(item.title).font(Fonts.body(13, .semibold))
                    .strikethrough(done, color: t.muted).foregroundStyle(done ? t.muted : t.text)
                let sub = [item.duration.map(DateKey.durationLabel), item.repeatDays.isEmpty ? nil : "repeats",
                           item.alarm.map { $0 == 0 ? "⏰ alarm" : "⏰ \(DateKey.durationLabel($0)) before" }].compactMap { $0 }
                if !sub.isEmpty {
                    Text(sub.joined(separator: " · ")).font(Fonts.body(10)).foregroundStyle(t.muted)
                }
            }
            Spacer()
            CheckCircle(done: done) { model.toggleItem(item.id, on: day) }
        }
        .padding(.vertical, 3)
        .contentShape(Rectangle())
        .onTapGesture(count: 2, perform: onEdit)
        .contextMenu {
            Button("Edit…", action: onEdit)
            Button(done ? "Mark not done" : "Mark done") { model.toggleItem(item.id, on: day) }
            Divider()
            Button("Delete", role: .destructive) { model.delete(\.items, item.id) }
        }
    }
}
