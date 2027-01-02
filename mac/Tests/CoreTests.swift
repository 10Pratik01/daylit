import XCTest

final class NLParserTests: XCTestCase {
    struct Expect: Decodable { let kind: String; let title: String; let date: String?; let time: Int?; let duration: Int?; let repeatDays: [Int]; let endDate: String?; let alarm: Int? }
    struct Case: Decodable { let input: String; let defaultDate: String?; let expect: Expect? }
    struct File: Decodable { let ref: String; let cases: [Case] }

    func testSharedVectors() throws {
        let url = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "nlp-cases", withExtension: "json"))
        let f = try JSONDecoder().decode(File.self, from: Data(contentsOf: url))
        XCTAssertGreaterThan(f.cases.count, 20)
        for c in f.cases {
            let p = NLParser.parse(c.input, ref: f.ref, defaultDate: c.defaultDate)
            guard let e = c.expect else { XCTAssertNil(p, c.input); continue }
            guard let p else { XCTFail("nil for \(c.input)"); continue }
            XCTAssertEqual(p.kind.rawValue, e.kind, c.input)
            XCTAssertEqual(p.title, e.title, c.input)
            XCTAssertEqual(p.date, e.date, c.input)
            XCTAssertEqual(p.time, e.time, c.input)
            XCTAssertEqual(p.duration, e.duration, c.input)
            XCTAssertEqual(p.repeatDays, e.repeatDays, c.input)
            XCTAssertEqual(p.endDate, e.endDate, c.input)
            XCTAssertEqual(p.alarm, e.alarm, c.input)
        }
    }
}

final class CoreTests: XCTestCase {
    func testDateKeys() {
        XCTAssertEqual(DateKey.weekday("2026-12-15"), 2)       // Tuesday
        XCTAssertEqual(DateKey.weekday("2026-12-20"), 7)       // Sunday
        XCTAssertEqual(DateKey.weekStart("2026-12-20"), "2026-12-14")
        XCTAssertEqual(DateKey.weekKey("2026-12-15"), "2026-W51")
        XCTAssertEqual(DateKey.weekKey("2027-01-01"), "2026-W53")
        XCTAssertEqual(DateKey.add(17, to: "2026-12-15"), "2027-01-01")
        XCTAssertEqual(DateKey.timeLabel(990), "4:30pm")
        XCTAssertEqual(DateKey.timeLabel(720), "12pm")
        XCTAssertEqual(DateKey.timeLabel(0), "12am")
    }

    func testMergeLastWriteWins() {
        var a = PlannerData(), b = PlannerData()
        a.list = [ListItem(id: "1", title: "old", updatedAt: 1), ListItem(id: "2", title: "only a", updatedAt: 1)]
        b.list = [ListItem(id: "1", title: "new", updatedAt: 2), ListItem(id: "3", title: "only b", updatedAt: 1)]
        let m = Merge.data(a, b)
        XCTAssertEqual(m.list.map(\.title), ["new", "only a", "only b"])
        // older incoming loses
        let m2 = Merge.data(b, a)
        XCTAssertEqual(m2.list.first { $0.id == "1" }?.title, "new")
        // tombstones win when newer
        b.list[0].deleted = true; b.list[0].updatedAt = 5
        XCTAssertTrue(Merge.data(a, b).list.first { $0.id == "1" }!.deleted)
    }

    func testLenientLoadKeepsDefaultsAndDropsBrokenRecords() throws {
        let json = #"{"profile":{"name":"Alex"},"items":[{"id":"x","title":"Gym","date":"2026-12-15","repeatDays":[1,3]},{"id":5}],"extra":true,"prefs":{"themeId":"ocean"}}"#
        let d = try PlannerData.load(from: Data(json.utf8))
        XCTAssertEqual(d.profile.name, "Alex")
        XCTAssertEqual(d.prefs.themeId, "ocean")
        XCTAssertEqual(d.prefs.waterGoal, 8)
        XCTAssertEqual(d.items.count, 1)
        XCTAssertEqual(d.items[0].repeatDays, [1, 3])
        XCTAssertNil(d.items[0].time)
        // round-trip
        let again = try PlannerData.load(from: d.encoded())
        XCTAssertEqual(again, d)
    }

    func testCardMove() {
        let o = ["a", "b", "c", "d"]
        XCTAssertEqual(CardOrder.swap(o, "a", with: "c"), ["c", "b", "a", "d"])
        XCTAssertEqual(CardOrder.swap(o, "d", with: "b"), ["a", "d", "c", "b"])
        XCTAssertEqual(CardOrder.swap(o, "a", with: "a"), o)
        XCTAssertEqual(CardOrder.swap(o, "x", with: "b"), o)                 // unknown id ignored
    }

