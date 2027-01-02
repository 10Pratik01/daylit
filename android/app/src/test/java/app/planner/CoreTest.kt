package app.planner

import app.planner.data.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class NLParserTest {
    @Test fun sharedVectors() {
        val text = javaClass.classLoader!!.getResource("nlp-cases.json")!!.readText()
        val root = Json.parseToJsonElement(text).jsonObject
        val ref = root["ref"]!!.jsonPrimitive.content
        val cases = root["cases"]!!.jsonArray
        assertTrue(cases.size > 20)
        for (c in cases.map { it.jsonObject }) {
            val input = c["input"]!!.jsonPrimitive.content
            val def = c["defaultDate"]?.jsonPrimitive?.contentOrNull
            val p = NLParser.parse(input, ref, def)
            val e = c["expect"]
            if (e == null || e is JsonNull) { assertNull(input, p); continue }
            val x = e.jsonObject
            assertNotNull(input, p); p!!
            assertEquals(input, x["kind"]!!.jsonPrimitive.content, p.kind.name.lowercase())
            assertEquals(input, x["title"]!!.jsonPrimitive.content, p.title)
            assertEquals(input, x["date"]!!.jsonPrimitive.contentOrNull, p.date)
            assertEquals(input, x["time"]!!.jsonPrimitive.intOrNull, p.time)
            assertEquals(input, x["duration"]!!.jsonPrimitive.intOrNull, p.duration)
            assertEquals(input, x["repeatDays"]!!.jsonArray.map { it.jsonPrimitive.int }, p.repeatDays)
            assertEquals(input, x["endDate"]?.jsonPrimitive?.contentOrNull, p.endDate)
            assertEquals(input, x["alarm"]?.jsonPrimitive?.intOrNull, p.alarm)
        }
    }
}

class CoreTest {
    @Test fun dateKeys() {
        assertEquals(2, DateKey.weekday("2026-12-15"))
        assertEquals("2026-12-14", DateKey.weekStart("2026-12-20"))
        assertEquals("2026-W51", DateKey.weekKey("2026-12-15"))
        assertEquals("2026-W53", DateKey.weekKey("2027-01-01"))
        assertEquals("4:30pm", DateKey.timeLabel(990))
        assertEquals("12am", DateKey.timeLabel(0))
    }

    @Test fun mergeLastWriteWins() {
        val a = PlannerData(list = listOf(ListItem(id = "1", title = "old", updatedAt = 1), ListItem(id = "2", title = "only a", updatedAt = 1)))
        val b = PlannerData(list = listOf(ListItem(id = "1", title = "new", updatedAt = 2), ListItem(id = "3", title = "only b", updatedAt = 1)))
        assertEquals(listOf("new", "only a", "only b"), Merge.data(a, b).list.map { it.title })
        assertEquals("new", Merge.data(b, a).list.first { it.id == "1" }.title)
    }

    @Test fun lenientLoadAndRoundTrip() {
        val json = """{"profile":{"name":"Alex"},"items":[{"id":"x","title":"Gym","date":"2026-12-15","repeatDays":[1,3]},{"id":5,"title":[]}],"extra":true,"prefs":{"themeId":"ocean"}}"""
        val d = PlannerData.load(json)
        assertEquals("Alex", d.profile.name)
        assertEquals("ocean", d.prefs.themeId)
        assertEquals(8, d.prefs.waterGoal)
        assertEquals(1, d.items.size)
        assertNull(d.items[0].time)
        assertEquals(d, PlannerData.load(d.encode()))
    }

