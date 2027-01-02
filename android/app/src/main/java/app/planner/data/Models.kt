package app.planner.data

import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerialName
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.jsonObject
import java.util.UUID

// Data document — mirrors shared/SPEC.md. Every field has a default so partial JSON decodes.

fun nowMs(): Long = System.currentTimeMillis()
fun newId(): String = UUID.randomUUID().toString()

interface Record {
    val id: String
    val updatedAt: Long
}

@Serializable data class Profile(val name: String = "", val updatedAt: Long = 0)

@Serializable data class ThemeColors(
    val bg: String = "#0B0B0C", val surface: String = "#1A1A1C", val text: String = "#F5F2EE", val accent: String = "#FF5A1F",
)

@Serializable data class Prefs(
    val themeId: String = "ember",
    val custom: ThemeColors? = null,
    val glass: Double = 0.06,
    val corner: Double = 22.0,
    val waterGoal: Int = 8,
    val sleepGoal: Double = 8.0,
    val moveGoal: Int = 30,
    val readingGoal: Int = 20,
    val book: String = "",
    val cardOrder: List<String> = emptyList(),
    val hiddenCards: List<String> = emptyList(),
    /** "fixed" or "floating". Android only shows the order; it keeps floating spots intact for the desktop apps. */
    val layoutMode: String = "fixed",
    val cardPositions: Map<String, CardPos> = emptyMap(),
    val planYear: Int? = null,
    val updatedAt: Long = 0,
) {
    /** Default layout: fixed, default order, nothing hidden, no floating spots. */
    fun resetLayout() = copy(layoutMode = "fixed", cardOrder = emptyList(), hiddenCards = emptyList(), cardPositions = emptyMap())
}

/** Floating card spot: x as a fraction of the Today width, y in points from the top. */
@Serializable data class CardPos(val x: Double = 0.0, val y: Double = 0.0)

/** A project with tasks (SPEC): progress = done / total; the current task is the first "doing" one. */
@Serializable data class ProjectTask(val id: String = newId(), val title: String = "", val status: String = "todo")
@Serializable data class Project(
    override val id: String = newId(), val name: String = "", val notes: String = "", val tasks: List<ProjectTask> = emptyList(),
    override val updatedAt: Long = nowMs(), val deleted: Boolean = false,
) : Record {
    val done get() = tasks.count { it.status == "done" }
    val current get() = tasks.firstOrNull { it.status == "doing" }
}

@Serializable data class PlanItem(
    override val id: String = newId(),
    val title: String = "",
    val date: String? = null,
    val time: Int? = null,
    val duration: Int? = null,
    val repeatDays: List<Int> = emptyList(),
    val doneDates: List<String> = emptyList(),
    override val updatedAt: Long = nowMs(),
    val deleted: Boolean = false,
    /** Last day (inclusive) for a multi-day item, or the day a repeat stops; null = single day / repeats forever. */
    val endDate: String? = null,
    /** When it was added (ms), for Today's Day record. */
    val createdAt: Long? = null,
    val alarm: Int? = null,        // minutes before the start to ring (v1.3); null = no alarm. No time → rings at 9:00
) : Record

@Serializable data class ListItem(
    override val id: String = newId(),
    val title: String = "",
    val done: Boolean = false,
    val createdAt: Long = nowMs(),
    override val updatedAt: Long = nowMs(),
    val deleted: Boolean = false,
) : Record

@Serializable data class Top3Slot(val text: String = "", val done: Boolean = false)

@Serializable data class DayLog(
    override val id: String = "",
    val water: Int = 0,
    val sleep: Double? = null,
    val move: List<Int> = emptyList(),
    val pages: Int = 0,
    val mood: Int? = null,
    val energy: Int? = null,
    val line: String = "",
    val top3: List<Top3Slot> = listOf(Top3Slot(), Top3Slot(), Top3Slot()),
    override val updatedAt: Long = 0,
) : Record

@Serializable data class Habit(
    override val id: String = newId(),
    val name: String = "",
    val days: List<Int> = listOf(1, 2, 3, 4, 5, 6, 7),
    val doneDates: List<String> = emptyList(),
    override val updatedAt: Long = nowMs(),
    val deleted: Boolean = false,
    val order: Double? = null,   // rank in the habit list (v1.2); null sorts by list position
) : Record

@Serializable data class Streak(
    override val id: String = newId(),
    val name: String = "",
    val start: String = DateKey.today(),
    override val updatedAt: Long = nowMs(),
    val deleted: Boolean = false,
) : Record

@Serializable data class GoalStep(val id: String = newId(), val title: String = "", val done: Boolean = false)

@Serializable data class Goal(
    override val id: String = newId(),
    val year: Int = 2027,
    val title: String = "",
    val steps: List<GoalStep> = emptyList(),
    override val updatedAt: Long = nowMs(),
    val deleted: Boolean = false,
) : Record

@Serializable data class YearPlan(
    override val id: String = "",
    val word: String = "",
    val tagline: String = "",
    val ratings: Map<String, Int> = emptyMap(),
    override val updatedAt: Long = 0,
) : Record