    func testFloatingLayoutNeverOverlaps() {
        let items = [FloatLayout.Item(id: "a", span: 1, height: 100), .init(id: "b", span: 1, height: 80), .init(id: "c", span: 2, height: 50)]
        // Nothing stored → same as the fixed masonry: a | b side by side, c under both.
        let auto = FloatLayout.layout(items, stored: [:], width: 210, cols: 2, gap: 10)
        XCTAssertEqual(auto["a"], CGRect(x: 0, y: 0, width: 100, height: 100))
        XCTAssertEqual(auto["b"], CGRect(x: 110, y: 0, width: 100, height: 80))
        XCTAssertEqual(auto["c"], CGRect(x: 0, y: 110, width: 210, height: 50))
        // b dropped on top of a: b keeps the spot, a is pushed down below it.
        var stored = auto.mapValues { CardPos(x: $0.minX / 210, y: $0.minY) }
        stored["b"] = CardPos(x: 0, y: 20)
        let r = FloatLayout.layout(items, stored: stored, width: 210, cols: 2, gap: 10, first: "b")
        XCTAssertEqual(r["b"]?.origin, CGPoint(x: 0, y: 20))
        XCTAssertEqual(r["a"]?.minY, 110)
        for (i, x) in r.values.enumerated() { for y in r.values.dropFirst(i + 1) { XCTAssertFalse(x.insetBy(dx: 1, dy: 1).intersects(y), "\(x) \(y)") } }
        // x past the right edge is clamped inside.
        let edge = FloatLayout.layout([items[0]], stored: ["a": CardPos(x: 0.95, y: 0)], width: 210, cols: 2, gap: 10)
        XCTAssertEqual(edge["a"]?.maxX, 210)
        XCTAssertEqual(FloatLayout.order(r), ["b", "a", "c"])
    }

    func testCalendarMoveAndCollisions() {
        // 2026-12-14 is a Monday.
        let one = PlanItem(id: "a", title: "Dentist", date: "2026-12-14", time: 600, duration: 60, doneDates: ["2026-12-14"])
        let m = one.moved(from: "2026-12-14", to: "2026-12-16", minutes: 847)        // 14:07 → 14:00, Wed
        XCTAssertEqual(m.date, "2026-12-16"); XCTAssertEqual(m.time, 840); XCTAssertEqual(m.doneDates, ["2026-12-16"])
        XCTAssertEqual(one.moved(from: "2026-12-14", to: "2026-12-14", minutes: 1430).time, 1380) // ends by midnight
        XCTAssertEqual(one.moved(from: "2026-12-14", to: "2026-12-14", minutes: -50).time, 0)

        let gym = PlanItem(id: "g", title: "Gym", date: "2026-12-14", time: 420, repeatDays: [1, 3, 5])
        let g = gym.moved(from: "2026-12-16", to: "2026-12-17", minutes: 480)          // Wed → Thu, 8:00
        XCTAssertEqual(g.repeatDays, [1, 4, 5]); XCTAssertEqual(g.time, 480); XCTAssertEqual(g.date, "2026-12-14")
        XCTAssertEqual(gym.moved(from: "2026-12-14", to: "2026-12-11", minutes: 420).date, "2026-12-11") // earlier start
        XCTAssertEqual(gym.moved(from: "2026-12-14", to: "2026-12-16", minutes: 420).repeatDays, [3, 5]) // no duplicate Wed

        var d = PlannerData()
        d.items = [
            PlanItem(id: "x", title: "A", date: "2026-12-15", time: 600, duration: 60),
            PlanItem(id: "y", title: "B", date: "2026-12-15", time: 630),                 // 45 min default → overlaps A
            PlanItem(id: "z", title: "C", date: "2026-12-15", time: 660, duration: 30),   // starts as A ends: no clash with A, clashes B
            PlanItem(id: "w", title: "D", date: "2026-12-15"),                            // all day: never collides
        ]
        XCTAssertEqual(d.collisions(on: "2026-12-15"), ["x", "y", "z"])
        d.items[1].time = 900
        XCTAssertEqual(d.collisions(on: "2026-12-15"), [])
        XCTAssertFalse(d.hasCollision(inWeekOf: "2026-12-17"))
        d.items[1].time = 610
        XCTAssertTrue(d.hasCollision(inWeekOf: "2026-12-20"))   // Sunday of the same week
        XCTAssertFalse(d.hasCollision(inWeekOf: "2026-12-21"))  // next week
    }

