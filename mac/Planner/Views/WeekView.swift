import SwiftUI
import AppKit

/// An event being dragged: the item, where its block started (grid coordinates), the pointer's travel and the drop slot.
private struct EventDrag: Equatable {
    var item: PlanItem
    var day: String
    var origin: CGPoint          // block's top-left in the week grid
    var size: CGSize
    var offset: CGSize
    var target: (day: String, minutes: Int)?
    var id: String { item.id }
    static func == (a: EventDrag, b: EventDrag) -> Bool {
        a.id == b.id && a.offset == b.offset && a.target?.day == b.target?.day && a.target?.minutes == b.target?.minutes
    }
}

struct WeekView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var weekStart = DateKey.weekStart(DateKey.today)
    @State private var editing: PlanItem?
    @State private var drag: EventDrag?
    @State private var gridWidth: CGFloat = 0
    @State private var keyMonitor: Any?

    let hourH: CGFloat = 52
    let gutter: CGFloat = 52

    var body: some View {
        let k = model.today
        let days = (0..<7).map { DateKey.add($0, to: weekStart) }
        // In another week, weekday words resolve inside that week.
        let ref = weekStart > k ? weekStart : (DateKey.add(6, to: weekStart) < k ? weekStart : k)

        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 12) {
                Text(rangeTitle(days)).font(Fonts.display(46)).lineLimit(1).minimumScaleFactor(0.6)
                RoundIconButton(icon: "chevron.left", label: "Previous week") { weekStart = DateKey.add(-7, to: weekStart) }
                Button("This week") { weekStart = DateKey.weekStart(k) }
                    .buttonStyle(.plain).font(Fonts.body(12, .semibold))
                    .padding(.horizontal, 12).padding(.vertical, 6)
                    .background(Capsule().fill(t.faint)).overlay(Capsule().strokeBorder(t.stroke))
                    .keyboardShortcut("t", modifiers: [.command, .shift])
                RoundIconButton(icon: "chevron.right", label: "Next week") { weekStart = DateKey.add(7, to: weekStart) }
                let clashes = days.reduce(0) { $0 + model.data.collisions(on: $1).count }
                if clashes > 0 {
                    Label("\(clashes) in collision", systemImage: "exclamationmark.triangle.fill")
                        .font(Fonts.body(12, .semibold)).foregroundStyle(.red)
                        .padding(.horizontal, 10).padding(.vertical, 5)
                        .background(Capsule().fill(Color.red.opacity(0.14)))
                        .help("Drag one of the red events to a free time")
                }
                if !model.moveUndo.isEmpty {
                    Button { withAnimation(.snappy) { model.undoMove() } } label: {
                        Label("Undo", systemImage: "arrow.uturn.backward").font(Fonts.body(12, .semibold))
                            .padding(.horizontal, 12).padding(.vertical, 6)
                            .background(Capsule().fill(t.accent.opacity(0.18))).overlay(Capsule().strokeBorder(t.accent.opacity(0.5)))
                    }
                    .buttonStyle(.plain).help("Undo the last move (⌘Z)")
                }
                Spacer(minLength: 20)
                EntryField(placeholder: "Type it like you would say it: dentist tue 4pm") { text in
                    model.addEntry(text, ref: ref, defaultDate: ref, forceItem: true)
                }
                .frame(maxWidth: 380)
            }
            upcoming(k)
            grid(days, today: k)
        }
        .padding(20)
        .background(CardBackground(hero: true))
        .padding(.horizontal, 22).padding(.bottom, 22)
        .sheet(item: $editing) { ItemEditor(item: $0) }
        .onAppear(perform: installUndoKey)
        .onDisappear { if let m = keyMonitor { NSEvent.removeMonitor(m); keyMonitor = nil } }
    }

    /// ⌘Z undoes the last move, except while a text field is being edited (then it undoes typing as usual).
    func installUndoKey() {
        guard keyMonitor == nil else { return }
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [model] e in
            let typing = NSApp.keyWindow?.firstResponder is NSText
            if e.modifierFlags.intersection(.deviceIndependentFlagsMask) == .command, e.charactersIgnoringModifiers == "z",
               !typing, !model.moveUndo.isEmpty {
                withAnimation(.snappy) { model.undoMove() }
                return nil
            }
            return e
        }
    }

    func rangeTitle(_ days: [String]) -> String {
        guard let a = DateKey.date(days[0]), let b = DateKey.date(days[6]) else { return "" }
        let f = DateFormatter()
        f.dateFormat = "MMM d"
        let sameMonth = days[0].prefix(7) == days[6].prefix(7)
        let right = sameMonth ? String(DateKey.cal.component(.day, from: b)) : f.string(from: b)
        return "\(f.string(from: a)) – \(right)".uppercased()
    }

    /// Next few things coming up, as chips.
    func upcoming(_ k: String) -> some View {
        var chips: [(String, PlanItem)] = []
        var day = k
        for _ in 0..<21 where chips.count < 5 {
            for it in model.data.items(on: day) where !it.isDone(on: day) && !chips.contains(where: { $0.1.id == it.id }) {
                if day == k, let tm = it.time, tm < DateKey.minutesNow(model.now) { continue }
                let when = day == k ? "today" : DateKey.weekdayShort[DateKey.weekday(day) - 1].lowercased()
                let rep = it.repeatDays.isEmpty ? "" : " · every " + (it.repeatDays.count == 7 ? "day" : it.repeatDays.map { DateKey.weekdayShort[$0 - 1].lowercased() }.joined(separator: " "))
                chips.append(("\(it.title.lowercased()) \(when)\(it.time.map { " " + DateKey.timeLabel($0) } ?? "")\(rep)", it))
                if chips.count >= 5 { break }
            }
            day = DateKey.add(1, to: day)
        }
        return HStack(spacing: 6) {
            if chips.isEmpty { Chip(text: "Nothing coming up — add something above") }
            ForEach(chips, id: \.1.id) { c in Chip(text: c.0) { editing = c.1 } }
        }
    }

    func grid(_ days: [String], today k: String) -> some View {
        VStack(spacing: 0) {
            // Day headers
            HStack(spacing: 0) {
                Color.clear.frame(width: gutter, height: 1)
                ForEach(days, id: \.self) { d in
                    VStack(spacing: 2) {
                        Text(DateKey.weekdayShort[DateKey.weekday(d) - 1].uppercased()).font(Fonts.label(10)).foregroundStyle(t.muted)
                        Text(DateKey.date(d)?.formatted(.dateTime.day()) ?? "").font(Fonts.display(30))
                            .foregroundStyle(d == k ? t.accent : t.text)
                    }
                    .frame(maxWidth: .infinity)
                }
            }
            .padding(.bottom, 8)
            // Untimed items
            let untimed = days.map { d in model.data.items(on: d).filter { $0.time == nil } }
            if untimed.contains(where: { !$0.isEmpty }) {
                HStack(alignment: .top, spacing: 0) {
                    Text("all day").font(Fonts.label(9)).foregroundStyle(t.muted).frame(width: gutter, alignment: .leading)
                    ForEach(days.indices, id: \.self) { i in
                        VStack(spacing: 3) {
                            ForEach(untimed[i]) { it in EventBlock(item: it, day: days[i], compact: true) { editing = it }.frame(height: 24) }
                        }
                        .padding(.horizontal, 3).frame(maxWidth: .infinity, alignment: .top)
                    }
                }
                .padding(.bottom, 8)
            }
            Divider().overlay(t.stroke)
            ScrollViewReader { proxy in
                ScrollView {
                    ZStack(alignment: .topLeading) {
                        // hour lines + labels
                        VStack(spacing: 0) {
                            ForEach(0..<24, id: \.self) { h in
                                HStack(alignment: .top, spacing: 0) {
                                    Text(DateKey.timeLabel(h * 60)).font(Fonts.label(10)).foregroundStyle(t.muted)
                                        .frame(width: gutter, alignment: .leading).offset(y: -6)
                                    Rectangle().fill(t.stroke).frame(height: 1)
                                }
                                .frame(height: hourH, alignment: .top)
                                .id(h)
                            }
                        }
                        HStack(spacing: 0) {
                            Color.clear.frame(width: gutter)
                            ForEach(days, id: \.self) { d in column(d, today: k, days: days) }
                        }
                        dragLayer(days: days)
                    }
                    .coordinateSpace(.named("weekgrid"))
                    .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { gridWidth = $0 }
                    .padding(.top, 8)
                }
                .scrollIndicators(.never)
                .onAppear { proxy.scrollTo(max(0, min(DateKey.minutesNow(model.now) / 60 - 2, 7)), anchor: .top) }
            }
        }
    }

    func column(_ d: String, today k: String, days: [String]) -> some View {
        let items = model.data.items(on: d).filter { $0.time != nil }
        let lanes = layoutLanes(items)
        let clashes = model.data.collisions(on: d)
        return GeometryReader { g in
            ZStack(alignment: .topLeading) {
                Rectangle().fill(d == k ? t.accent.opacity(0.07) : .clear)
                Rectangle().fill(t.stroke).frame(width: 1).frame(maxHeight: .infinity)
                ForEach(items) { it in
                    let (lane, count) = lanes[it.id] ?? (0, 1)
                    let w = (g.size.width - 6) / CGFloat(count)
                    let start = CGFloat(it.time ?? 0) / 60 * hourH
                    let h = max(26, CGFloat(it.duration ?? 45) / 60 * hourH - 3)
                    let moving = drag?.id == it.id && drag?.day == d
                    let x = 3 + CGFloat(lane) * w
                    // While dragging, the original stays put (dimmed) so the gesture keeps its view; the floating copy is in dragLayer.
                    EventBlock(item: it, day: d, compact: h < 40, collision: clashes.contains(it.id)) { editing = it }
                        .frame(width: w - 3, height: h)
                        .opacity(moving ? 0.28 : 1)
                        .offset(x: x, y: start + 1)
                        .gesture(
                            DragGesture(minimumDistance: 4, coordinateSpace: .named("weekgrid"))
                                .onChanged { v in
                                    if drag == nil { NSApp.keyWindow?.makeFirstResponder(nil) }   // so ⌘Z right after a drag undoes it
                                    let colX = gutter + CGFloat(days.firstIndex(of: d) ?? 0) * ((gridWidth - gutter) / 7)
                                    drag = EventDrag(item: it, day: d, origin: CGPoint(x: colX + x, y: start + 1), size: CGSize(width: w - 3, height: h),
                                                     offset: v.translation, target: target(it, from: d, start: start, v, days))
                                }
                                .onEnded { v in
                                    // Drop exactly where the slot was shown: no snap-back, no second animation.
                                    var tx = Transaction(); tx.disablesAnimations = true
                                    withTransaction(tx) {
                                        if let tg = target(it, from: d, start: start, v, days) { model.moveItem(it.id, from: d, to: tg.day, minutes: tg.minutes) }
                                        drag = nil
                                    }
                                }
                        )
                }
                if d == k {
                    let y = CGFloat(DateKey.minutesNow(model.now)) / 60 * hourH
                    ZStack(alignment: .leading) {
                        Rectangle().fill(t.accent).frame(height: 2)
                        Circle().fill(t.accent).frame(width: 9, height: 9).offset(x: -4)
                    }
                    .shadow(color: t.accent, radius: 4)
                    .offset(y: y - 1)
                    .allowsHitTesting(false)
                }
            }
            .contentShape(Rectangle())
            .onTapGesture(count: 2) { loc in
                let mins = min(23 * 60 + 30, max(0, Int(loc.y / hourH * 2) * 30))
                let it = PlanItem(title: "New event", date: d, time: mins, duration: 60)
                model.add(\.items, it)
                editing = it
            }
        }
        .frame(maxWidth: .infinity)
        .frame(height: hourH * 24)
    }

    /// The drag's visuals, above every column: a dashed drop slot that glides between 15-minute positions (labelled with the
    /// day and time it will land on) and the event itself, lifted, following the pointer across days.
    @ViewBuilder
    func dragLayer(days: [String]) -> some View {
        if let dr = drag {
            let colW = (gridWidth - gutter) / 7
            if let tg = dr.target, let i = days.firstIndex(of: tg.day) {
                let sy = CGFloat(tg.minutes) / 60 * hourH + 1
                RoundedRectangle(cornerRadius: 8)
                    .fill(t.accent.opacity(0.16))
                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(t.accent, style: StrokeStyle(lineWidth: 2, dash: [6, 4])))
                    .overlay(alignment: .topLeading) {
                        Text("\(DateKey.weekdayShort[DateKey.weekday(tg.day) - 1]) \(DateKey.timeLabel(tg.minutes))")
                            .font(Fonts.label(11)).foregroundStyle(t.onAccent)
                            .padding(.horizontal, 8).padding(.vertical, 3)
                            .background(Capsule().fill(t.accent)).fixedSize()
                            .offset(x: 4, y: sy < 26 ? dr.size.height + 4 : -24)
                    }
                    .frame(width: colW - 6, height: dr.size.height)
                    .offset(x: gutter + CGFloat(i) * colW + 3, y: sy)
                    .animation(.snappy(duration: 0.14), value: "\(tg.day) \(tg.minutes)")
                    .allowsHitTesting(false)
            }
            EventBlock(item: dr.item, day: dr.day, compact: dr.size.height < 40, collision: false) {}
                .frame(width: dr.size.width, height: dr.size.height)
                .scaleEffect(1.04)
                .shadow(color: .black.opacity(0.45), radius: 16, y: 8)
                .offset(x: dr.origin.x + dr.offset.width, y: dr.origin.y + dr.offset.height)
                .allowsHitTesting(false)
        }
    }

    /// Day under the pointer and the block's new start time (snapped exactly as the move will be).
    func target(_ it: PlanItem, from d: String, start: CGFloat, _ v: DragGesture.Value, _ days: [String]) -> (day: String, minutes: Int)? {
        let colW = (gridWidth - gutter) / 7
        guard colW > 0 else { return nil }
        let i = min(6, max(0, Int(((v.location.x - gutter) / colW).rounded(.down))))
        let minutes = Int(((start + v.translation.height) / hourH * 60).rounded())
        let moved = it.moved(from: d, to: days[i], minutes: minutes)
        return (days[i], moved.time ?? minutes)
    }

    /// Greedy lane assignment so overlapping events sit side by side. Returns id → (lane, lanes in its cluster).
    func layoutLanes(_ items: [PlanItem]) -> [String: (Int, Int)] {
        var result: [String: (Int, Int)] = [:]
        var cluster: [(PlanItem, Int)] = []
        var laneEnds: [Int] = []
        var clusterEnd = -1
        func flush() {
            let n = max(1, laneEnds.count)
            for (it, lane) in cluster { result[it.id] = (lane, n) }
            cluster = []; laneEnds = []
        }
        for it in items.sorted(by: { ($0.time ?? 0) < ($1.time ?? 0) }) {
            let s = it.time ?? 0, e = s + max(30, it.duration ?? 45)
            if s >= clusterEnd { flush() }
            if let free = laneEnds.firstIndex(where: { $0 <= s }) { laneEnds[free] = e; cluster.append((it, free)) }
            else { laneEnds.append(e); cluster.append((it, laneEnds.count - 1)) }
            clusterEnd = max(clusterEnd, e)
        }
        flush()
        return result
    }
}

