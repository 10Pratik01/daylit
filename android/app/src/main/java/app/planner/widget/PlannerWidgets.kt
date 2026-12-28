package app.planner.widget

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Paint
import android.graphics.RectF
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.glance.*
import androidx.glance.action.ActionParameters
import androidx.glance.action.actionParametersOf
import androidx.glance.action.actionStartActivity
import androidx.glance.action.clickable
import androidx.glance.appwidget.*
import androidx.glance.appwidget.action.ActionCallback
import androidx.glance.appwidget.action.actionRunCallback
import androidx.glance.layout.*
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextDecoration
import androidx.glance.text.TextStyle
import androidx.glance.unit.ColorProvider
import app.planner.MainActivity
import app.planner.data.*
import app.planner.ui.Theme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter

object PlannerWidgets {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private var pending: Job? = null
    /** Debounced: a burst of saves (typing, +/- taps) redraws the widgets once, 1.5 s after the last one. */
    @Synchronized
    fun refresh(context: Context) {
        pending?.cancel()
        val app = context.applicationContext
        pending = scope.launch {
            delay(1500)
            runCatching {
                TodayWidget().updateAll(app); WaterWidget().updateAll(app)
                HabitsWidget().updateAll(app); UpNextWidget().updateAll(app); HabitGraphWidget().updateAll(app)
            }
        }
    }
}

private fun c(color: Color) = ColorProvider(color)
private fun txt(color: Color, size: Int, bold: Boolean = false, strike: Boolean = false) =
    TextStyle(color = c(color), fontSize = size.sp, fontWeight = if (bold) FontWeight.Bold else FontWeight.Normal, textDecoration = if (strike) TextDecoration.LineThrough else null)

private fun ringBitmap(progress: Float, th: Theme, px: Int = 160): Bitmap {
    val bmp = Bitmap.createBitmap(px, px, Bitmap.Config.ARGB_8888)
    val cv = android.graphics.Canvas(bmp)
    val sw = px * 0.12f
    val r = RectF(sw / 2, sw / 2, px - sw / 2, px - sw / 2)
    val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = sw; strokeCap = Paint.Cap.ROUND }
    p.color = th.text.copy(alpha = 0.12f).toArgb(); cv.drawArc(r, 0f, 360f, false, p)
    p.color = th.accent.toArgb(); cv.drawArc(r, -90f, 360f * progress.coerceIn(0.001f, 1f), false, p)
    return bmp
}

@Composable
private fun Shell(th: Theme, tab: String, content: @Composable ColumnScope.() -> Unit) {
    Column(
        GlanceModifier.fillMaxSize().background(c(th.bg)).cornerRadius(20.dp).padding(14.dp)
            .clickable(actionStartActivity<MainActivity>(actionParametersOf(ActionParameters.Key<String>("tab") to tab))),
        content = content,
    )
}

/** The theme this device uses (its own look if it has one). */
@Composable
private fun widgetTheme(d: PlannerData): Theme { val dev by Repo.device.collectAsState(); return Theme.from(d.lookPrefs(dev)) }

@Composable
private fun Label(text: String, th: Theme) = Text(text.uppercase(), style = txt(th.text.copy(alpha = 0.6f), 10, bold = true))

@Composable
private fun Check(done: Boolean, th: Theme) = Box(
    GlanceModifier.size(18.dp).cornerRadius(9.dp).background(c(if (done) th.accent else th.text.copy(alpha = 0.15f))),
    contentAlignment = Alignment.Center,
) { if (done) Text("✓", style = txt(th.onAccent, 11, bold = true)) }

// Glance keeps a widget's composition alive between updates, so read live state: a value captured in
// provideGlance would keep showing the data from when the session started.
private fun start(context: Context) = Repo.init(context)

// MARK: Today

class TodayWidget : GlanceAppWidget() {
    override val sizeMode = SizeMode.Exact
    override suspend fun provideGlance(context: Context, id: GlanceId) {
        start(context)
        provideContent { val d by Repo.data.collectAsState(); TodayContent(d) }
    }
}

