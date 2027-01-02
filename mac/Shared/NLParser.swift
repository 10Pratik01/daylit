import Foundation

/// Natural-language entry ("dentist tue 4pm"). Rules and test vectors: shared/SPEC.md, shared/nlp-cases.json.
struct Parsed: Equatable {
    enum Kind: String { case item, list }
    var kind: Kind
    var title: String
    var date: String?
    var time: Int?
    var duration: Int?
    var repeatDays: [Int]
    var endDate: String? = nil    // "3 days" / "for 2 weeks": last day (a repeat stops after it)
    var alarm: Int? = nil         // "alarm" / "alarm 10 min before": minutes before the start
}

enum NLParser {
    static let weekdays: [String: Int] = [
        "mon": 1, "monday": 1, "tue": 2, "tues": 2, "tuesday": 2, "wed": 3, "weds": 3, "wednesday": 3,
        "thu": 4, "thur": 4, "thurs": 4, "thursday": 4, "fri": 5, "friday": 5,
        "sat": 6, "saturday": 6, "sun": 7, "sunday": 7,
    ]
    static let months: [String: Int] = [
        "jan": 1, "january": 1, "feb": 2, "february": 2, "mar": 3, "march": 3, "apr": 4, "april": 4,
        "may": 5, "jun": 6, "june": 6, "jul": 7, "july": 7, "aug": 8, "august": 8,
        "sep": 9, "sept": 9, "september": 9, "oct": 10, "october": 10, "nov": 11, "november": 11, "dec": 12, "december": 12,
    ]

    static func parse(_ input: String, ref: String = DateKey.today, defaultDate: String? = nil) -> Parsed? {
        // "2pm-3:30pm" / "2-3pm" → three tokens, so the range rule below sees them
        let raw = input.split(whereSeparator: \.isWhitespace).map(String.init).flatMap { w -> [String] in
            guard let m = match(w, #"(?i)^(\d{1,2}(?::\d{2})?(?:am|pm|a|p)?)[-–—](\d{1,2}(?::\d{2})?(?:am|pm|a|p)?)$"#) else { return [w] }
            return [m[1], "-", m[2]]
        }
        guard !raw.isEmpty else { return nil }
        let low = raw.map { $0.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: ",.;!")) }
        var used = Array(repeating: false, count: raw.count)
        let n = raw.count

        var date: String?
        var time: Int?
        var duration: Int?
        var repeatDays: [Int] = []
        var tonight = false
        var span = 0
        var alarm: Int?

        func take(_ range: ClosedRange<Int>) {
            for i in range { used[i] = true }
            let p = range.lowerBound - 1
            if p >= 0, !used[p], ["at", "on", "from"].contains(low[p]) { used[p] = true }
        }
        func tok(_ i: Int) -> String? { i < n && !used[i] ? low[i] : nil }