    func testOccurrencesScoreAndStreak() {
        var d = PlannerData()
        d.items = [
            PlanItem(id: "a", title: "Gym", date: "2026-12-14", time: 420, repeatDays: [1, 3, 5]),
            PlanItem(id: "b", title: "Dentist", date: "2026-12-16", time: 960, doneDates: ["2026-12-16"]),
            PlanItem(id: "c", title: "Gone", date: "2026-12-16", deleted: true),
        ]
        XCTAssertEqual(d.items(on: "2026-12-16").map(\.title), ["Gym", "Dentist"])
        XCTAssertEqual(d.items(on: "2026-12-15").map(\.title), [])
        XCTAssertEqual(d.items(on: "2026-12-07").map(\.title), [])   // before start
        XCTAssertEqual(d.score(on: "2026-12-16").0, 1)
        XCTAssertEqual(d.score(on: "2026-12-16").1, 2)
        XCTAssertEqual(d.nextUp(on: "2026-12-16", after: 500)?.title, nil) // Dentist done, Gym before 500
        XCTAssertEqual(d.nextUp(on: "2026-12-16", after: 0)?.title, "Gym")

        let h = Habit(name: "Read", days: [1, 2, 3, 4, 5], doneDates: ["2026-12-11", "2026-12-14", "2026-12-15"])
        XCTAssertEqual(h.streak(upTo: "2026-12-15"), 3) // Fri, (weekend skipped), Mon, Tue
        XCTAssertEqual(h.streak(upTo: "2026-12-16"), 3) // today not done yet → still 3
    }

    func testMultiDayItemsAndYearNumbers() {
        let trip = PlanItem(title: "Trip", date: "2026-12-28", endDate: "2026-12-30")
        XCTAssertEqual(["2026-12-27", "2026-12-28", "2026-12-30", "2026-12-31"].map { trip.occurs(on: $0) }, [false, true, true, false])
        let gym = PlanItem(title: "Gym", date: "2026-12-01", repeatDays: [1], endDate: "2026-12-31")
        XCTAssertTrue(gym.occurs(on: "2026-12-28")); XCTAssertFalse(gym.occurs(on: "2027-01-04"))
        let m = trip.moved(from: "2026-12-29", to: "2027-01-01", minutes: 600)
        XCTAssertEqual([m.date, m.endDate], ["2026-12-31", "2027-01-02"])
        var d = PlannerData()
        d.days = [DayLog(id: "2025-03-01"), DayLog(id: "2025-03-02")]
        d.days[0].water = 8; d.days[0].sleep = 7; d.days[0].pages = 20; d.days[1].water = 4; d.days[1].sleep = 8
        var h = Habit(); h.name = "Run"; h.doneDates = ["2025-03-01", "2025-03-02", "2026-01-01"]; d.habits = [h]
        let s = d.yearStats(2025, today: "2026-12-28")
        XCTAssertEqual([s.water, s.pages, s.habitChecks], [12, 20, 2]); XCTAssertEqual(s.avgSleep, 7.5)
    }

    func testHabitOrderGraphLevelAndMultiDay() {
        var d = PlannerData()
        var a = Habit(); a.name = "A"; a.doneDates = ["2026-12-28"]
        var b = Habit(); b.name = "B"; b.doneDates = ["2026-12-28"]; b.order = 0
        var c = Habit(); c.name = "C"; c.days = [2]
        var x = Habit(); x.name = "X"; x.deleted = true; x.order = -5
        d.habits = [a, b, c, x]
        XCTAssertEqual(d.liveHabits.map(\.name), ["A", "B", "C"])
        d.habits[0].order = 1
        XCTAssertEqual(d.liveHabits.map(\.name), ["B", "A", "C"])
        XCTAssertEqual(d.habitLevel(on: "2026-12-28"), 4)
        d.habits[1].doneDates = []
        XCTAssertEqual(d.habitLevel(on: "2026-12-28"), 2)
        XCTAssertEqual(d.habitLevel(on: "2026-12-29"), 0)
        var trip = PlanItem(title: "Trip", date: "2026-12-28"); trip.endDate = "2026-12-30"
        XCTAssertTrue(trip.isMultiDay)
        trip.repeatDays = [1]
        XCTAssertFalse(trip.isMultiDay)
    }

    func testAlarmsRingBeforeTheStart() {
        var d = PlannerData()
        var a = PlanItem(title: "Dentist", date: "2026-12-15", time: 16 * 60); a.alarm = 10
        var b = PlanItem(title: "Pills", date: "2026-12-15"); b.alarm = 0
        d.items = [a, b, PlanItem(title: "No alarm", date: "2026-12-15", time: 600)]
        let now = DateKey.cal.date(bySettingHour: 8, minute: 0, second: 0, of: DateKey.date("2026-12-15")!)!
        let up = d.upcomingAlarms(after: now, days: 1)
        XCTAssertEqual(up.map(\.item.title), ["Pills", "Dentist"])
        XCTAssertEqual(up.map { DateKey.minutesNow($0.at) }, [540, 950])
        d.items[0].doneDates = ["2026-12-15"]
        XCTAssertEqual(d.upcomingAlarms(after: now, days: 1).count, 1)
    }
}