@Serializable data class Note(
    override val id: String = newId(),
    val title: String = "",
    val body: String = "",
    val pinned: Boolean = false,
    val createdAt: Long = nowMs(),
    override val updatedAt: Long = nowMs(),
    val deleted: Boolean = false,
) : Record

@Serializable data class TrackerEntry(val checks: List<Int> = emptyList(), val value: Double = 0.0, val text: String = "")

@Serializable enum class TrackerPeriod { @SerialName("day") DAY, @SerialName("week") WEEK, @SerialName("month") MONTH }
@Serializable enum class TrackerKind { @SerialName("checklist") CHECKLIST, @SerialName("counter") COUNTER, @SerialName("number") NUMBER, @SerialName("text") TEXT }

@Serializable data class Tracker(
    override val id: String = newId(),
    val name: String = "",
    val period: TrackerPeriod = TrackerPeriod.WEEK,
    val kind: TrackerKind = TrackerKind.CHECKLIST,
    val items: List<String> = emptyList(),
    val goal: Double? = null,
    val unit: String = "",
    val entries: Map<String, TrackerEntry> = emptyMap(),
    override val updatedAt: Long = nowMs(),
    val deleted: Boolean = false,
) : Record

@Serializable data class PlannerData(
    val schema: Int = 1,
    val profile: Profile = Profile(),
    val prefs: Prefs = Prefs(),
    val items: List<PlanItem> = emptyList(),
    val list: List<ListItem> = emptyList(),
    val days: List<DayLog> = emptyList(),
    val habits: List<Habit> = emptyList(),
    val streaks: List<Streak> = emptyList(),
    val goals: List<Goal> = emptyList(),
    val years: List<YearPlan> = emptyList(),
    val notes: List<Note> = emptyList(),
    val trackers: List<Tracker> = emptyList(),
    val projects: List<Project> = emptyList(),
) {
    fun encode(): String = PlannerJson.encodeToString(serializer(), this)

    companion object {
        /** Tolerant load: unknown keys ignored, missing keys defaulted, a broken record is dropped instead of failing the file. */
        fun load(text: String): PlannerData {
            val root = PlannerJson.parseToJsonElement(text).jsonObject
            fun <T> arr(key: String, s: KSerializer<T>): List<T> =
                (root[key] as? JsonArray).orEmpty().mapNotNull { runCatching { PlannerJson.decodeFromJsonElement(s, it) }.getOrNull() }
            fun <T> obj(key: String, s: KSerializer<T>, d: T): T =
                root[key]?.let { runCatching { PlannerJson.decodeFromJsonElement(s, it) }.getOrNull() } ?: d
            return PlannerData(
                profile = obj("profile", Profile.serializer(), Profile()),
                prefs = obj("prefs", Prefs.serializer(), Prefs()),
                items = arr("items", PlanItem.serializer()),
                list = arr("list", ListItem.serializer()),
                days = arr("days", DayLog.serializer()).filter { it.id.isNotEmpty() },
                habits = arr("habits", Habit.serializer()),
                streaks = arr("streaks", Streak.serializer()),
                goals = arr("goals", Goal.serializer()),
                years = arr("years", YearPlan.serializer()).filter { it.id.isNotEmpty() },
                notes = arr("notes", Note.serializer()),
                trackers = arr("trackers", Tracker.serializer()),
                projects = arr("projects", Project.serializer()),
            )
        }
        fun toJsonElement(d: PlannerData): JsonElement = PlannerJson.encodeToJsonElement(serializer(), d)
        fun fromJsonElement(e: JsonElement): PlannerData = load(e.toString())
    }
}

val PlannerJson = Json {
    ignoreUnknownKeys = true
    coerceInputValues = true
    explicitNulls = false
    encodeDefaults = true
}

/** SPEC merge: per record last-write-wins, tie → incoming. */
object Merge {
    fun <T : Record> records(local: List<T>, incoming: List<T>): List<T> {
        val out = local.toMutableList()
        val index = HashMap<String, Int>()
        local.forEachIndexed { i, r -> index.putIfAbsent(r.id, i) }
        for (r in incoming) {
            val i = index[r.id]
            if (i != null) { if (r.updatedAt >= out[i].updatedAt) out[i] = r }
            else { index[r.id] = out.size; out.add(r) }
        }
        return out
    }

    fun data(a: PlannerData, b: PlannerData) = a.copy(
        profile = if (b.profile.updatedAt >= a.profile.updatedAt) b.profile else a.profile,
        prefs = if (b.prefs.updatedAt >= a.prefs.updatedAt) b.prefs else a.prefs,
        items = records(a.items, b.items),
        list = records(a.list, b.list),
        days = records(a.days, b.days),
        habits = records(a.habits, b.habits),
        streaks = records(a.streaks, b.streaks),
        goals = records(a.goals, b.goals),
        years = records(a.years, b.years),
        notes = records(a.notes, b.notes),
        trackers = records(a.trackers, b.trackers),
        projects = records(a.projects, b.projects),
    )
}
