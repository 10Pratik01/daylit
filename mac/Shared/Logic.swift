import Foundation
import CoreGraphics

/// Read-only queries over the document. Shared by app and widgets.
extension PlanItem {
    func occurs(on k: String) -> Bool {
        guard !deleted, let start = date else { return false }
        if let end = endDate, k > end { return false }
        if repeatDays.isEmpty { return endDate == nil ? start == k : k >= start }
        return k >= start && repeatDays.contains(DateKey.weekday(k))
    }
    func isDone(on k: String) -> Bool { doneDates.contains(k) }
    /// A one-off item that lasts more than one day: drawn as one block across its days.
    var isMultiDay: Bool { repeatDays.isEmpty && date != nil && (endDate ?? "") > (date ?? "") }
    /// "Dec 28 → Dec 30" for multi-day items, "until Jan 5" for repeats that stop; "" otherwise.
    var spanLabel: String {
        guard let end = endDate, end != date, let start = date else { return "" }
        let f = { (k: String) in DateKey.date(k).map { $0.formatted(.dateTime.month(.abbreviated).day()) } ?? k }
        return repeatDays.isEmpty ? "\(f(start)) → \(f(end))" : "until \(f(end))"
    }
}

extension Habit {
    func isDue(on k: String) -> Bool { !deleted && days.contains(DateKey.weekday(k)) }

    /// Consecutive due days completed, ending today (today counts if done, otherwise starts from yesterday).
    func streak(upTo today: String) -> Int {
        let done = Set(doneDates)
        var k = done.contains(today) ? today : DateKey.add(-1, to: today)
        var n = 0
        for _ in 0..<1000 {
            if isDue(on: k) {
                guard done.contains(k) else { break }
                n += 1
            }
            k = DateKey.add(-1, to: k)
        }
        return n
    }
}

extension PlannerData {
    var liveItems: [PlanItem] { items.filter { !$0.deleted } }
    /// Live habits in the user's order (`order`, else list position).
    var liveHabits: [Habit] {
        habits.enumerated().filter { !$0.element.deleted }
            .sorted { ($0.element.order ?? Double($0.offset), $0.offset) < ($1.element.order ?? Double($1.offset), $1.offset) }
            .map(\.element)
    }
    /// Alarms due after `now` within `days` days: each item occurrence with an alarm, not done, ringing at its start
    /// minus `alarm` minutes (items without a time ring at 9:00). Sorted by when they ring.
    func upcomingAlarms(after now: Date, days: Int = 14) -> [(item: PlanItem, day: String, at: Date)] {
        let today = DateKey.key(now)
        var out: [(item: PlanItem, day: String, at: Date)] = []
        for n in -1...days {   // -1: an alarm set well before a start just after midnight rings the evening before
            let day = DateKey.add(n, to: today)
            guard let start = DateKey.date(day) else { continue }
            for it in items(on: day) where it.alarm != nil && !it.isDone(on: day) {
                let minute = (it.time ?? 9 * 60) - (it.alarm ?? 0)
                // wall-clock time on that day (right across daylight-saving changes); before midnight → the evening before
                let at = (0..<1440).contains(minute) ? DateKey.cal.date(bySettingHour: minute / 60, minute: minute % 60, second: 0, of: start) ?? start
                                                     : start.addingTimeInterval(TimeInterval(minute * 60))
                if at > now { out.append((it, day, at)) }
            }
        }
        return out.sorted { $0.at < $1.at }
    }

    /// Habit graph shade for a day, GitHub style: 0 = nothing done … 4 = every habit due that day done.
    func habitLevel(on k: String) -> Int {
        let hs = habits.filter { !$0.deleted }   // order doesn't matter here: skip liveHabits' sort (called per graph square)
        let done = hs.filter { $0.doneDates.contains(k) }.count
        guard done > 0 else { return 0 }
        let due = max(done, hs.filter { $0.isDue(on: k) }.count)
        return min(4, Int((Double(done) / Double(due) * 4).rounded(.up)))
    }
    var liveList: [ListItem] { list.filter { !$0.deleted } }
    var liveStreaks: [Streak] { streaks.filter { !$0.deleted } }
    var liveNotes: [Note] { notes.filter { !$0.deleted } }
    var liveTrackers: [Tracker] { trackers.filter { !$0.deleted } }
    var liveProjects: [Project] { projects.filter { !$0.deleted } }
    func liveGoals(_ year: Int) -> [Goal] { goals.filter { !$0.deleted && $0.year == year } }

    func day(_ k: String) -> DayLog { days.first { $0.id == k } ?? DayLog(id: k) }

    /// Items on a day: untimed first, then by time.
    func items(on k: String) -> [PlanItem] {
        liveItems.filter { $0.occurs(on: k) }.sorted {
            switch ($0.time, $1.time) {
            case (nil, nil): $0.title < $1.title
            case (nil, _): true
            case (_, nil): false
            case let (a?, b?): a < b
            }
        }
    }

