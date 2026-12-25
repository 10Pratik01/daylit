import Foundation

/// "yyyy-MM-dd" day keys, ISO weeks and weekday math in the user's local calendar (Monday-first).
enum DateKey {
    static var cal: Calendar = {
        var c = Calendar(identifier: .gregorian)
        c.firstWeekday = 2
        c.minimumDaysInFirstWeek = 4
        return c
    }()

    private static let fmt: DateFormatter = {
        let f = DateFormatter()
        f.calendar = Calendar(identifier: .gregorian)
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd"
        return f
    }()

    static var today: String { key(Date()) }
    static func key(_ d: Date) -> String { fmt.string(from: d) }
    static func date(_ k: String) -> Date? { fmt.date(from: k) }

    /// ISO weekday 1=Mon … 7=Sun
    static func weekday(_ d: Date) -> Int { (cal.component(.weekday, from: d) + 5) % 7 + 1 }
    static func weekday(_ k: String) -> Int { date(k).map(weekday) ?? 1 }

    static func add(_ days: Int, to k: String) -> String {
        guard let d = date(k), let r = cal.date(byAdding: .day, value: days, to: d) else { return k }
        return key(r)
    }

    /// Monday of the week containing `k`.
    static func weekStart(_ k: String) -> String { add(-(weekday(k) - 1), to: k) }

    static func weekKey(_ k: String) -> String {
        guard let d = date(k) else { return k }
        let c = cal.dateComponents([.yearForWeekOfYear, .weekOfYear], from: d)
        return String(format: "%04d-W%02d", c.yearForWeekOfYear ?? 0, c.weekOfYear ?? 0)
    }

    static func monthKey(_ k: String) -> String { String(k.prefix(7)) }

    static func periodKey(_ p: TrackerPeriod, _ k: String) -> String {
        switch p { case .day: k; case .week: weekKey(k); case .month: monthKey(k) }
    }

    static func daysBetween(_ a: String, _ b: String) -> Int {
        guard let x = date(a), let y = date(b) else { return 0 }
        return cal.dateComponents([.day], from: x, to: y).day ?? 0
    }

    static func minutesNow(_ d: Date = Date()) -> Int {
        let c = cal.dateComponents([.hour, .minute], from: d)
        return (c.hour ?? 0) * 60 + (c.minute ?? 0)
    }

    static func timeLabel(_ m: Int) -> String {
        let h = m / 60, mm = m % 60
        let h12 = h % 12 == 0 ? 12 : h % 12
        let ap = h < 12 ? "am" : "pm"
        return mm == 0 ? "\(h12)\(ap)" : String(format: "%d:%02d%@", h12, mm, ap)
    }

    static func durationLabel(_ m: Int) -> String {
        if m < 60 { return "\(m) min" }
        return m % 60 == 0 ? "\(m / 60)h" : "\(m / 60)h \(m % 60)m"
    }

    static let weekdayShort = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
}