@Composable
private fun TodayContent(d: PlannerData) {
    val th = widgetTheme(d)
    val now = LocalDateTime.now()
    val k = now.toLocalDate().toString()
    val frac = d.scoreFraction(k).toFloat()
    val next = d.nextUp(k, DateKey.minutesNow(now.toLocalTime()))
    val top = d.day(k).top3.filter { it.text.isNotEmpty() }
    val size = LocalSize.current
    Shell(th, "today") {
        Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
            Column(GlanceModifier.defaultWeight()) {
                Label(now.format(DateTimeFormatter.ofPattern("EEEE")), th)
                Row {
                    Text(now.format(DateTimeFormatter.ofPattern("MMM")).uppercase() + " ", style = txt(th.text, 30, bold = true))
                    Text(now.dayOfMonth.toString(), style = txt(th.accent, 30, bold = true))
                }
            }
            Box(GlanceModifier.size(48.dp), contentAlignment = Alignment.Center) {
                Image(ImageProvider(ringBitmap(frac, th)), "Progress", GlanceModifier.fillMaxSize())
                Text("${(frac * 100).toInt()}%", style = txt(th.text, 12, bold = true))
            }
        }
        Spacer(GlanceModifier.height(6.dp))
        if (next != null) {
            Label("Next up", th)
            Text(next.title + (next.time?.let { " · " + DateKey.timeLabel(it) } ?: ""), style = txt(th.text, 13, bold = true), maxLines = 1)
        } else Text(d.dayStatus(k), style = txt(th.muted, 12))
        if (size.height > 160.dp && top.isNotEmpty()) {
            Spacer(GlanceModifier.height(6.dp)); Label("Top 3", th)
            top.forEach { s ->
                Row(verticalAlignment = Alignment.CenterVertically, modifier = GlanceModifier.padding(vertical = 2.dp)) {
                    Check(s.done, th); Spacer(GlanceModifier.width(6.dp))
                    Text(s.text, style = txt(if (s.done) th.muted else th.text, 12, strike = s.done), maxLines = 1)
                }
            }
        }
        if (size.height > 280.dp) {
            Spacer(GlanceModifier.height(6.dp)); Label("Today's plan", th)
            d.itemsOn(k).take(6).forEach { it ->
                Row(verticalAlignment = Alignment.CenterVertically, modifier = GlanceModifier.padding(vertical = 2.dp)
                    .clickable(actionRunCallback<ToggleItemAction>(actionParametersOf(IdKey to it.id)))) {
                    Check(it.isDone(k), th); Spacer(GlanceModifier.width(6.dp))
                    Text(it.time?.let(DateKey::timeLabel) ?: "—", style = txt(th.muted, 10), modifier = GlanceModifier.width(48.dp))
                    Text(it.title, style = txt(if (it.isDone(k)) th.muted else th.text, 12, strike = it.isDone(k)), maxLines = 1)
                }
            }
        }
    }
}

// MARK: Water

class WaterWidget : GlanceAppWidget() {
    override suspend fun provideGlance(context: Context, id: GlanceId) {
        start(context)
        provideContent {
            val d by Repo.data.collectAsState()
            val th = widgetTheme(d)
            val goal = maxOf(1, d.prefs.waterGoal)
            val n = d.day(DateKey.today()).water
            Shell(th, "today") {
                Label("Water", th)
                Row(verticalAlignment = Alignment.Bottom) {
                    Text("$n", style = txt(th.text, 36, bold = true)); Text(" /$goal", style = txt(th.muted, 12))
                }
                Row(GlanceModifier.fillMaxWidth().height(6.dp).cornerRadius(3.dp).background(c(th.text.copy(alpha = 0.12f)))) {
                    val filled = (n.toFloat() / goal).coerceIn(0f, 1f)
                    if (filled > 0) Box(GlanceModifier.fillMaxHeight().width((filled * 120).dp).cornerRadius(3.dp).background(c(th.accent))) {}
                }
                Spacer(GlanceModifier.defaultWeight())
                Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Box(GlanceModifier.size(34.dp).cornerRadius(17.dp).background(c(th.text.copy(alpha = 0.1f)))
                        .clickable(actionRunCallback<WaterAction>(actionParametersOf(DeltaKey to -1))), contentAlignment = Alignment.Center) { Text("−", style = txt(th.text, 18, bold = true)) }
                    Spacer(GlanceModifier.defaultWeight())
                    Box(GlanceModifier.size(42.dp).cornerRadius(21.dp).background(c(th.accent))
                        .clickable(actionRunCallback<WaterAction>(actionParametersOf(DeltaKey to 1))), contentAlignment = Alignment.Center) { Text("+", style = txt(th.onAccent, 20, bold = true)) }
                }
            }
        }
    }
}