    /// (done, total) — SPEC "Day score".
    func score(on k: String) -> (Int, Int) {
        let its = items(on: k)
        let top = day(k).top3.filter { !$0.text.trimmingCharacters(in: .whitespaces).isEmpty }
        let hs = liveHabits.filter { $0.isDue(on: k) }
        let done = its.filter { $0.isDone(on: k) }.count + top.filter(\.done).count + hs.filter { $0.doneDates.contains(k) }.count
        return (done, its.count + top.count + hs.count)
    }

    func scoreFraction(on k: String) -> Double {
        let (d, t) = score(on: k)
        return t == 0 ? 0 : Double(d) / Double(t)
    }

    /// Status line when nothing is next: empty day, open items left, or all done.
    func dayStatus(on k: String) -> String {
        let its = items(on: k)
        if its.isEmpty { return "Nothing planned yet." }
        let open = its.filter { !$0.isDone(on: k) }.count
        return open == 0 ? "All done for today. Nice." : "\(open) still open today."
    }

    func nextUp(on k: String, after minutes: Int) -> PlanItem? {
        items(on: k).first { !$0.isDone(on: k) && ($0.time ?? -1) >= minutes }
    }

    var planYear: Int {
        if let y = prefs.planYear { return y }
        let c = DateKey.cal.dateComponents([.year, .month], from: Date())
        return (c.year ?? 2026) + ((c.month ?? 1) == 12 ? 1 : 0)
    }

    func yearPlan(_ y: Int) -> YearPlan { years.first { $0.id == String(y) } ?? YearPlan(id: String(y)) }

    func sleepAverage(endingOn k: String, nights: Int = 7) -> Double? {
        let vals = (0..<nights).compactMap { day(DateKey.add(-$0, to: k)).sleep }
        return vals.isEmpty ? nil : vals.reduce(0, +) / Double(vals.count)
    }
}

// MARK: Week calendar (SPEC "Week calendar")

extension PlanItem {
    /// Minutes covered on its date; nil for all-day items.
    var span: Range<Int>? { time.map { $0..<($0 + (duration ?? 45)) } }

    /// The item after dragging its occurrence on `day` to `target` at `minutes` (snapped to 15, kept inside the day).
    func moved(from day: String, to target: String, minutes: Int) -> PlanItem {
        var n = self
        let length = duration ?? 45
        n.time = min(max(0, Int((Double(minutes) / 15).rounded()) * 15), max(0, 24 * 60 - length))
        if repeatDays.isEmpty {
            // a multi-day item moves as a whole: every date in its span shifts by the same number of days
            let delta = DateKey.daysBetween(day, target)
            n.date = date.map { DateKey.add(delta, to: $0) } ?? target
            n.endDate = endDate.map { DateKey.add(delta, to: $0) }
            if let i = n.doneDates.firstIndex(of: day) { n.doneDates[i] = target }
        } else if target != day {
            let old = DateKey.weekday(day), new = DateKey.weekday(target)
            var days = repeatDays.filter { $0 != old }
            if !days.contains(new) { days.append(new) }
            n.repeatDays = days.sorted()
            if let start = date, target < start { n.date = target }
        }
        n.updatedAt = nowMs()
        return n
    }
}

extension PlannerData {
    /// Ids of timed events on `k` that overlap another timed event that day.
    func collisions(on k: String) -> Set<String> {
        let timed = items(on: k).compactMap { it in it.span.map { (it.id, $0) } }
        var out = Set<String>()
        for i in timed.indices { for j in timed.indices where j > i && timed[i].1.overlaps(timed[j].1) { out.insert(timed[i].0); out.insert(timed[j].0) } }
        return out
    }

    /// Any collision in the Mon–Sun week containing `k` (drives the ▲ on the Week tab).
    func hasCollision(inWeekOf k: String) -> Bool {
        let start = DateKey.weekStart(k)
        return (0..<7).contains { !collisions(on: DateKey.add($0, to: start)).isEmpty }
    }
}

enum CardOrder {
    /// Fixed layout (SPEC): dropping A on B exchanges their places; everything else auto-arranges around them.
    static func swap(_ order: [String], _ id: String, with target: String) -> [String] {
        guard let a = order.firstIndex(of: id), let b = order.firstIndex(of: target) else { return order }
        var o = order
        o.swapAt(a, b)
        return o
    }
}

/// Floating layout (SPEC): cards keep their spot; anything overlapping is pushed straight down until it fits.
enum FloatLayout {
    struct Item { var id: String; var span: Int; var height: Double }

    static func width(_ span: Int, _ W: Double, _ cols: Int, _ gap: Double) -> Double {
        let colW = (W - gap * Double(cols - 1)) / Double(cols)
        let s = Double(min(max(span, 1), cols))
        return colW * s + gap * (s - 1)
    }

