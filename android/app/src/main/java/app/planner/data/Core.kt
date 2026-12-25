package app.planner.data

import java.time.LocalDate
import java.time.LocalTime
import java.time.temporal.ChronoUnit
import java.time.temporal.IsoFields

/** "yyyy-MM-dd" day keys, ISO weeks, weekday math (Monday-first). */
object DateKey {
    fun today(): String = LocalDate.now().toString()
    fun date(k: String): LocalDate? = runCatching { LocalDate.parse(k) }.getOrNull()
    fun weekday(k: String): Int = date(k)?.dayOfWeek?.value ?: 1
    fun add(days: Int, k: String): String = date(k)?.plusDays(days.toLong())?.toString() ?: k
    fun weekStart(k: String): String = add(-(weekday(k) - 1), k)
    fun weekKey(k: String): String {
        val d = date(k) ?: return k
        return "%04d-W%02d".format(d.get(IsoFields.WEEK_BASED_YEAR), d.get(IsoFields.WEEK_OF_WEEK_BASED_YEAR))
    }
    fun monthKey(k: String) = k.take(7)
    fun periodKey(p: TrackerPeriod, k: String) = when (p) { TrackerPeriod.DAY -> k; TrackerPeriod.WEEK -> weekKey(k); TrackerPeriod.MONTH -> monthKey(k) }
    fun daysBetween(a: String, b: String): Int {
        val x = date(a) ?: return 0; val y = date(b) ?: return 0
        return ChronoUnit.DAYS.between(x, y).toInt()
    }
    fun minutesNow(t: LocalTime = LocalTime.now()) = t.hour * 60 + t.minute
    fun timeLabel(m: Int): String {
        val h = m / 60; val mm = m % 60
        val h12 = if (h % 12 == 0) 12 else h % 12
        val ap = if (h < 12) "am" else "pm"
        return if (mm == 0) "$h12$ap" else "%d:%02d%s".format(h12, mm, ap)
    }
    fun durationLabel(m: Int) = if (m < 60) "$m min" else if (m % 60 == 0) "${m / 60}h" else "${m / 60}h ${m % 60}m"
    val weekdayShort = listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
}

data class Parsed(
    val kind: Kind, val title: String, val date: String?, val time: Int?, val duration: Int?, val repeatDays: List<Int>,
) { enum class Kind { ITEM, LIST } }

/** Natural-language entry ("dentist tue 4pm"). Rules/test vectors: shared/SPEC.md, shared/nlp-cases.json. */
object NLParser {
    val weekdays = mapOf(
        "mon" to 1, "monday" to 1, "tue" to 2, "tues" to 2, "tuesday" to 2, "wed" to 3, "weds" to 3, "wednesday" to 3,
        "thu" to 4, "thur" to 4, "thurs" to 4, "thursday" to 4, "fri" to 5, "friday" to 5,
        "sat" to 6, "saturday" to 6, "sun" to 7, "sunday" to 7,
    )
    val months = mapOf(
        "jan" to 1, "january" to 1, "feb" to 2, "february" to 2, "mar" to 3, "march" to 3, "apr" to 4, "april" to 4,
        "may" to 5, "jun" to 6, "june" to 6, "jul" to 7, "july" to 7, "aug" to 8, "august" to 8,
        "sep" to 9, "sept" to 9, "september" to 9, "oct" to 10, "october" to 10, "nov" to 11, "november" to 11, "dec" to 12, "december" to 12,
    )
    private val unitRe = Regex("^(m|min|mins|minute|minutes|h|hr|hrs|hour|hours)$")

