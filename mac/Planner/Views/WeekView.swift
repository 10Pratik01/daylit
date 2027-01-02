import SwiftUI
#if os(macOS)
import AppKit
#endif

/// An event being dragged: the item, the occurrence picked up, the day under the pointer at pick-up, the block's frame then,
/// the pointer's travel and the drop slot. On drop, `landing` is where the lifted copy glides before the real block takes over.
private struct EventDrag: Equatable {
    var item: PlanItem
    var day: String
    var from: String
    var frame: CGRect
    var offset: CGSize = .zero
    var target: (day: String, minutes: Int)?
    var lifted = false
    var landing: CGRect?
    var id: String { item.id }
    static func == (a: EventDrag, b: EventDrag) -> Bool {
        a.id == b.id && a.offset == b.offset && a.lifted == b.lifted && a.landing == b.landing
            && a.target?.day == b.target?.day && a.target?.minutes == b.target?.minutes
    }
}

/// One block on the week grid: a multi-day item is placed once, from its first day in this week to its last.
struct Placed: Identifiable {
    let item: PlanItem
    let day: String
    let rect: CGRect
    var id: String { "\(item.id)|\(day)" }
}

struct WeekView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var weekStart = DateKey.weekStart(DateKey.today)
    @State private var editing: PlanItem?
    @State private var drag: EventDrag?
    @State private var resizing: PlanItem?      // live preview while a corner handle is dragged
    @State private var resizeBase: PlanItem?
    @State private var gridWidth: CGFloat = 0
    @State private var keyMonitor: Any?
    @State private var selected = DateKey.today      // the day shown on a phone
    #if os(iOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
    var phone: Bool { sizeClass == .compact }
    #else
    let phone = false
    #endif

    let hourH: CGFloat = 52
    let gutter: CGFloat = 52

    var body: some View {
        let k = model.today
        let week = (0..<7).map { DateKey.add($0, to: weekStart) }
        // a phone shows one day of the week at a time
        let days = phone ? [week.contains(selected) ? selected : (week.contains(k) ? k : week[0])] : week
        // In another week, weekday words resolve inside that week.
        let ref = phone ? days[0] : (weekStart > k ? weekStart : (DateKey.add(6, to: weekStart) < k ? weekStart : k))

        VStack(alignment: .leading, spacing: 14) {
            if phone {
                HStack(spacing: 8) {
                    Text(rangeTitle(week)).font(Fonts.display(30)).lineLimit(1).minimumScaleFactor(0.6)
                    Spacer(minLength: 4)
                    RoundIconButton(icon: "chevron.left", label: "Previous week") { weekStart = DateKey.add(-7, to: weekStart); selected = weekStart }
                    RoundIconButton(icon: "chevron.right", label: "Next week") { weekStart = DateKey.add(7, to: weekStart); selected = weekStart }
                }
                EntryField(placeholder: "dentist tue 4pm") { text in model.addEntry(text, ref: ref, defaultDate: ref, forceItem: true) }
                if !model.moveUndo.isEmpty {
                    Button { withAnimation(.snappy) { model.undoMove() } } label: { Label("Undo the last move", systemImage: "arrow.uturn.backward").font(Fonts.body(12, .semibold)) }
                }
            } else {
            HStack(spacing: 12) {
                Text(rangeTitle(week)).font(Fonts.display(46)).lineLimit(1).minimumScaleFactor(0.6)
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
            }
            upcoming(k)
            grid(days, week: week, today: k)
        }
        .padding(phone ? 12 : 20)
        .background(CardBackground(hero: true))
        .padding(.horizontal, phone ? 10 : 22).padding(.bottom, phone ? 10 : 22)
        .sheet(item: $editing) { ItemEditor(item: $0) }
        #if os(macOS)
        .onAppear(perform: installUndoKey)
        .onDisappear { if let m = keyMonitor { NSEvent.removeMonitor(m); keyMonitor = nil } }
        #endif
    }

    #if os(macOS)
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
    #endif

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

    var colW: CGFloat { max(0, (gridWidth - gutter) / (phone ? 1 : 7)) }
    /// Points per day for sideways drags: a column, or on a phone (one day shown) a seventh of the width.
    var dayStep: CGFloat { phone ? colW / 7 : colW }

    /// The data as drawn: while a corner handle is dragged, the item shows its new size.
    var shown: PlannerData {
        guard let r = resizing, let i = model.data.items.firstIndex(where: { $0.id == r.id }) else { return model.data }
        var d = model.data
        d.items[i] = r
        return d
    }

    func grid(_ days: [String], week: [String], today k: String) -> some View {
        let data = shown
        let allDay = allDayPlaced(days, data)
        let rows = Int(((allDay.map(\.rect.maxY).max() ?? 0) / 27).rounded(.up))
        let timed = timedPlaced(days, data)
        let clashes = Dictionary(uniqueKeysWithValues: days.map { ($0, data.collisions(on: $0)) })
        return VStack(spacing: 0) {
            // Day headers
            HStack(spacing: 0) {
                Color.clear.frame(width: phone ? 0 : gutter, height: 1)
                ForEach(phone ? week : days, id: \.self) { d in
                    VStack(spacing: 2) {
                        Text(DateKey.weekdayShort[DateKey.weekday(d) - 1].uppercased()).font(Fonts.label(10)).foregroundStyle(t.muted)
                        Text(DateKey.date(d)?.formatted(.dateTime.day()) ?? "").font(Fonts.display(phone ? 22 : 30))
                            .foregroundStyle(d == k ? t.accent : t.text)
                    }
                    .frame(maxWidth: .infinity).padding(.vertical, phone ? 4 : 0)
                    .background(RoundedRectangle(cornerRadius: 10).fill(phone && d == days[0] ? t.accent.opacity(0.18) : .clear))
                    .contentShape(Rectangle())
                    .onTapGesture { if phone { selected = d } }
                }
            }
            .padding(.bottom, 8)
            // Untimed items: one bar each, multi-day ones across their days
            if !allDay.isEmpty {
                HStack(alignment: .top, spacing: 0) {
                    Text("all day").font(Fonts.label(9)).foregroundStyle(t.muted).frame(width: gutter, alignment: .leading)
                    Spacer(minLength: 0)
                }
                .frame(height: CGFloat(rows) * 27, alignment: .top)
                .overlay(alignment: .topLeading) {
                    ZStack(alignment: .topLeading) {
                        ForEach(allDay) { p in
                            EventBlock(item: p.item, day: p.day, compact: true) { editing = p.item }
                                .frame(width: p.rect.width, height: p.rect.height)
                                .overlay(alignment: .trailing) { if p.item.repeatDays.isEmpty { resizeGrip(p.item, edge: true) } }
                                .offset(x: p.rect.minX, y: p.rect.minY)
                        }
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
                            ForEach(days, id: \.self) { d in column(d, today: k) }
                        }
                        // every timed block in one layer, so a multi-day block can run across columns
                        ZStack(alignment: .topLeading) {
                            ForEach(timed) { p in
                                let clash = p.item.isMultiDay ? days.contains { clashes[$0]?.contains(p.item.id) == true && p.item.occurs(on: $0) }
                                                               : clashes[p.day]?.contains(p.item.id) == true
                                let picked = drag?.id == p.item.id && (drag?.day == p.day || p.item.isMultiDay)
                                EventBlock(item: p.item, day: p.day, compact: p.rect.height < 40, collision: clash) { editing = p.item }
                                    .frame(width: p.rect.width, height: p.rect.height)
                                    .overlay(alignment: .bottomTrailing) { resizeGrip(p.item, edge: false) }
                                    // picked up: the original stays (dimmed) so the gesture keeps its view; once dropped it hides
                                    // until the lifted copy has landed on it
                                    .opacity(picked ? (drag?.landing == nil ? 0.28 : 0) : 1)
                                    .offset(x: p.rect.minX, y: p.rect.minY)
                                    .gesture(moveGesture(p, days))
                            }
                        }
                        nowLine(days, today: k)
                        dragLayer(days: days)
                        resizeLabel(days, data)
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

    func column(_ d: String, today k: String) -> some View {
        ZStack(alignment: .topLeading) {
            Rectangle().fill(d == k ? t.accent.opacity(0.07) : .clear)
            Rectangle().fill(t.stroke).frame(width: 1).frame(maxHeight: .infinity)
        }
        .contentShape(Rectangle())
        .onTapGesture(count: 2) { loc in
            let mins = min(23 * 60 + 30, max(0, Int(loc.y / hourH * 2) * 30))
            let it = PlanItem(title: "New event", date: d, time: mins, duration: 60)
            model.add(\.items, it)
            editing = it
        }
        .frame(maxWidth: .infinity)
        .frame(height: hourH * 24)
    }

    @ViewBuilder
    func nowLine(_ days: [String], today k: String) -> some View {
        if let i = days.firstIndex(of: k), colW > 0 {
            let y = CGFloat(DateKey.minutesNow(model.now)) / 60 * hourH
            ZStack(alignment: .leading) {
                Rectangle().fill(t.accent).frame(height: 2)
                Circle().fill(t.accent).frame(width: 9, height: 9).offset(x: -4)
            }
            .frame(width: colW)
            .shadow(color: t.accent, radius: 4)
            .offset(x: gutter + CGFloat(i) * colW, y: y - 1)
            .allowsHitTesting(false)
        }
    }

    // MARK: placing blocks

    /// Where a timed item sits: its lane in its (first) day's column; a multi-day item runs on to its last day in this week.
    func blockRect(_ it: PlanItem, on d: String, _ days: [String], _ data: PlannerData, lanes: [String: (Int, Int)]? = nil) -> CGRect? {
        guard let tm = it.time, colW > 0, let a = days.firstIndex(of: d) else { return nil }
        let b = it.isMultiDay ? (days.lastIndex { it.occurs(on: $0) } ?? a) : a
        let (lane, count) = (lanes ?? layoutLanes(data.items(on: d).filter { $0.time != nil }))[it.id] ?? (0, 1)
        let w = (colW - 6) / CGFloat(count)
        let x = gutter + CGFloat(a) * colW + 3 + CGFloat(lane) * w
        let right = it.isMultiDay ? gutter + CGFloat(b + 1) * colW - 3 : x + w - 3
        return CGRect(x: x, y: CGFloat(tm) / 60 * hourH + 1, width: right - x, height: max(26, CGFloat(it.duration ?? 45) / 60 * hourH - 3))
    }

    func timedPlaced(_ days: [String], _ data: PlannerData) -> [Placed] {
        var out: [Placed] = [], seen = Set<String>()
        for d in days {
            let timed = data.items(on: d).filter { $0.time != nil }
            let lanes = layoutLanes(timed)   // once per day, not once per block
            for it in timed {
                if it.isMultiDay, !seen.insert(it.id).inserted { continue }
                if let r = blockRect(it, on: d, days, data, lanes: lanes) { out.append(Placed(item: it, day: d, rect: r)) }
            }
        }
        return out
    }

    /// Untimed items as bars, packed into rows; a multi-day bar spans its days.
    func allDayPlaced(_ days: [String], _ data: PlannerData) -> [Placed] {
        guard colW > 0 else { return [] }
        var rowEnds: [Int] = [], out: [Placed] = [], seen = Set<String>()
        for (i, d) in days.enumerated() {
            for it in data.items(on: d) where it.time == nil {
                if it.isMultiDay, !seen.insert(it.id).inserted { continue }
                let b = it.isMultiDay ? (days.lastIndex { it.occurs(on: $0) } ?? i) : i
                let row = rowEnds.firstIndex { $0 < i } ?? { rowEnds.append(-1); return rowEnds.count - 1 }()
                rowEnds[row] = b
                out.append(Placed(item: it, day: d, rect: CGRect(x: gutter + CGFloat(i) * colW + 3, y: CGFloat(row) * 27,
                                                                 width: CGFloat(b - i + 1) * colW - 6, height: 24)))
            }
        }
        return out
    }

    func dayAt(_ x: CGFloat, _ days: [String]) -> String {
        days[min(days.count - 1, max(0, Int(((x - gutter) / max(1, colW)).rounded(.down))))]
    }

    // MARK: moving

    func moveGesture(_ p: Placed, _ days: [String]) -> some Gesture {
        DragGesture(minimumDistance: 4, coordinateSpace: .named("weekgrid"))
            .onChanged { v in
                if drag?.id != p.item.id {
                    #if os(macOS)
                    NSApp.keyWindow?.makeFirstResponder(nil)   // so ⌘Z right after a drag undoes it
                    #endif
                    drag = EventDrag(item: p.item, day: p.day, from: dayAt(v.startLocation.x, days), frame: p.rect)
                    withAnimation(.spring(duration: 0.22, bounce: 0.35)) { drag?.lifted = true }
                }
                guard let dr = drag, dr.landing == nil else { return }
                drag?.offset = v.translation
                drag?.target = target(p.item, from: dr.from, top: p.rect.minY, v, days)
            }
            .onEnded { v in
                guard let dr = drag, dr.id == p.item.id, dr.landing == nil else { return }
                let tg = target(p.item, from: dr.from, top: p.rect.minY, v, days)
                var tx = Transaction(); tx.disablesAnimations = true
                if let tg { withTransaction(tx) { model.moveItem(p.item.id, from: dr.from, to: tg.day, minutes: tg.minutes) } }
                // glide the lifted copy into the block's new place, then hand over to the real block
                let now = model.data.items.first { $0.id == p.item.id } ?? p.item
                let landDay = now.isMultiDay ? days.first { now.occurs(on: $0) } : (tg?.day ?? p.day)
                let land = landDay.flatMap { blockRect(now, on: $0, days, model.data) }
                    ?? dr.frame.offsetBy(dx: v.translation.width, dy: v.translation.height)
                withAnimation(.spring(duration: 0.3, bounce: 0.25)) {
                    drag?.item = now
                    drag?.day = landDay ?? dr.day   // the occurrence that stays hidden until the copy lands
                    drag?.landing = land
                    drag?.lifted = false
                }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.32) {
                    withTransaction(tx) { if drag?.id == p.item.id, drag?.landing != nil { drag = nil } }
                }
            }
    }

    /// Day under the pointer and the block's new start time (snapped exactly as the move will be).
    func target(_ it: PlanItem, from: String, top: CGFloat, _ v: DragGesture.Value, _ days: [String]) -> (day: String, minutes: Int)? {
        guard colW > 0 else { return nil }
        let to = dayAt(v.location.x, days)
        let minutes = Int(((top - 1 + v.translation.height) / hourH * 60).rounded())
        return (to, it.moved(from: from, to: to, minutes: minutes).time ?? minutes)
    }

    /// The drag's visuals, above every column: a dashed drop slot that glides between 15-minute positions (labelled with the
    /// day and time it will land on) and the event itself, lifted, following the pointer across days; on drop it settles in.
    @ViewBuilder
    func dragLayer(days: [String]) -> some View {
        if let dr = drag {
            if dr.landing == nil, let tg = dr.target {
                let m = dr.item.moved(from: dr.from, to: tg.day, minutes: tg.minutes)
                let cols = days.indices.filter { m.isMultiDay ? m.occurs(on: days[$0]) : days[$0] == tg.day }
                if let a = cols.first, let b = cols.last {
                    let sy = CGFloat(tg.minutes) / 60 * hourH + 1
                    let label = m.isMultiDay ? "\(DateKey.weekdayShort[DateKey.weekday(m.date ?? tg.day) - 1]) → \(DateKey.weekdayShort[DateKey.weekday(m.endDate ?? tg.day) - 1]) \(DateKey.timeLabel(tg.minutes))"
                                             : "\(DateKey.weekdayShort[DateKey.weekday(tg.day) - 1]) \(DateKey.timeLabel(tg.minutes))"
                    RoundedRectangle(cornerRadius: 8)
                        .fill(t.accent.opacity(0.16))
                        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(t.accent, style: StrokeStyle(lineWidth: 2, dash: [6, 4])))
                        .overlay(alignment: .topLeading) {
                            Text(label)
                                .font(Fonts.label(11)).foregroundStyle(t.onAccent)
                                .padding(.horizontal, 8).padding(.vertical, 3)
                                .background(Capsule().fill(t.accent)).fixedSize()
                                .offset(x: 4, y: sy < 26 ? dr.frame.height + 4 : -24)
                        }
                        .frame(width: CGFloat(b - a + 1) * colW - 6, height: dr.frame.height)
                        .offset(x: gutter + CGFloat(a) * colW + 3, y: sy)
                        .animation(.snappy(duration: 0.14), value: "\(tg.day) \(tg.minutes)")
                        .allowsHitTesting(false)
                        .transition(.opacity)
                }
            }
            let f = dr.landing ?? dr.frame.offsetBy(dx: dr.offset.width, dy: dr.offset.height)
            EventBlock(item: dr.item, day: dr.day, compact: f.height < 40, collision: false) {}
                .frame(width: f.width, height: f.height)
                .scaleEffect(dr.lifted ? 1.05 : 1)
                .rotationEffect(.degrees(dr.lifted ? -1.5 : 0))
                .shadow(color: .black.opacity(dr.lifted ? 0.5 : 0.12), radius: dr.lifted ? 18 : 3, y: dr.lifted ? 10 : 1)
                .offset(x: f.minX, y: f.minY)
                .allowsHitTesting(false)
        }
    }

    // MARK: resizing

    /// Corner handle (bottom right) like a window's: down/up changes the length in 15-minute steps, right/left the last day.
    /// All-day bars get it on the right edge (days only). Repeating items only change length.
    func resizeGrip(_ it: PlanItem, edge: Bool) -> some View {
        ResizeGrip(edge: edge, color: t.text)
            .gesture(
                DragGesture(minimumDistance: 1, coordinateSpace: .global)
                    .onChanged { v in
                        if resizeBase?.id != it.id { resizeBase = model.data.items.first { $0.id == it.id } ?? it }
                        guard let base = resizeBase else { return }
                        var n = base
                        if let tm = base.time, !edge {
                            let len = (Double(base.duration ?? 45) + Double(v.translation.height / hourH) * 60) / 15
                            n.duration = min(max(15, Int(len.rounded()) * 15), 24 * 60 - tm)
                        }
                        if base.repeatDays.isEmpty, let start = base.date, colW > 0 {
                            let end = DateKey.add(Int((v.translation.width / max(1, dayStep)).rounded()), to: base.endDate ?? start)
                            n.endDate = end > start ? end : nil
                        }
                        if n != resizing { resizing = n }
                    }
                    .onEnded { _ in
                        if let n = resizing { model.resizeItem(n.id, duration: n.duration, endDate: n.endDate) }
                        resizing = nil; resizeBase = nil
                    }
            )
    }

    /// While resizing a timed block: its new length (and last day) beside the handle.
    @ViewBuilder
    func resizeLabel(_ days: [String], _ data: PlannerData) -> some View {
        if let r = resizing, r.time != nil, let d = days.first(where: { r.occurs(on: $0) }), let f = blockRect(r, on: d, days, data) {
            let len = r.duration ?? 45
            let text = (len >= 60 ? "\(len / 60)h" + (len % 60 > 0 ? " \(len % 60)m" : "") : "\(len)m")
                + (r.isMultiDay ? " · until \(DateKey.weekdayShort[DateKey.weekday(r.endDate ?? d) - 1])" : "")
            Text(text).font(Fonts.label(11)).foregroundStyle(t.onAccent)
                .padding(.horizontal, 8).padding(.vertical, 3)
                .background(Capsule().fill(t.accent)).fixedSize()
                .offset(x: f.maxX - 60, y: f.maxY + 4)
                .allowsHitTesting(false)
        }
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

/// The window-corner handle: three short diagonal strokes; brighter under the pointer, which turns into a resize cursor.
private struct ResizeGrip: View {
    let edge: Bool
    let color: Color
    @State private var hover = false
    var body: some View {
        Group {
            if edge {
                Capsule().fill(color.opacity(hover ? 0.7 : 0.25)).frame(width: 3, height: 12).padding(.trailing, 3)
                    .frame(width: 12, height: 24)
            } else {
                Canvas { c, size in
                    for k in [4.0, 8.0, 12.0] {
                        var p = Path()
                        p.move(to: CGPoint(x: size.width - 2, y: size.height - 2 - k))
                        p.addLine(to: CGPoint(x: size.width - 2 - k, y: size.height - 2))
                        c.stroke(p, with: .color(color.opacity(hover ? 0.85 : 0.35)), style: StrokeStyle(lineWidth: 1.3, lineCap: .round))
                    }
                }
                .frame(width: 16, height: 16)
            }
        }
        .contentShape(Rectangle())
        .onHover { on in
            hover = on
            #if os(macOS)
            if on { (edge ? NSCursor.resizeLeftRight : NSCursor.crosshair).push() } else { NSCursor.pop() }
            #endif
        }
        .help(edge ? "Drag to make it last more days" : "Drag the corner: down for longer, right for more days")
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
                    if item.alarm != nil { Image(systemName: "bell.fill").font(.system(size: 8, weight: .bold)).foregroundStyle(t.accent).accessibilityLabel("Alarm") }
                    Text(item.title).font(Fonts.body(12, .semibold)).lineLimit(compact ? 1 : 2)
                        .strikethrough(done, color: t.muted)
                }
                if !compact {
                    HStack(spacing: 6) {
                        if let tm = item.time { Text(DateKey.timeLabel(tm)).font(Fonts.label(9)).foregroundStyle(t.muted) }
                        if item.isMultiDay { Text(item.spanLabel).font(Fonts.label(9)).foregroundStyle(t.muted).lineLimit(1) }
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