        var i = 0
        while i < n {
            guard let t = tok(i) else { i += 1; continue }

            // alarm / reminder, optionally "alarm 10 min before", "remind me 15 min before"
            if t == "alarm" || t == "reminder" || (t == "remind" && tok(i + 1) == "me") {
                var j = i + (t == "remind" ? 2 : 1), before = 0
                if let (m, len) = durationAt(j, low, used), tok(j + len) == "before" { before = m; j += len + 1 }
                alarm = before; take(i...(j - 1))
                if i > 0, !used[i - 1], ["with", "set"].contains(low[i - 1]) { used[i - 1] = true }
                i = j; continue
            }
            // "the day after tomorrow", "day after tomorrow", "next to next day" → in 2 days; "next day" → tomorrow
            let tmrw: Set<String> = ["tomorrow", "tmrw", "tmr"]
            if t == "the", tok(i + 1) == "day", tok(i + 2) == "after", let x = tok(i + 3), tmrw.contains(x) { date = DateKey.add(2, to: ref); take(i...(i + 3)); i += 4; continue }
            if t == "day", tok(i + 1) == "after", let x = tok(i + 2), tmrw.contains(x) { date = DateKey.add(2, to: ref); take(i...(i + 2)); i += 3; continue }
            if t == "next", tok(i + 1) == "to", tok(i + 2) == "next", tok(i + 3) == "day" { date = DateKey.add(2, to: ref); take(i...(i + 3)); i += 4; continue }
            if t == "overmorrow" { date = DateKey.add(2, to: ref); take(i...i); i += 1; continue }
            if t == "next", tok(i + 1) == "day" { date = DateKey.add(1, to: ref); take(i...(i + 1)); i += 2; continue }
            // for / next <N days|weeks>, or just "3 days"
            if t == "for" || t == "next", let (days, len) = spanAt(i + 1, low, used, afterFor: true) {
                span = days; take(i...(i + len)); i += len + 1; continue
            }
            // for <duration>
            if t == "for", let (mins, len) = durationAt(i + 1, low, used) {
                duration = mins
                take(i...(i + len)); i += len + 1; continue
            }
            if let (days, len) = spanAt(i, low, used, afterFor: false) { span = days; take(i...(i + len - 1)); i += len; continue }
            // time ranges: "2pm to 3:30pm", "1:30 to 2:30"
            if let (a, b, len) = rangeAt(i, low, used) { time = a; duration = b - a; take(i...(i + len - 1)); i += len; continue }
            // every <days> / every day
            if t == "every" {
                var j = i + 1, days: [Int] = []
                while let x = tok(j) {
                    if let wd = weekdays[x] { days.append(wd) }
                    else if x == "day" { days = Array(1...7) }
                    else if x == "weekday" || x == "weekdays" { days += Array(1...5) }
                    else if x == "weekend" || x == "weekends" { days += [6, 7] }
                    else if x != "and" { break }
                    j += 1
                }
                if !days.isEmpty {
                    repeatDays = Array(Set(days)).sorted()
                    take(i...(j - 1)); i = j; continue
                }
            }
            if t == "daily" { repeatDays = Array(1...7); take(i...i); i += 1; continue }
            if t == "weekdays" { repeatDays = Array(1...5); take(i...i); i += 1; continue }
            if t == "weekends" { repeatDays = [6, 7]; take(i...i); i += 1; continue }

            // times
            if let (m, len) = timeAt(i, low, used) { time = m; take(i...(i + len - 1)); i += len; continue }

            // relative days
            if t == "today" { date = ref; take(i...i); i += 1; continue }
            if t == "tonight" { date = ref; tonight = true; take(i...i); i += 1; continue }
            if t == "tomorrow" || t == "tmrw" || t == "tmr" { date = DateKey.add(1, to: ref); take(i...i); i += 1; continue }
            if t == "next", let x = tok(i + 1), let wd = weekdays[x] {
                date = nextWeekday(wd, from: ref, allowToday: false); take(i...(i + 1)); i += 2; continue
            }
            if let wd = weekdays[t] { date = nextWeekday(wd, from: ref, allowToday: true); take(i...i); i += 1; continue }

            // month day / day month
            if let mo = months[t] {
                if let x = tok(i + 1), let d = dayNumber(x) { date = monthDay(mo, d, ref); take(i...(i + 1)); i += 2; continue }
                if i > 0, let x = tok(i - 1), let d = dayNumber(x) { date = monthDay(mo, d, ref); take((i - 1)...i); i += 1; continue }
            }
            i += 1
        }