    fun parse(input: String, ref: String = DateKey.today(), defaultDate: String? = null): Parsed? {
        val raw = input.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
        if (raw.isEmpty()) return null
        val low = raw.map { it.lowercase().trim(',', '.', ';', '!') }
        val n = raw.size
        val used = BooleanArray(n)
        var date: String? = null; var time: Int? = null; var duration: Int? = null
        var repeat = listOf<Int>(); var tonight = false

        fun take(from: Int, to: Int) {
            for (i in from..to) used[i] = true
            val p = from - 1
            if (p >= 0 && !used[p] && (low[p] == "at" || low[p] == "on")) used[p] = true
        }
        fun tok(i: Int): String? = if (i < n && !used[i]) low[i] else null

        var i = 0
        while (i < n) {
            val t = tok(i)
            if (t == null) { i++; continue }
            if (t == "for") {
                val d = durationAt(i + 1, low, used)
                if (d != null) { duration = d.first; take(i, i + d.second); i += d.second + 1; continue }
            }
            if (t == "every") {
                var j = i + 1; val days = mutableListOf<Int>()
                while (true) {
                    val x = tok(j) ?: break
                    when {
                        weekdays[x] != null -> days += weekdays.getValue(x)
                        x == "day" -> { days.clear(); days += 1..7 }
                        x == "weekday" || x == "weekdays" -> days += 1..5
                        x == "weekend" || x == "weekends" -> days += listOf(6, 7)
                        x != "and" -> break
                    }
                    j++
                }
                if (days.isNotEmpty()) { repeat = days.toSortedSet().toList(); take(i, j - 1); i = j; continue }
            }
            when (t) {
                "daily" -> { repeat = (1..7).toList(); take(i, i); i++; continue }
                "weekdays" -> { repeat = (1..5).toList(); take(i, i); i++; continue }
                "weekends" -> { repeat = listOf(6, 7); take(i, i); i++; continue }
            }
            val tm = timeAt(i, low, used)
            if (tm != null) { time = tm.first; take(i, i + tm.second - 1); i += tm.second; continue }
            when (t) {
                "today" -> { date = ref; take(i, i); i++; continue }
                "tonight" -> { date = ref; tonight = true; take(i, i); i++; continue }
                "tomorrow", "tmrw" -> { date = DateKey.add(1, ref); take(i, i); i++; continue }
            }
            if (t == "next") {
                val wd = tok(i + 1)?.let { weekdays[it] }
                if (wd != null) { date = nextWeekday(wd, ref, false); take(i, i + 1); i += 2; continue }
            }
            val wd = weekdays[t]
            if (wd != null) { date = nextWeekday(wd, ref, true); take(i, i); i++; continue }
            val mo = months[t]
            if (mo != null) {
                val after = tok(i + 1)?.let(::dayNumber)
                if (after != null) { date = monthDay(mo, after, ref); take(i, i + 1); i += 2; continue }
                val before = if (i > 0) tok(i - 1)?.let(::dayNumber) else null
                if (before != null) { date = monthDay(mo, before, ref); take(i - 1, i); i++; continue }
            }
            i++
        }

        if (tonight && time == null) time = 19 * 60
        val isItem = date != null || time != null || repeat.isNotEmpty()
        if (!isItem) return Parsed(Parsed.Kind.LIST, capitalized(raw.joinToString(" ")), null, null, null, emptyList())
        val title = capitalized(raw.indices.filter { !used[it] }.joinToString(" ") { raw[it] })
        return Parsed(Parsed.Kind.ITEM, title.ifEmpty { "Untitled" }, date ?: defaultDate ?: ref, time, duration, repeat)
    }

    fun capitalized(s: String): String = s.trim().replaceFirstChar { it.uppercase() }

    fun nextWeekday(wd: Int, ref: String, allowToday: Boolean): String {
        var off = (wd - DateKey.weekday(ref) + 7) % 7
        if (off == 0 && !allowToday) off = 7
        return DateKey.add(off, ref)
    }

    fun dayNumber(s: String): Int? = s.replace(Regex("(st|nd|rd|th)$"), "").toIntOrNull()?.takeIf { it in 1..31 }

    fun monthDay(m: Int, d: Int, ref: String): String {
        val y = ref.take(4).toIntOrNull() ?: 2026
        val k = "%04d-%02d-%02d".format(y, m, d)
        return if (k < ref) "%04d-%02d-%02d".format(y + 1, m, d) else k
    }