    @Test fun calendarMoveAndCollisions() {
        // 2026-12-14 is a Monday.
        val one = PlanItem(id = "a", title = "Dentist", date = "2026-12-14", time = 600, duration = 60, doneDates = listOf("2026-12-14"))
        val m = one.moved("2026-12-14", "2026-12-16", 847)
        assertEquals("2026-12-16", m.date); assertEquals(840, m.time); assertEquals(listOf("2026-12-16"), m.doneDates)
        assertEquals(1380, one.moved("2026-12-14", "2026-12-14", 1430).time)
        assertEquals(0, one.moved("2026-12-14", "2026-12-14", -50).time)
        val gym = PlanItem(id = "g", title = "Gym", date = "2026-12-14", time = 420, repeatDays = listOf(1, 3, 5))
        val g = gym.moved("2026-12-16", "2026-12-17", 480)
        assertEquals(listOf(1, 4, 5), g.repeatDays); assertEquals(480, g.time); assertEquals("2026-12-14", g.date)
        assertEquals("2026-12-11", gym.moved("2026-12-14", "2026-12-11", 420).date)
        assertEquals(listOf(3, 5), gym.moved("2026-12-14", "2026-12-16", 420).repeatDays)

        var d = PlannerData(items = listOf(
            PlanItem(id = "x", title = "A", date = "2026-12-15", time = 600, duration = 60),
            PlanItem(id = "y", title = "B", date = "2026-12-15", time = 630),
            PlanItem(id = "z", title = "C", date = "2026-12-15", time = 660, duration = 30),
            PlanItem(id = "w", title = "D", date = "2026-12-15"),
        ))
        assertEquals(setOf("x", "y", "z"), d.collisions("2026-12-15"))
        d = d.copy(items = d.items.map { if (it.id == "y") it.copy(time = 900) else it })
        assertEquals(emptySet<String>(), d.collisions("2026-12-15"))
        assertFalse(d.hasCollisionInWeek("2026-12-17"))
        d = d.copy(items = d.items.map { if (it.id == "y") it.copy(time = 610) else it })
        assertTrue(d.hasCollisionInWeek("2026-12-20"))
        assertFalse(d.hasCollisionInWeek("2026-12-21"))
    }

    @Test fun keepsDesktopFloatingLayout() {
        // Android never edits floating spots, but must not drop them when it saves.
        val json = """{"prefs":{"layoutMode":"floating","cardPositions":{"water":{"x":0.5,"y":120.0}},"cardOrder":["water"]}}"""
        val d = PlannerData.load(json)
        assertEquals("floating", d.prefs.layoutMode)
        assertEquals(CardPos(0.5, 120.0), d.prefs.cardPositions["water"])
        assertEquals(d, PlannerData.load(d.encode()))
        val r = d.prefs.resetLayout()
        assertEquals("fixed", r.layoutMode)
        assertTrue(r.cardPositions.isEmpty() && r.cardOrder.isEmpty())
    }

    @Test fun swiftDocumentDecodes() {
        // Shape written by the Mac app (nil keys omitted, enums as strings).
        val json = """{"schema":1,"trackers":[{"id":"t","name":"Chores","period":"week","kind":"checklist","items":["A","B"],"unit":"","entries":{"2026-W51":{"checks":[0],"value":0,"text":""}},"updatedAt":5,"deleted":false}],"days":[{"id":"2026-12-15","water":3,"move":[10],"pages":0,"line":"","top3":[{"text":"x","done":true}],"updatedAt":1}]}"""
        val d = PlannerData.load(json)
        assertEquals(TrackerPeriod.WEEK, d.trackers[0].period)
        assertEquals(listOf(0), d.trackers[0].entries["2026-W51"]!!.checks)
        assertEquals(3, d.days[0].water)
        assertNull(d.days[0].sleep)
    }

    @Test fun occurrencesScoreStreak() {
        val d = PlannerData(items = listOf(
            PlanItem(id = "a", title = "Gym", date = "2026-12-14", time = 420, repeatDays = listOf(1, 3, 5)),
            PlanItem(id = "b", title = "Dentist", date = "2026-12-16", time = 960, doneDates = listOf("2026-12-16")),
            PlanItem(id = "c", title = "Gone", date = "2026-12-16", deleted = true),
        ))
        assertEquals(listOf("Gym", "Dentist"), d.itemsOn("2026-12-16").map { it.title })
        assertEquals(1 to 2, d.score("2026-12-16"))
        assertEquals("Gym", d.nextUp("2026-12-16", 0)?.title)
        val h = Habit(name = "Read", days = listOf(1, 2, 3, 4, 5), doneDates = listOf("2026-12-11", "2026-12-14", "2026-12-15"))
        assertEquals(3, h.streak("2026-12-15"))
        assertEquals(3, h.streak("2026-12-16"))
    }