// MARK: Habits

class HabitsWidget : GlanceAppWidget() {
    override suspend fun provideGlance(context: Context, id: GlanceId) {
        start(context)
        provideContent {
            val d by Repo.data.collectAsState()
            val th = widgetTheme(d)
            val k = DateKey.today()
            val due = d.liveHabits.filter { it.isDue(k) }
            Shell(th, "today") {
                Row(GlanceModifier.fillMaxWidth()) {
                    Box(GlanceModifier.defaultWeight()) { Label("Habits", th) }
                    Text("${due.count { k in it.doneDates }}/${due.size} today", style = txt(th.muted, 10))
                }
                if (due.isEmpty()) Text("No habits due today", style = txt(th.muted, 12))
                due.take(6).forEach { h ->
                    Row(GlanceModifier.fillMaxWidth().padding(vertical = 3.dp).clickable(actionRunCallback<ToggleHabitAction>(actionParametersOf(IdKey to h.id))),
                        verticalAlignment = Alignment.CenterVertically) {
                        Check(k in h.doneDates, th); Spacer(GlanceModifier.width(8.dp))
                        Text(h.name, style = txt(th.text, 13, bold = true), maxLines = 1, modifier = GlanceModifier.defaultWeight())
                        Text("${h.streak(k)}d", style = txt(th.muted, 10))
                    }
                }
            }
        }
    }
}

// MARK: Habit graph

/** Weeks as columns, Monday…Sunday down, GitHub style; future days left empty. */
private fun heatBitmap(d: PlannerData, k: String, weeks: Int, th: Theme, cell: Int = 26, gap: Int = 6): Bitmap {
    val bmp = Bitmap.createBitmap(weeks * (cell + gap) - gap, 7 * (cell + gap) - gap, Bitmap.Config.ARGB_8888)
    val cv = android.graphics.Canvas(bmp)
    val p = Paint(Paint.ANTI_ALIAS_FLAG)
    val first = DateKey.add(-7 * (weeks - 1), DateKey.weekStart(k))
    for (w in 0 until weeks) for (r in 0 until 7) {
        val day = DateKey.add(w * 7 + r, first)
        if (day > k) continue
        val l = d.habitLevel(day)
        p.style = Paint.Style.FILL
        p.color = (if (l == 0) th.text.copy(alpha = 0.09f) else th.accent.copy(alpha = listOf(0.3f, 0.5f, 0.75f, 1f)[l - 1])).toArgb()
        val rect = RectF((w * (cell + gap)).toFloat(), (r * (cell + gap)).toFloat(), (w * (cell + gap) + cell).toFloat(), (r * (cell + gap) + cell).toFloat())
        cv.drawRoundRect(rect, cell * 0.25f, cell * 0.25f, p)
        if (day == k) { p.style = Paint.Style.STROKE; p.strokeWidth = 3f; p.color = th.text.copy(alpha = 0.7f).toArgb(); cv.drawRoundRect(rect, cell * 0.25f, cell * 0.25f, p) }
    }
    return bmp
}

class HabitGraphWidget : GlanceAppWidget() {
    override val sizeMode: SizeMode = SizeMode.Exact
    override suspend fun provideGlance(context: Context, id: GlanceId) {
        start(context)
        provideContent {
            val d by Repo.data.collectAsState()
            val th = widgetTheme(d)
            val k = DateKey.today()
            val size = LocalSize.current
            val weeks = ((size.width.value - 28) / 15).toInt().coerceIn(6, 26)
            val first = DateKey.add(-7 * (weeks - 1), DateKey.weekStart(k))
            val checks = d.liveHabits.sumOf { h -> h.doneDates.count { it in first..k } }
            Shell(th, "habits") {
                Row(GlanceModifier.fillMaxWidth()) {
                    Box(GlanceModifier.defaultWeight()) { Label("Habit graph", th) }
                    Text("$checks check-ins", style = txt(th.muted, 10))
                }
                Spacer(GlanceModifier.height(8.dp))
                Image(ImageProvider(heatBitmap(d, k, weeks, th)), "Habit graph: the brighter a day, the more habits done",
                    modifier = GlanceModifier.fillMaxWidth().defaultWeight(), contentScale = androidx.glance.layout.ContentScale.Fit)
                if (size.height.value > 150) Row(GlanceModifier.fillMaxWidth().padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(java.time.LocalDate.parse(first).format(DateTimeFormatter.ofPattern("MMM d")), style = txt(th.muted, 9), modifier = GlanceModifier.defaultWeight())
                    Text("Less ", style = txt(th.muted, 9))
                    (0..4).forEach { l ->
                        Box(GlanceModifier.size(9.dp).cornerRadius(2.dp).background(c(if (l == 0) th.text.copy(alpha = 0.09f) else th.accent.copy(alpha = listOf(0.3f, 0.5f, 0.75f, 1f)[l - 1])))) {}
                        Spacer(GlanceModifier.width(2.dp))
                    }
                    Text(" More", style = txt(th.muted, 9))
                }
            }
        }
    }
}