    fun timeAt(i: Int, low: List<String>, used: BooleanArray): Pair<Int, Int>? {
        if (i >= low.size || used[i]) return null
        val t = low[i]
        if (t == "noon") return 720 to 1
        if (t == "midnight") return 0 to 1
        Regex("^(\\d{1,2})(?::(\\d{2}))?(am|pm|a|p)$").find(t)?.let { m -> return ampm(m.groupValues[1], m.groupValues[2], m.groupValues[3])?.let { it to 1 } }
        Regex("^(\\d{1,2})(?::(\\d{2}))?$").find(t)?.let { m ->
            if (i + 1 < low.size && !used[i + 1] && low[i + 1] in listOf("am", "pm", "a.m.", "p.m.")) {
                return ampm(m.groupValues[1], m.groupValues[2], low[i + 1])?.let { it to 2 }
            }
        }
        Regex("^(\\d{1,2}):(\\d{2})$").find(t)?.let { m ->
            val h = m.groupValues[1].toInt(); val mm = m.groupValues[2].toInt()
            if (h < 24 && mm < 60) return h * 60 + mm to 1
        }
        return null
    }

    fun ampm(h: String, m: String, suffix: String): Int? {
        var hh = h.toIntOrNull()?.takeIf { it in 1..12 } ?: return null
        val mm = m.toIntOrNull() ?: 0
        if (mm >= 60) return null
        if (hh == 12) hh = 0
        return (hh + if (suffix.startsWith("p")) 12 else 0) * 60 + mm
    }

    fun durationAt(i: Int, low: List<String>, used: BooleanArray): Pair<Int, Int>? {
        if (i >= low.size || used[i]) return null
        val t = low[i]
        Regex("^(\\d+)h(\\d{1,2})m?$").find(t)?.let { m -> return m.groupValues[1].toInt() * 60 + m.groupValues[2].toInt() to 1 }
        Regex("^(\\d+(?:\\.\\d+)?)(m|min|mins|minute|minutes|h|hr|hrs|hour|hours)$").find(t)?.let { m ->
            return minutes(m.groupValues[1].toDouble(), m.groupValues[2]) to 1
        }
        val v = t.toDoubleOrNull()
        if (v != null && i + 1 < low.size && !used[i + 1] && unitRe.matches(low[i + 1])) return minutes(v, low[i + 1]) to 2
        return null
    }

    private fun minutes(v: Double, unit: String) = if (unit.startsWith("h")) Math.round(v * 60).toInt() else Math.round(v).toInt()
}

// MARK: read-only queries (shared by app and widgets)

fun PlanItem.occurs(k: String): Boolean {
    if (deleted) return false
    val start = date ?: return false
    if (repeatDays.isEmpty()) return start == k
    return k >= start && DateKey.weekday(k) in repeatDays
}
fun PlanItem.isDone(k: String) = k in doneDates

fun Habit.isDue(k: String) = !deleted && DateKey.weekday(k) in days
fun Habit.streak(today: String): Int {
    val done = doneDates.toHashSet()
    var k = if (today in done) today else DateKey.add(-1, today)
    var n = 0
    repeat(1000) {
        if (isDue(k)) { if (k !in done) return n; n++ }
        k = DateKey.add(-1, k)
    }
    return n
}

val PlannerData.liveItems get() = items.filter { !it.deleted }
val PlannerData.liveHabits get() = habits.filter { !it.deleted }
val PlannerData.liveList get() = list.filter { !it.deleted }
val PlannerData.liveStreaks get() = streaks.filter { !it.deleted }
val PlannerData.liveNotes get() = notes.filter { !it.deleted }
val PlannerData.liveTrackers get() = trackers.filter { !it.deleted }
val PlannerData.liveProjects get() = projects.filter { !it.deleted }
fun PlannerData.liveGoals(year: Int) = goals.filter { !it.deleted && it.year == year }
fun PlannerData.day(k: String) = days.firstOrNull { it.id == k } ?: DayLog(id = k)