struct EventBlock: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    let item: PlanItem
    let day: String
    var compact = false
    var collision = false
    var onEdit: () -> Void

    var body: some View {
        let done = item.isDone(on: day)
        let oneOff = item.repeatDays.isEmpty
        let shape = RoundedRectangle(cornerRadius: 8, style: .continuous)
        Button(action: onEdit) {
            VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 4) {
                    if collision { Image(systemName: "exclamationmark.triangle.fill").font(.system(size: 9, weight: .bold)).foregroundStyle(.red) }
                    Text(item.title).font(Fonts.body(12, .semibold)).lineLimit(compact ? 1 : 2)
                        .strikethrough(done, color: t.muted)
                }
                if !compact {
                    HStack(spacing: 6) {
                        if let tm = item.time { Text(DateKey.timeLabel(tm)).font(Fonts.label(9)).foregroundStyle(t.muted) }
                        if collision { Text("COLLISION").font(Fonts.label(8)).foregroundStyle(.red) }
                    }
                }
            }
            .foregroundStyle(done ? t.muted : t.text)
            .padding(.horizontal, 7).padding(.vertical, compact ? 3 : 5)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .background(shape.fill(oneOff && !done ? t.accent.opacity(0.22) : t.surface.opacity(0.95)))
            .overlay(alignment: .leading) {
                Rectangle().fill(done ? t.text.opacity(0.2) : (oneOff ? t.accent : t.text.opacity(0.45))).frame(width: 3)
            }
            .background(collision ? shape.fill(Color.red.opacity(0.16)) : nil)
            .clipShape(shape)
            .overlay(shape.strokeBorder(collision ? Color.red : (oneOff && !done ? t.accent.opacity(0.6) : t.stroke), lineWidth: collision ? 2 : 1))
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .contextMenu {
            Button(done ? "Mark not done" : "Mark done") { model.toggleItem(item.id, on: day) }
            Button("Edit…", action: onEdit)
            Divider()
            Button("Delete", role: .destructive) { model.delete(\.items, item.id) }
        }
        .help(collision ? "\(item.title) — collides with another event. Drag it to a free time." : item.title)
        .accessibilityLabel(collision ? "\(item.title), collision" : item.title)
    }
}