    @Test fun multiDayItemsAndYearNumbers() {
        val trip = PlanItem(title = "Trip", date = "2026-12-28", endDate = "2026-12-30")
        assertEquals(listOf(false, true, true, false), listOf("2026-12-27", "2026-12-28", "2026-12-30", "2026-12-31").map { trip.occurs(it) })
        val gym = PlanItem(title = "Gym", date = "2026-12-01", repeatDays = listOf(1), endDate = "2026-12-31")
        assertTrue(gym.occurs("2026-12-28")); assertFalse(gym.occurs("2027-01-04"))
        val m = trip.moved("2026-12-29", "2027-01-01", 600)
        assertEquals(listOf("2026-12-31", "2027-01-02"), listOf(m.date, m.endDate))
        val d = PlannerData(days = listOf(DayLog(id = "2025-03-01", water = 8, sleep = 7.0, pages = 20), DayLog(id = "2025-03-02", water = 4, sleep = 8.0)),
            habits = listOf(Habit(name = "Run", doneDates = listOf("2025-03-01", "2025-03-02", "2026-01-01"))))
        val s = d.yearStats(2025, "2026-12-28")
        assertEquals(listOf(12, 20, 2), listOf(s.water, s.pages, s.habitChecks)); assertEquals(7.5, s.avgSleep!!, 0.001)
    }

    @Test fun habitOrderGraphLevelAndMultiDay() {
        var d = PlannerData(habits = listOf(
            Habit(id = "a", name = "A", doneDates = listOf("2026-12-28")),
            Habit(id = "b", name = "B", doneDates = listOf("2026-12-28"), order = 0.0),
            Habit(id = "c", name = "C", days = listOf(2)),
            Habit(id = "x", name = "X", deleted = true, order = -5.0)))
        assertEquals(listOf("a", "b", "c"), d.liveHabits.map { it.id })
        d = d.copy(habits = d.habits.map { if (it.id == "a") it.copy(order = 1.0) else it })
        assertEquals(listOf("b", "a", "c"), d.liveHabits.map { it.id })
        assertEquals(4, d.habitLevel("2026-12-28"))
        d = d.copy(habits = d.habits.map { if (it.id == "b") it.copy(doneDates = emptyList()) else it })
        assertEquals(2, d.habitLevel("2026-12-28"))
        assertEquals(0, d.habitLevel("2026-12-29"))
        val trip = PlanItem(title = "Trip", date = "2026-12-28", endDate = "2026-12-30")
        assertTrue(trip.isMultiDay)
        assertFalse(trip.copy(repeatDays = listOf(1)).isMultiDay)
    }

    @Test fun explicitNullFieldsStillLoad() {
        val d = PlannerData.load("""{"items":[{"id":"a","title":"A","date":"2026-12-28","endDate":null,"time":null,"duration":null,"repeatDays":[],"doneDates":[],"updatedAt":1,"deleted":false}],
            "habits":[{"id":"h","name":"H","days":[1],"doneDates":[],"updatedAt":1,"deleted":false,"order":null}]}""")
        assertEquals(1, d.items.size)
        assertEquals(1, d.habits.size)
    }

    @Test fun alarmsRingBeforeTheStart() {
        var d = PlannerData(items = listOf(PlanItem(title = "Dentist", date = "2026-12-15", time = 960, alarm = 10),
            PlanItem(title = "Pills", date = "2026-12-15", alarm = 0), PlanItem(title = "No alarm", date = "2026-12-15", time = 600)))
        val now = java.time.LocalDateTime.of(2026, 12, 15, 8, 0)
        val up = d.upcomingAlarms(now, 1)
        assertEquals(listOf("Pills" to "09:00", "Dentist" to "15:50"), up.map { it.first.title to it.third.toLocalTime().toString() })
        d = d.copy(items = d.items.mapIndexed { i, x -> if (i == 0) x.copy(doneDates = listOf("2026-12-15")) else x })
        assertEquals(1, d.upcomingAlarms(now, 1).size)
    }
}