fun PlannerData.itemsOn(k: String): List<PlanItem> =
    liveItems.filter { it.occurs(k) }.sortedWith(compareBy<PlanItem>({ it.time != null }, { it.time ?: 0 }, { it.title }))

fun PlannerData.score(k: String): Pair<Int, Int> {
    val its = itemsOn(k)
    val top = day(k).top3.filter { it.text.isNotBlank() }
    val hs = liveHabits.filter { it.isDue(k) }
    val done = its.count { it.isDone(k) } + top.count { it.done } + hs.count { k in it.doneDates }
    return done to (its.size + top.size + hs.size)
}
fun PlannerData.scoreFraction(k: String): Double = score(k).let { (d, t) -> if (t == 0) 0.0 else d.toDouble() / t }

fun PlannerData.dayStatus(k: String): String {
    val its = itemsOn(k)
    if (its.isEmpty()) return "Nothing planned yet."
    val open = its.count { !it.isDone(k) }
    return if (open == 0) "All done for today. Nice." else "$open still open today."
}

fun PlannerData.nextUp(k: String, after: Int): PlanItem? = itemsOn(k).firstOrNull { !it.isDone(k) && (it.time ?: -1) >= after }

val PlannerData.planYear: Int get() = prefs.planYear ?: LocalDate.now().let { it.year + if (it.monthValue == 12) 1 else 0 }
fun PlannerData.yearPlan(y: Int) = years.firstOrNull { it.id == y.toString() } ?: YearPlan(id = y.toString())
fun PlannerData.sleepAverage(k: String, nights: Int = 7): Double? =
    (0 until nights).mapNotNull { day(DateKey.add(-it, k)).sleep }.takeIf { it.isNotEmpty() }?.average()

object LifeAreas { val all = listOf("Body", "Mind", "Work", "Money", "Love", "Family", "Fun", "Growth") }

// MARK: Week calendar (SPEC "Week calendar")

/** Minutes covered on its date; null for all-day items. */
val PlanItem.span: IntRange? get() = time?.let { it until it + (duration ?: 45) }

/** The item after dragging its occurrence on [day] to [target] at [minutes] (snapped to 15, kept inside the day). */
fun PlanItem.moved(day: String, target: String, minutes: Int): PlanItem {
    val length = duration ?: 45
    val snapped = (Math.round(minutes / 15.0) * 15).toInt()
    var n = copy(time = snapped.coerceIn(0, maxOf(0, 24 * 60 - length)), updatedAt = nowMs())
    if (repeatDays.isEmpty()) {
        n = n.copy(date = target, doneDates = doneDates.map { if (it == day) target else it })
    } else if (target != day) {
        val old = DateKey.weekday(day); val new = DateKey.weekday(target)
        val days = repeatDays.filter { it != old }.let { if (new in it) it else it + new }.sorted()
        n = n.copy(repeatDays = days, date = if (date != null && target < date) target else date)
    }
    return n
}

/** Ids of timed events on [k] that overlap another timed event that day. */
fun PlannerData.collisions(k: String): Set<String> {
    val timed = itemsOn(k).mapNotNull { it.span?.let { s -> it.id to s } }
    val out = mutableSetOf<String>()
    for (i in timed.indices) for (j in i + 1 until timed.size) {
        val (a, b) = timed[i].second to timed[j].second
        if (a.first < b.last + 1 && b.first < a.last + 1) { out += timed[i].first; out += timed[j].first }
    }
    return out
}

/** Any collision in the Mon–Sun week containing [k] (drives the ▲ on the Week tab). */
fun PlannerData.hasCollisionInWeek(k: String): Boolean {
    val start = DateKey.weekStart(k)
    return (0 until 7).any { collisions(DateKey.add(it, start)).isNotEmpty() }
}