    /// `first` is placed before everything else (the card just dropped wins its spot).
    /// Cards without a stored spot go into the highest free column slot, which matches the fixed layout when none are stored.
    static func layout(_ items: [Item], stored: [String: CardPos], width W: Double, cols: Int, gap: Double, first: String? = nil) -> [String: CGRect] {
        var placed: [String: CGRect] = [:]
        func settle(_ r: CGRect) -> CGRect {
            var r = r
            // Rects closer than the gap count as overlapping (0.5 tolerance for rounding).
            let m = CGFloat(gap - 0.5)
            func hits(_ o: CGRect) -> Bool {
                let sideBySide = r.maxX + m <= o.minX || o.maxX + m <= r.minX
                let stacked = r.maxY + m <= o.minY || o.maxY + m <= r.minY
                return !sideBySide && !stacked
            }
            while let hit = placed.values.first(where: hits) { r.origin.y = hit.maxY + CGFloat(gap) }
            return r
        }
        let positioned = items.filter { stored[$0.id] != nil }.sorted {
            if $0.id == first { return true }
            if $1.id == first { return false }
            let a = stored[$0.id]!, b = stored[$1.id]!
            return a.y != b.y ? a.y < b.y : a.x < b.x
        }
        for it in positioned {
            let w = width(it.span, W, cols, gap), p = stored[it.id]!
            let x = min(max(0, p.x * W), max(0, W - w))
            placed[it.id] = settle(CGRect(x: x, y: max(0, p.y), width: w, height: it.height))
        }
        let colW = (W - gap * Double(cols - 1)) / Double(cols)
        for it in items where stored[it.id] == nil {
            let span = min(max(it.span, 1), cols), w = width(span, W, cols, gap)
            var best: CGRect?
            for c in 0...(cols - span) {
                let x: Double = Double(c) * (colW + gap)
                let r = settle(CGRect(x: x, y: 0, width: w, height: it.height))
                if best == nil || r.minY < best!.minY { best = r }   // ties keep the leftmost
            }
            placed[it.id] = best
        }
        return placed
    }

    /// Reading order (top to bottom, then left to right) so Fixed and Android follow a floating arrangement.
    static func order(_ rects: [String: CGRect]) -> [String] {
        rects.sorted { a, b in
            let (ra, rb) = (a.value, b.value)
            return ra.minY != rb.minY ? ra.minY < rb.minY : ra.minX < rb.minX
        }.map(\.key)
    }
}

enum LifeAreas {
    static let all = ["Body", "Mind", "Work", "Money", "Love", "Family", "Fun", "Growth"]
}

/// Everything recorded on one day (Today's Day record) and a year in numbers (Year tab, looking back).
extension PlannerData {
    struct DayRecord { var addedItems: [PlanItem]; var addedList: [ListItem]; var addedNotes: [Note]; var doneItems: [PlanItem]; var habitsDone: [Habit]; var log: DayLog }
    func record(on k: String) -> DayRecord {
        let on = { (ms: Int64?) in ms.map { DateKey.key(Date(timeIntervalSince1970: Double($0) / 1000)) == k } ?? false }
        return DayRecord(addedItems: items.filter { !$0.deleted && on($0.createdAt) },
                         addedList: list.filter { !$0.deleted && on($0.createdAt) },
                         addedNotes: notes.filter { !$0.deleted && on($0.createdAt) },
                         doneItems: items(on: k).filter { $0.isDone(on: k) },
                         habitsDone: habits.filter { !$0.deleted && $0.doneDates.contains(k) },
                         log: day(k))
    }
    struct YearStats { var activeDays = 0, avgScore = 0.0, habitChecks = 0, itemsDone = 0, water = 0, pages = 0, moveMin = 0, lines = 0, goalsDone = 0, goals = 0; var avgSleep: Double? = nil }
    func yearStats(_ y: Int, today: String) -> YearStats {
        let p = "\(y)-"
        let ds = days.filter { $0.id.hasPrefix(p) && $0.id <= today }
        var s = YearStats()
        s.water = ds.reduce(0) { $0 + $1.water }
        s.pages = ds.reduce(0) { $0 + $1.pages }
        s.moveMin = ds.reduce(0) { $0 + $1.move.reduce(0, +) }
        s.lines = ds.filter { !$0.line.trimmingCharacters(in: .whitespaces).isEmpty }.count
        let sl = ds.compactMap(\.sleep); s.avgSleep = sl.isEmpty ? nil : sl.reduce(0, +) / Double(sl.count)
        s.habitChecks = habits.filter { !$0.deleted }.reduce(0) { $0 + $1.doneDates.filter { $0.hasPrefix(p) }.count }
        s.itemsDone = items.reduce(0) { $0 + $1.doneDates.filter { $0.hasPrefix(p) }.count }
        let gs = goals.filter { !$0.deleted && $0.year == y }
        s.goals = gs.count; s.goalsDone = gs.filter { !$0.steps.isEmpty && $0.steps.allSatisfy(\.done) }.count
        var k = "\(y)-01-01", total = 0.0
        while k.hasPrefix(p) && k <= today { let f = scoreFraction(on: k); if f > 0 { s.activeDays += 1; total += f }; k = DateKey.add(1, to: k) }
        s.avgScore = s.activeDays > 0 ? total / Double(s.activeDays) : 0
        return s
    }
}
