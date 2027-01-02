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
    val endDate: String? = null,   // "3 days" / "for 2 weeks": last day (a repeat stops after it)
    val alarm: Int? = null,        // "alarm" / "alarm 10 min before": minutes before the start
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
        // "2pm-3:30pm" / "2-3pm" → three tokens, so the range rule below sees them
        val hyphen = Regex("(?i)^(\\d{1,2}(?::\\d{2})?(?:am|pm|a|p)?)[-–—](\\d{1,2}(?::\\d{2})?(?:am|pm|a|p)?)$")
        val raw = input.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
            .flatMap { w -> hyphen.find(w)?.let { listOf(it.groupValues[1], "-", it.groupValues[2]) } ?: listOf(w) }
        if (raw.isEmpty()) return null
        val low = raw.map { it.lowercase().trim(',', '.', ';', '!') }
        val n = raw.size
        val used = BooleanArray(n)
        var date: String? = null; var time: Int? = null; var duration: Int? = null
        var repeat = listOf<Int>(); var tonight = false; var span = 0; var alarm: Int? = null
        val tmrw = setOf("tomorrow", "tmrw", "tmr")

        fun take(from: Int, to: Int) {
            for (i in from..to) used[i] = true
            val p = from - 1
            if (p >= 0 && !used[p] && low[p] in listOf("at", "on", "from")) used[p] = true
        }
        fun tok(i: Int): String? = if (i < n && !used[i]) low[i] else null

        var i = 0
        while (i < n) {
            val t = tok(i)
            if (t == null) { i++; continue }
            // alarm / reminder, optionally "alarm 10 min before", "remind me 15 min before"
            if (t == "alarm" || t == "reminder" || (t == "remind" && tok(i + 1) == "me")) {
                var j = i + (if (t == "remind") 2 else 1); var before = 0
                val d = durationAt(j, low, used)
                if (d != null && tok(j + d.second) == "before") { before = d.first; j += d.second + 1 }
                alarm = before; take(i, j - 1)
                if (i > 0 && !used[i - 1] && low[i - 1] in listOf("with", "set")) used[i - 1] = true
                i = j; continue
            }
            // "the day after tomorrow", "day after tomorrow", "next to next day" → in 2 days; "next day" → tomorrow
            if (t == "the" && tok(i + 1) == "day" && tok(i + 2) == "after" && tok(i + 3) in tmrw) { date = DateKey.add(2, ref); take(i, i + 3); i += 4; continue }
            if (t == "day" && tok(i + 1) == "after" && tok(i + 2) in tmrw) { date = DateKey.add(2, ref); take(i, i + 2); i += 3; continue }
            if (t == "next" && tok(i + 1) == "to" && tok(i + 2) == "next" && tok(i + 3) == "day") { date = DateKey.add(2, ref); take(i, i + 3); i += 4; continue }
            if (t == "overmorrow") { date = DateKey.add(2, ref); take(i, i); i++; continue }
            if (t == "next" && tok(i + 1) == "day") { date = DateKey.add(1, ref); take(i, i + 1); i += 2; continue }
            if (t == "for" || t == "next") {
                val sp = spanAt(i + 1, low, used, afterFor = true)
                if (sp != null) { span = sp.first; take(i, i + sp.second); i += sp.second + 1; continue }
            }
            spanAt(i, low, used, afterFor = false)?.let { sp -> span = sp.first; take(i, i + sp.second - 1); i += sp.second; continue }
            // time ranges: "2pm to 3:30pm", "1:30 to 2:30"
            rangeAt(i, low, used)?.let { (a, b, len) -> time = a; duration = b - a; take(i, i + len - 1); i += len; continue }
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
                "tomorrow", "tmrw", "tmr" -> { date = DateKey.add(1, ref); take(i, i); i++; continue }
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
        val isItem = date != null || time != null || repeat.isNotEmpty() || span > 0 || alarm != null
        if (!isItem) return Parsed(Parsed.Kind.LIST, capitalized(input.trim().split(Regex("\\s+")).joinToString(" ")), null, null, null, emptyList())
        val title = capitalized(raw.indices.filter { !used[it] }.joinToString(" ") { raw[it] })
        val start = date ?: defaultDate ?: ref
        return Parsed(Parsed.Kind.ITEM, title.ifEmpty { "Untitled" }, start, time, duration, repeat, if (span > 1) DateKey.add(span - 1, start) else null, alarm)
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

    /** A clock reading that may lack am/pm ("2", "2:30"); only used inside a range. */
    private class Clock(val m: Int, val h: Int, val mm: Int, val suffix: Boolean, val colon: Boolean, val n: Int) {
        val ambiguous get() = !suffix && h in 1..12
        val both get() = ((h % 12) * 60 + mm).let { listOf(it, it + 720) }
    }
    private fun clockAt(i: Int, low: List<String>, used: BooleanArray): Clock? {
        if (i >= low.size || used[i]) return null
        val t = low[i]
        timeAt(i, low, used)?.let { (m, len) -> if (!Regex("^\\d{1,2}:\\d{2}$").matches(t)) return Clock(m, 0, 0, true, false, len) }
        val m = Regex("^(\\d{1,2})(?::(\\d{2}))?$").find(t) ?: return null
        val h = m.groupValues[1].toInt(); val mm = m.groupValues[2].toIntOrNull() ?: 0
        if (h > 23 || mm > 59) return null
        return Clock(h * 60 + mm, h, mm, false, m.groupValues[2].isNotEmpty(), 1)
    }
    private val rangeSeparators = setOf("to", "till", "til", "until", "-", "–", "—")

    /**
     * "2pm to 3:30pm", "2-3pm", "1:30 to 2:30" → (start, end, tokens). Missing am/pm: the end is the first such time after the
     * start, the start the last before the end; with neither, 1–6 o'clock means afternoon. Needs a colon, am/pm, noon or
     * midnight somewhere, so "pages 10 to 20" stays text.
     */
    fun rangeAt(i: Int, low: List<String>, used: BooleanArray): Triple<Int, Int, Int>? {
        val a = clockAt(i, low, used) ?: return null
        val sep = i + a.n
        if (sep >= low.size || used[sep] || low[sep] !in rangeSeparators) return null
        val b = clockAt(sep + 1, low, used) ?: return null
        if (!(a.suffix || b.suffix || a.colon || b.colon)) return null
        val start: Int?; val end: Int?
        when {
            !a.ambiguous && !b.ambiguous -> { start = a.m; end = b.m }
            a.ambiguous && !b.ambiguous -> { end = b.m; start = a.both.lastOrNull { it < b.m } }
            else -> { val s = if (a.ambiguous) a.both[if (a.h <= 6 || a.h == 12) 1 else 0] else a.m; start = s; end = b.both.firstOrNull { it > s } }
        }
        if (start == null || end == null || end <= start) return null
        return Triple(start, end, a.n + 1 + b.n)
    }

    private val numberWords = mapOf("a" to 1, "an" to 1, "one" to 1, "two" to 2, "three" to 3, "four" to 4, "five" to 5, "six" to 6, "seven" to 7, "eight" to 8, "nine" to 9, "ten" to 10)

    /** "3 days", "two weeks", "3-day" → (days, tokens). "a"/"an" only after "for" / "next" ("for a week"). */
    fun spanAt(i: Int, low: List<String>, used: BooleanArray, afterFor: Boolean): Pair<Int, Int>? {
        if (i >= low.size || used[i]) return null
        val t = low[i]
        Regex("^(\\d{1,3})-?(day|days|week|weeks)$").find(t)?.let { m ->
            val v = m.groupValues[1].toInt(); if (v > 0) return v * (if (m.groupValues[2].startsWith("w")) 7 else 1) to 1
        }
        val v = if (Regex("^\\d{1,3}$").matches(t)) t.toInt() else if (afterFor || t !in listOf("a", "an")) numberWords[t] else null
        if (v == null || v <= 0 || i + 1 >= low.size || used[i + 1] || low[i + 1] !in listOf("day", "days", "week", "weeks")) return null
        return v * (if (low[i + 1].startsWith("w")) 7 else 1) to 2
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
    if (endDate != null && k > endDate) return false
    if (repeatDays.isEmpty()) return if (endDate == null) start == k else k >= start
    return k >= start && DateKey.weekday(k) in repeatDays
}
/** "Dec 28 → Dec 30" for multi-day items, "until Jan 5" for repeats that stop; "" otherwise. */
val PlanItem.spanLabel: String get() {
    val end = endDate ?: return ""; val start = date ?: return ""
    if (end == start) return ""
    val f = { k: String -> java.time.LocalDate.parse(k).format(java.time.format.DateTimeFormatter.ofPattern("MMM d")) }
    return if (repeatDays.isEmpty()) "${f(start)} → ${f(end)}" else "until ${f(end)}"
}
fun PlanItem.isDone(k: String) = k in doneDates
/** A one-off item that lasts more than one day: drawn as one block across its days. */
val PlanItem.isMultiDay: Boolean get() = repeatDays.isEmpty() && date != null && (endDate ?: "") > date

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
/** Live habits in the user's order (`order`, else list position). */
val PlannerData.liveHabits: List<Habit> get() = habits.withIndex().filter { !it.value.deleted }
    .sortedWith(compareBy({ it.value.order ?: it.index.toDouble() }, { it.index })).map { it.value }

/**
 * Alarms due after `now` within `days` days: each item occurrence with an alarm, not done, ringing at its start minus
 * `alarm` minutes (items without a time ring at 9:00). Sorted by when they ring.
 */
fun PlannerData.upcomingAlarms(now: java.time.LocalDateTime, days: Int = 14): List<Triple<PlanItem, String, java.time.LocalDateTime>> {
    val today = now.toLocalDate()
    val out = mutableListOf<Triple<PlanItem, String, java.time.LocalDateTime>>()
    for (n in -1..days) {   // -1: an alarm set well before a start just after midnight rings the evening before
        val day = today.plusDays(n.toLong())
        val k = day.toString()
        for (it in itemsOn(k)) {
            val before = it.alarm ?: continue
            if (it.isDone(k)) continue
            val at = day.atStartOfDay().plusMinutes(((it.time ?: (9 * 60)) - before).toLong())
            if (at.isAfter(now)) out += Triple(it, k, at)
        }
    }
    return out.sortedBy { it.third }
}

/** Habit graph shade for a day, GitHub style: 0 = nothing done … 4 = every habit due that day done. */
fun PlannerData.habitLevel(k: String): Int {
    val hs = habits.filter { !it.deleted }   // order doesn't matter here: skip liveHabits' sort (called per graph square)
    val done = hs.count { k in it.doneDates }
    if (done == 0) return 0
    val due = maxOf(done, hs.count { it.isDue(k) })
    return minOf(4, Math.ceil(done.toDouble() / due * 4).toInt())
}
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
        // a multi-day item moves as a whole: every date in its span shifts by the same number of days
        val delta = DateKey.daysBetween(day, target)
        n = n.copy(date = date?.let { DateKey.add(delta, it) } ?: target, endDate = endDate?.let { DateKey.add(delta, it) },
            doneDates = doneDates.map { if (it == day) target else it })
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

/** Everything recorded on day k (Today's Day record). */
data class DayRecord(val addedItems: List<PlanItem>, val addedList: List<ListItem>, val addedNotes: List<Note>, val doneItems: List<PlanItem>, val habitsDone: List<Habit>, val log: DayLog)
fun PlannerData.record(k: String): DayRecord {
    val on = { ms: Long? -> ms != null && java.time.Instant.ofEpochMilli(ms).atZone(java.time.ZoneId.systemDefault()).toLocalDate().toString() == k }
    return DayRecord(items.filter { !it.deleted && on(it.createdAt) }, list.filter { !it.deleted && on(it.createdAt) }, notes.filter { !it.deleted && on(it.createdAt) },
        itemsOn(k).filter { k in it.doneDates }, habits.filter { !it.deleted && k in it.doneDates }, day(k))
}
/** A year in numbers (Year tab, looking back). */
data class YearStats(val activeDays: Int, val avgScore: Double, val habitChecks: Int, val itemsDone: Int, val water: Int, val pages: Int, val moveMin: Int, val lines: Int, val avgSleep: Double?, val goalsDone: Int, val goals: Int)
fun PlannerData.yearStats(y: Int, today: String): YearStats {
    val p = "$y-"; val ds = days.filter { it.id.startsWith(p) && it.id <= today }
    val sl = ds.mapNotNull { it.sleep }
    val gs = goals.filter { !it.deleted && it.year == y }
    var k = "$y-01-01"; var active = 0; var total = 0.0
    while (k.startsWith(p) && k <= today) { val f = scoreFraction(k); if (f > 0) { active++; total += f }; k = DateKey.add(1, k) }
    return YearStats(active, if (active > 0) total / active else 0.0,
        habits.filter { !it.deleted }.sumOf { h -> h.doneDates.count { it.startsWith(p) } }, items.sumOf { i -> i.doneDates.count { it.startsWith(p) } },
        ds.sumOf { it.water }, ds.sumOf { it.pages }, ds.sumOf { it.move.sum() }, ds.count { it.line.isNotBlank() },
        if (sl.isEmpty()) null else sl.average(), gs.count { g -> g.steps.isNotEmpty() && g.steps.all { it.done } }, gs.size)
}