// MARK: Up next

class UpNextWidget : GlanceAppWidget() {
    override suspend fun provideGlance(context: Context, id: GlanceId) {
        start(context)
        provideContent {
            val d by Repo.data.collectAsState()
            val th = widgetTheme(d)
            val k = DateKey.today(); val tomorrow = DateKey.add(1, k)
            val nowMin = DateKey.minutesNow()
            val rows = d.itemsOn(k).filter { !it.isDone(k) && (it.time == null || it.time >= nowMin) }.map { "Today" to it } +
                d.itemsOn(tomorrow).map { "Tomorrow" to it }
            Shell(th, "week") {
                Label("Up next", th)
                if (rows.isEmpty()) Text("Nothing coming up", style = txt(th.muted, 12))
                rows.take(6).forEachIndexed { i, (day, it) ->
                    if (i == 0 || rows[i - 1].first != day) Text(day.uppercase(), style = txt(if (day == "Today") th.accent else th.muted, 9, bold = true))
                    Row(GlanceModifier.padding(vertical = 2.dp)) {
                        Text(it.time?.let(DateKey::timeLabel) ?: "any", style = txt(th.muted, 11), modifier = GlanceModifier.width(54.dp))
                        Text(it.title, style = txt(th.text, 13, bold = true), maxLines = 1)
                    }
                }
            }
        }
    }
}

// MARK: actions (run in the app process: update the shared Repo, save, refresh)

val DeltaKey = ActionParameters.Key<Int>("delta")
val IdKey = ActionParameters.Key<String>("id")

class WaterAction : ActionCallback {
    override suspend fun onAction(context: Context, glanceId: GlanceId, parameters: ActionParameters) {
        Repo.init(context)
        val delta = parameters[DeltaKey] ?: 1
        kotlinx.coroutines.withContext(Dispatchers.Main) { Repo.updateDay(DateKey.today()) { it.copy(water = maxOf(0, it.water + delta)) }; Repo.saveNow() }
    }
}

class ToggleHabitAction : ActionCallback {
    override suspend fun onAction(context: Context, glanceId: GlanceId, parameters: ActionParameters) {
        Repo.init(context)
        val id = parameters[IdKey] ?: return
        kotlinx.coroutines.withContext(Dispatchers.Main) { Repo.toggleHabit(id, DateKey.today()); Repo.saveNow() }
    }
}

class ToggleItemAction : ActionCallback {
    override suspend fun onAction(context: Context, glanceId: GlanceId, parameters: ActionParameters) {
        Repo.init(context)
        val id = parameters[IdKey] ?: return
        kotlinx.coroutines.withContext(Dispatchers.Main) { Repo.toggleItem(id, DateKey.today()); Repo.saveNow() }
    }
}

class TodayWidgetReceiver : GlanceAppWidgetReceiver() { override val glanceAppWidget: GlanceAppWidget = TodayWidget() }
class WaterWidgetReceiver : GlanceAppWidgetReceiver() { override val glanceAppWidget: GlanceAppWidget = WaterWidget() }
class HabitsWidgetReceiver : GlanceAppWidgetReceiver() { override val glanceAppWidget: GlanceAppWidget = HabitsWidget() }
class HabitGraphWidgetReceiver : GlanceAppWidgetReceiver() { override val glanceAppWidget: GlanceAppWidget = HabitGraphWidget() }
class UpNextWidgetReceiver : GlanceAppWidgetReceiver() { override val glanceAppWidget: GlanceAppWidget = UpNextWidget() }
