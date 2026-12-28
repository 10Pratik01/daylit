package app.planner.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Paint
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.staggeredgrid.LazyVerticalStaggeredGrid
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridItemSpan
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.planner.data.*
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

@Composable
fun YearScreen(d: PlannerData) {
    var viewYear by remember { mutableStateOf<Int?>(null) }
    val y = viewYear ?: d.planYear
    LazyVerticalStaggeredGrid(
        columns = StaggeredGridCells.Adaptive(360.dp),
        contentPadding = PaddingValues(start = 14.dp, end = 14.dp, bottom = 24.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalItemSpacing = 12.dp,
    ) {
        item(span = StaggeredGridItemSpan.FullLine) { YearNav(y, d.planYear) { viewYear = it } }
        if (y <= Repo.today.take(4).toInt()) item(span = StaggeredGridItemSpan.FullLine) { YearNumbersCard(d, y) }
        item { WordCard(d, y) }
        item { WheelCard(d, y) }
        item { RateCard(d, y) }
        item { GoalsCard(d, y) }
        item(span = StaggeredGridItemSpan.FullLine) { YearGridCard(d) }
    }
}

@Composable
fun WordCard(d: PlannerData, year: Int) {
    val th = t()
    val ctx = LocalContext.current
    val plan = d.yearPlan(year)
    var copied by remember { mutableStateOf(false) }
    Card("My word for $year", Icons.Default.TrackChanges, hero = true) {
        InlineField(plan.word, "WORD", display(84.sp, th.text), Modifier.fillMaxWidth()) { v -> Repo.updateYear(year) { it.copy(word = v.uppercase()) } }
        InlineField(plan.tagline, "A line that says what it means to you", body(14.sp, th.text), Modifier.fillMaxWidth()) { v -> Repo.updateYear(year) { it.copy(tagline = v) } }
        HorizontalDivider(color = th.stroke)
        AccentButton(if (copied) "Copied — paste it into Claude" else "Plan $year with Claude", icon = if (copied) Icons.Default.Check else Icons.Default.ContentCopy) {
            val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
            cm.setPrimaryClip(ClipData.newPlainText("Plan with Claude", claudePrompt(d, year)))
            copied = true
        }
        Text("Copies your word, wheel and goals. Paste it into Claude and it will ask you the rest.", style = body(12.sp, th.muted))
    }
}

fun claudePrompt(d: PlannerData, year: Int): String {
    val p = d.yearPlan(year)
    val ratings = LifeAreas.all.joinToString("\n") { "- $it: ${p.ratings[it]?.toString() ?: "not rated"}/10" }
    val goals = d.liveGoals(year).joinToString("\n") { g -> "- ${g.title}" + g.steps.joinToString("") { "\n  - [${if (it.done) "x" else " "}] ${it.title}" } }
    return """
        |Help me plan $year. Ask me questions one at a time, then give me a simple plan I can put in my planner (habits with the days they count, weekly routines, and goals broken into small steps).
        |
        |My word for $year: ${p.word.ifEmpty { "(not chosen yet — help me pick one)" }}${if (p.tagline.isNotEmpty()) " — ${p.tagline}" else ""}
        |
        |How I rate my life right now (1–10):
        |$ratings
        |
        |My goals so far:
        |${goals.ifEmpty { "- none yet" }}
    """.trimMargin()
}

@Composable
fun RateCard(d: PlannerData, year: Int) {
    val th = t()
    val r = d.yearPlan(year).ratings
    Card("Rate each area, 1 to 10", Icons.Default.Tune, trailing = { Trailing("tap a bar") }) {
        LifeAreas.all.forEach { area ->
            val v = r[area] ?: 0
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(area, style = body(14.sp, th.text, FontWeight.SemiBold), modifier = Modifier.weight(1f))
                    Text(if (v == 0) "–" else "$v", style = display(22.sp, th.text))
                }
                Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                    for (i in 1..10) {
                        Box(Modifier.weight(1f).height(18.dp).clickable { Repo.updateYear(year) { it.copy(ratings = it.ratings + (area to if (v == i) i - 1 else i)) } },
                            contentAlignment = Alignment.Center) {
                            Box(Modifier.fillMaxWidth().height(6.dp).clip(CircleShape).background(if (i <= v) th.accent else th.text.copy(alpha = 0.12f)))
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun WheelCard(d: PlannerData, year: Int) {
    val th = t()
    val r = d.yearPlan(year).ratings
    val rated = LifeAreas.all.mapNotNull { r[it] }.filter { it > 0 }
    val lowest = LifeAreas.all.filter { (r[it] ?: 0) > 0 }.minByOrNull { r[it] ?: 0 }
    Card("Life wheel", Icons.Default.DonutLarge, trailing = { Trailing(if (rated.isEmpty()) "" else "avg %.1f".format(rated.average())) }) {
        val values = LifeAreas.all.map { (r[it] ?: 0) / 10f }
        val labelColor = th.muted.toArgb()
        Canvas(Modifier.fillMaxWidth().height(300.dp)) {
            val c = Offset(size.width / 2, size.height / 2)
            val radius = min(size.width, size.height) / 2 - 40.dp.toPx()
            val n = values.size
            fun pt(i: Int, f: Float): Offset { val a = i.toDouble() / n * 2 * Math.PI - Math.PI / 2; return Offset(c.x + (cos(a) * radius * f).toFloat(), c.y + (sin(a) * radius * f).toFloat()) }
            fun poly(fs: List<Float>) = Path().apply { fs.forEachIndexed { i, f -> if (i == 0) moveTo(pt(i, f).x, pt(i, f).y) else lineTo(pt(i, f).x, pt(i, f).y) }; close() }
            listOf(0.25f, 0.5f, 0.75f, 1f).forEach { f -> drawPath(poly(List(n) { f }), th.text.copy(alpha = 0.12f), style = Stroke(1.dp.toPx())) }
            for (i in 0 until n) drawLine(th.text.copy(alpha = 0.08f), c, pt(i, 1f))
            drawPath(poly(values), th.accent.copy(alpha = 0.35f))
            drawPath(poly(values), th.accent, style = Stroke(2.dp.toPx()))
            val paint = Paint().apply { color = labelColor; textSize = 10.sp.toPx(); textAlign = Paint.Align.CENTER; isAntiAlias = true; typeface = android.graphics.Typeface.MONOSPACE }
            for (i in 0 until n) {
                drawCircle(th.accent, 4.5.dp.toPx(), pt(i, values[i]))
                drawCircle(th.text.copy(alpha = 0.9f), 4.5.dp.toPx(), pt(i, values[i]), style = Stroke(1.5.dp.toPx()))
                val lp = pt(i, 1.18f)
                drawContext.canvas.nativeCanvas.drawText(LifeAreas.all[i].uppercase(), lp.x, lp.y + 4.dp.toPx(), paint)
            }
        }
        if (lowest != null) Text(buildAnnotatedString {
            withStyle(SpanStyle(color = th.muted)) { append("Lowest right now: ") }
            withStyle(SpanStyle(color = th.text, fontWeight = FontWeight.Bold)) { append(lowest) }
            withStyle(SpanStyle(color = th.muted)) { append(". Start there.") }
        }, style = body(13.sp, th.text))
        else Text("Rate each area to draw your wheel.", style = body(13.sp, th.muted))
    }
}

@Composable
fun GoalsCard(d: PlannerData, year: Int) {
    val th = t()
    val goals = d.liveGoals(year)
    Card("Goals for $year", Icons.Default.Landscape, trailing = { Trailing("${goals.size} goals") }) {
        if (goals.isEmpty()) Text("Break each goal into steps and tick them off.", style = body(13.sp, th.muted))
        goals.forEach { g ->
            val done = g.steps.count { it.done }
            Column(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(th.faint).border(1.dp, th.stroke, RoundedCornerShape(14.dp)).padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    InlineField(g.title, "Goal", body(15.sp, th.text, FontWeight.Bold), Modifier.weight(1f)) { v -> Repo.updateGoal(g.id) { it.copy(title = v) } }
                    Text("$done/${g.steps.size}", style = label(10.sp, th.muted))
                    Icon(Icons.Default.DeleteOutline, "Delete goal", tint = th.muted, modifier = Modifier.padding(start = 6.dp).size(20.dp).clickable { Repo.updateGoal(g.id) { it.copy(deleted = true) } })
                }
                Bar(if (g.steps.isEmpty()) 0f else done.toFloat() / g.steps.size, height = 4.dp)
                g.steps.forEach { s ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        CheckCircle(s.done, size = 18.dp) { Repo.updateGoal(g.id) { it.copy(steps = it.steps.map { x -> if (x.id == s.id) x.copy(done = !x.done) else x }) } }
                        Text(s.title, style = body(13.sp, if (s.done) th.muted else th.text).copy(textDecoration = if (s.done) TextDecoration.LineThrough else null), modifier = Modifier.weight(1f))
                        Icon(Icons.Default.Close, "Remove step", tint = th.muted, modifier = Modifier.size(16.dp).clickable { Repo.updateGoal(g.id) { it.copy(steps = it.steps.filter { x -> x.id != s.id }) } })
                    }
                }
                EntryField("Add a step") { v -> Repo.updateGoal(g.id) { it.copy(steps = it.steps + GoalStep(title = NLParser.capitalized(v))) } }
            }
        }
        EntryField("New goal — e.g. Run a half marathon") { v -> Repo.mutate { it.copy(goals = it.goals + Goal(year = year, title = NLParser.capitalized(v))) } }
    }
}

@Composable
fun YearGridCard(d: PlannerData) {
    val th = t()
    val k = Repo.today
    val year = k.take(4).toInt()
    val start = DateKey.weekStart("%04d-01-01".format(year))
    val weeks = DateKey.daysBetween(start, "%04d-12-31".format(year)) / 7 + 1
    val scores = remember(d, k) { (0 until weeks * 7).associate { i -> DateKey.add(i, start).let { day -> day to if (day <= k && day.startsWith("$year")) d.scoreFraction(day).toFloat() else 0f } } }
    var picked by remember { mutableStateOf<String?>(null) }
    Card("$year in days", Icons.Default.CalendarMonth, trailing = {
        Trailing(picked?.let { "$it · ${((scores[it] ?: 0f) * 100).toInt()}%" } ?: "${scores.count { it.value > 0 }} logged")
    }) {
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val gap = 3.dp
            val cell = minOf(16.dp, (maxWidth - gap * (weeks - 1)) / weeks)
            Canvas(Modifier.fillMaxWidth().height(cell * 7 + gap * 6).pointerInput(weeks) {
                detectTapGestures { o ->
                    val w = (o.x / (cell + gap).toPx()).toInt(); val dd = (o.y / (cell + gap).toPx()).toInt()
                    picked = DateKey.add(w * 7 + dd, start).takeIf { it.startsWith("$year") }
                }
            }) {
                val c = cell.toPx(); val g = gap.toPx()
                for (w in 0 until weeks) for (dd in 0 until 7) {
                    val day = DateKey.add(w * 7 + dd, start)
                    if (!day.startsWith("$year")) continue
                    val s = scores[day] ?: 0f
                    val color = if (s > 0) th.accent.copy(alpha = 0.25f + 0.75f * s) else th.text.copy(alpha = if (day > k) 0.04f else 0.09f)
                    drawRoundRect(color, Offset(w * (c + g), dd * (c + g)), Size(c, c), CornerRadius(3.dp.toPx()))
                    if (day == k || day == picked) drawRoundRect(th.text, Offset(w * (c + g), dd * (c + g)), Size(c, c), CornerRadius(3.dp.toPx()), style = Stroke(1.5.dp.toPx()))
                }
            }
        }
    }
}