        if tonight && time == nil { time = 19 * 60 }
        let isItem = date != nil || time != nil || !repeatDays.isEmpty || span > 0 || alarm != nil
        guard isItem else {
            let whole = input.split(whereSeparator: \.isWhitespace).joined(separator: " ")
            return Parsed(kind: .list, title: capitalized(whole), date: nil, time: nil, duration: nil, repeatDays: [])
        }
        if date == nil { date = defaultDate ?? ref }
        let title = capitalized(raw.indices.filter { !used[$0] }.map { raw[$0] }.joined(separator: " "))
        return Parsed(kind: .item, title: title.isEmpty ? "Untitled" : title, date: date, time: time, duration: duration, repeatDays: repeatDays,
                      endDate: span > 1 ? date.map { DateKey.add(span - 1, to: $0) } : nil, alarm: alarm)
    }

    // MARK: helpers

    static func capitalized(_ s: String) -> String {
        let t = s.trimmingCharacters(in: .whitespaces)
        guard let f = t.first else { return t }
        return f.uppercased() + t.dropFirst()
    }

    static func nextWeekday(_ wd: Int, from ref: String, allowToday: Bool) -> String {
        var off = (wd - DateKey.weekday(ref) + 7) % 7
        if off == 0 && !allowToday { off = 7 }
        return DateKey.add(off, to: ref)
    }

    static func dayNumber(_ s: String) -> Int? {
        let digits = s.replacingOccurrences(of: #"(st|nd|rd|th)$"#, with: "", options: .regularExpression)
        guard let d = Int(digits), (1...31).contains(d) else { return nil }
        return d
    }

    static func monthDay(_ m: Int, _ d: Int, _ ref: String) -> String {
        let y = Int(ref.prefix(4)) ?? 2026
        let k = String(format: "%04d-%02d-%02d", y, m, d)
        return k < ref ? String(format: "%04d-%02d-%02d", y + 1, m, d) : k
    }

    /// Returns (minutes after midnight, tokens consumed).
    static func timeAt(_ i: Int, _ low: [String], _ used: [Bool]) -> (Int, Int)? {
        guard i < low.count, !used[i] else { return nil }
        let t = low[i]
        if t == "noon" { return (720, 1) }
        if t == "midnight" { return (0, 1) }
        if let m = match(t, #"^(\d{1,2})(?::(\d{2}))?(am|pm|a|p)$"#) {
            return ampm(m[1], m[2], m[3]).map { ($0, 1) }
        }
        if let m = match(t, #"^(\d{1,2})(?::(\d{2}))?$"#), i + 1 < low.count, !used[i + 1],
           ["am", "pm", "a.m.", "p.m."].contains(low[i + 1]) {
            return ampm(m[1], m[2], low[i + 1]).map { ($0, 2) }
        }
        if let m = match(t, #"^(\d{1,2}):(\d{2})$"#), let h = Int(m[1]), let mm = Int(m[2]), h < 24, mm < 60 {
            return (h * 60 + mm, 1)
        }
        return nil
    }

    static func ampm(_ h: String, _ m: String, _ suffix: String) -> Int? {
        guard var hh = Int(h), (1...12).contains(hh) else { return nil }
        let mm = Int(m) ?? 0
        guard mm < 60 else { return nil }
        let pm = suffix.hasPrefix("p")
        if hh == 12 { hh = 0 }
        return (hh + (pm ? 12 : 0)) * 60 + mm
    }

    /// A clock reading that may lack am/pm ("2", "2:30"); only used inside a range. (minutes, hour, minute, has am/pm, has colon, tokens)
    static func clockAt(_ i: Int, _ low: [String], _ used: [Bool]) -> (m: Int, h: Int, mm: Int, suffix: Bool, colon: Bool, n: Int)? {
        guard i < low.count, !used[i] else { return nil }
        let t = low[i]
        if let (m, len) = timeAt(i, low, used), match(t, #"^\d{1,2}:\d{2}$"#) == nil { return (m, 0, 0, true, false, len) }
        guard let m = match(t, #"^(\d{1,2})(?::(\d{2}))?$"#), let h = Int(m[1]), h < 24 else { return nil }
        let mm = Int(m[2]) ?? 0
        guard mm < 60 else { return nil }
        return (h * 60 + mm, h, mm, false, !m[2].isEmpty, 1)
    }

    static let rangeSeparators: Set<String> = ["to", "till", "til", "until", "-", "–", "—"]

    /// "2pm to 3:30pm", "2-3pm", "1:30 to 2:30" → (start, end, tokens). Missing am/pm: the end is the first such time after the
    /// start, the start the last before the end; with neither, 1–6 o'clock means afternoon. Needs a colon, am/pm, noon or
    /// midnight somewhere, so "pages 10 to 20" stays text.
    static func rangeAt(_ i: Int, _ low: [String], _ used: [Bool]) -> (Int, Int, Int)? {
        guard let a = clockAt(i, low, used), i + a.n < low.count, !used[i + a.n], rangeSeparators.contains(low[i + a.n]),
              let b = clockAt(i + a.n + 1, low, used), a.suffix || b.suffix || a.colon || b.colon else { return nil }
        func amb(_ x: (m: Int, h: Int, mm: Int, suffix: Bool, colon: Bool, n: Int)) -> Bool { !x.suffix && (1...12).contains(x.h) }
        func both(_ x: (m: Int, h: Int, mm: Int, suffix: Bool, colon: Bool, n: Int)) -> [Int] { let v = (x.h % 12) * 60 + x.mm; return [v, v + 720] }
        var start: Int?, end: Int?
        if !amb(a) && !amb(b) { start = a.m; end = b.m }
        else if amb(a) && !amb(b) { end = b.m; start = both(a).last { $0 < b.m } }
        else {
            let s = amb(a) ? both(a)[a.h <= 6 || a.h == 12 ? 1 : 0] : a.m
            start = s; end = both(b).first { $0 > s }
        }
        guard let s = start, let e = end, e > s else { return nil }
        return (s, e, a.n + 1 + b.n)
    }

    static let numberWords: [String: Int] = ["a": 1, "an": 1, "one": 1, "two": 2, "three": 3, "four": 4, "five": 5, "six": 6, "seven": 7, "eight": 8, "nine": 9, "ten": 10]

    /// "3 days", "two weeks", "3-day" → (days, tokens). "a"/"an" only after "for" / "next" ("for a week").
    static func spanAt(_ i: Int, _ low: [String], _ used: [Bool], afterFor: Bool) -> (Int, Int)? {
        guard i < low.count, !used[i] else { return nil }
        let t = low[i]
        if let m = match(t, #"^(\d{1,3})-?(day|days|week|weeks)$"#), let v = Int(m[1]), v > 0 { return (v * (m[2].hasPrefix("w") ? 7 : 1), 1) }
        let v = match(t, #"^\d{1,3}$"#) != nil ? Int(t) : (afterFor || !["a", "an"].contains(t)) ? numberWords[t] : nil
        guard let v, v > 0, i + 1 < low.count, !used[i + 1], ["day", "days", "week", "weeks"].contains(low[i + 1]) else { return nil }
        return (v * (low[i + 1].hasPrefix("w") ? 7 : 1), 2)
    }

    /// Returns (minutes, tokens consumed) for "45 min", "1h", "1.5h", "1h30", "2 hours", "90m".
    static func durationAt(_ i: Int, _ low: [String], _ used: [Bool]) -> (Int, Int)? {
        guard i < low.count, !used[i] else { return nil }
        let t = low[i]
        if let m = match(t, #"^(\d+)h(\d{1,2})m?$"#), let h = Int(m[1]), let mm = Int(m[2]) { return (h * 60 + mm, 1) }
        if let m = match(t, #"^(\d+(?:\.\d+)?)(m|min|mins|minute|minutes|h|hr|hrs|hour|hours)$"#), let v = Double(m[1]) {
            return (minutes(v, m[2]), 1)
        }
        if let v = Double(t), i + 1 < low.count, !used[i + 1],
           match(low[i + 1], #"^(m|min|mins|minute|minutes|h|hr|hrs|hour|hours)$"#) != nil {
            return (minutes(v, low[i + 1]), 2)
        }
        return nil
    }

    static func minutes(_ v: Double, _ unit: String) -> Int {
        unit.hasPrefix("h") ? Int((v * 60).rounded()) : Int(v.rounded())
    }

    static func match(_ s: String, _ pattern: String) -> [String]? {
        guard let re = try? NSRegularExpression(pattern: pattern),
              let m = re.firstMatch(in: s, range: NSRange(s.startIndex..., in: s)) else { return nil }
        return (0..<m.numberOfRanges).map { idx in
            Range(m.range(at: idx), in: s).map { String(s[$0]) } ?? ""
        }
    }
}
