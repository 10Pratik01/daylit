package app.planner.ui

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.speech.RecognizerIntent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.staggeredgrid.LazyVerticalStaggeredGrid
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridItemSpan
import androidx.compose.foundation.lazy.staggeredgrid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.automirrored.filled.DirectionsWalk
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.planner.data.*
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.util.Locale

object Cards {
    val defaults = listOf("today", "dump", "top3", "plan", "water", "sleep", "move", "habits", "reading", "checkin", "list", "streaks", "oneline", "projects", "record")
    val names = mapOf(
        "today" to "Today", "dump" to "Clear your head", "top3" to "Top 3", "plan" to "Today's plan", "water" to "Water", "sleep" to "Sleep",
        "move" to "Move", "habits" to "Habits", "reading" to "Reading", "checkin" to "Check-in", "list" to "The List", "streaks" to "Streaks",
        "oneline" to "One line a day", "projects" to "Projects", "record" to "Day record",
    )
    fun ordered(d: PlannerData): List<String> {
        val all = defaults + d.liveTrackers.map { "tracker:${it.id}" }
        val out = d.prefs.cardOrder.filter { it in all }.toMutableList()
        out += all.filter { it !in out }
        return out
    }
    fun name(id: String, d: PlannerData) =
        if (id.startsWith("tracker:")) d.liveTrackers.firstOrNull { "tracker:${it.id}" == id }?.name ?: "Custom card" else names[id] ?: id
}

@Composable
fun TodayScreen(d: PlannerData, now: LocalDateTime) {
    var addTracker by remember { mutableStateOf(false) }
    var rearrange by remember { mutableStateOf(false) }
    val viewing by Repo.viewDay.collectAsState()
    // a past day shows at noon so "next up" and greetings don't use the live clock
    val shown = viewing?.let { java.time.LocalDate.parse(it).atTime(12, 0) } ?: now
    val cards = Cards.ordered(d).filter { it !in d.prefs.hiddenCards }
    LazyVerticalStaggeredGrid(
        columns = StaggeredGridCells.Adaptive(330.dp),
        contentPadding = PaddingValues(start = 14.dp, end = 14.dp, bottom = 24.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalItemSpacing = 12.dp,
        modifier = Modifier.fillMaxSize(),
    ) {
        item(key = "daynav", span = StaggeredGridItemSpan.FullLine) { DayNav(viewing) }
        item(key = "rearrange", span = StaggeredGridItemSpan.FullLine) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                AccentButton("Rearrange", filled = false, icon = Icons.Default.SwapVert) { rearrange = true }
            }
        }
        items(cards, key = { it }, span = { if (it == "today") StaggeredGridItemSpan.FullLine else StaggeredGridItemSpan.SingleLane }) { id ->
            when (id) {
                "today" -> HeroCard(d, shown)
                "dump" -> DumpCard()
                "top3" -> Top3Card(d)
                "plan" -> PlanCard(d, shown)
                "water" -> WaterCard(d)
                "sleep" -> SleepCard(d)
                "move" -> MoveCard(d)
                "habits" -> HabitsCard(d)
                "reading" -> ReadingCard(d)
                "checkin" -> CheckInCard(d)
                "list" -> ListCard(d)
                "streaks" -> StreaksCard(d)
                "oneline" -> OneLineCard(d)
                "projects" -> ProjectsCard(d)
                "record" -> RecordCard(d)
                else -> d.liveTrackers.firstOrNull { "tracker:${it.id}" == id }?.let { TrackerCard(it) }
            }
        }
        item(key = "add") {
            val th = t()
            Column(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(th.corner.dp))
                    .border(1.2.dp, th.text.copy(alpha = 0.18f), RoundedCornerShape(th.corner.dp))
                    .clickable { addTracker = true }.padding(22.dp),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Icon(Icons.Default.Add, null, tint = th.text)
                Text("Add a custom card", style = body(13.sp, th.text, FontWeight.SemiBold))
                Text("Checklist, counter, number or note — daily, weekly or monthly", style = body(11.sp, th.muted))
            }
        }
    }
    if (addTracker) TrackerEditor(Tracker(), isNew = true) { addTracker = false }
    if (rearrange) RearrangeSheet(d) { rearrange = false }
}

// MARK: Hero

@Composable
fun HeroCard(d: PlannerData, now: LocalDateTime) {
    val th = t()
    val k = now.toLocalDate().toString()
    val frac = d.scoreFraction(k).toFloat()
    val year = now.year
    val daysLeft = DateKey.daysBetween(k, "%04d-01-01".format(year + 1))
    val yearFrac = now.dayOfYear.toFloat() / now.toLocalDate().lengthOfYear()
    val next = d.nextUp(k, DateKey.minutesNow(now.toLocalTime()))
    val hour = now.hour
    val greet = if (hour < 12) "Good morning" else if (hour < 17) "Good afternoon" else "Good evening"
    Card("", null, hero = true) {
        Row(verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f)) {
                Text(now.dayOfWeek.getDisplayName(TextStyle.FULL, Locale.getDefault()).uppercase(), style = label(11.sp, th.text.copy(alpha = 0.7f)))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(now.month.getDisplayName(TextStyle.SHORT, Locale.getDefault()).uppercase().trimEnd('.'), style = display(76.sp, th.text))
                    Text(now.dayOfMonth.toString(), style = display(76.sp, th.accent))
                }
            }
            Box(Modifier.size(86.dp).padding(top = 4.dp), contentAlignment = Alignment.Center) {
                Ring(frac, Modifier.fillMaxSize(), 8.dp)
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text("${(frac * 100).toInt()}%", style = display(26.sp, th.text))
                    Text("today", style = label(9.sp, th.muted))
                }
            }
        }
        Text(greet + if (d.profile.name.isBlank()) "." else ", ${d.profile.name}.", style = body(18.sp, th.text, FontWeight.SemiBold))
        Text(next?.let { n -> "Next up: ${n.title}" + (n.time?.let { " at ${DateKey.timeLabel(it)}." } ?: ".") } ?: d.dayStatus(k),
            style = body(13.sp, th.text.copy(alpha = 0.7f)))
        Row {
            Text("$daysLeft days to ${year + 1}", style = label(10.sp, th.text.copy(alpha = 0.65f)), modifier = Modifier.weight(1f))
            Text(now.format(DateTimeFormatter.ofPattern("MMMM yyyy")), style = label(10.sp, th.text.copy(alpha = 0.65f)))
        }
        Bar(yearFrac)
    }
}

// MARK: Clear your head

@Composable
fun DumpCard() {
    val th = t()
    val ctx = LocalContext.current
    val prefs = remember { ctx.getSharedPreferences("ui", Context.MODE_PRIVATE) }
    var draft by remember { mutableStateOf(prefs.getString("dumpDraft", "") ?: "") }
    fun setDraft(v: String) { draft = v; prefs.edit().putString("dumpDraft", v).apply() }
    var result by remember { mutableStateOf("") }
    val speech = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        if (r.resultCode == Activity.RESULT_OK) {
            val said = r.data?.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS)?.firstOrNull()
            if (!said.isNullOrBlank()) setDraft(draft + (if (draft.isEmpty() || draft.endsWith("\n")) "" else "\n") + said)
        }
    }
    val examples = listOf("call Mom sat 10am", "gym every mon wed fri 7am", "buy flowers")
    Card("Clear your head", Icons.Default.Psychology, trailing = { Trailing("one per line") }) {
        BasicTextField(
            value = draft, onValueChange = ::setDraft, textStyle = body(14.sp, th.text), cursorBrush = SolidColor(th.accent),
            modifier = Modifier.fillMaxWidth().heightIn(min = 96.dp).clip(RoundedCornerShape(12.dp)).background(th.faint)
                .border(1.dp, th.stroke, RoundedCornerShape(12.dp)).padding(12.dp),
            decorationBox = { inner ->
                Box {
                    if (draft.isEmpty()) Text("dentist tue 4pm\ngym every mon wed fri 7am\nbuy flowers", style = body(14.sp, th.muted.copy(alpha = 0.7f)))
                    inner()
                }
            },
        )
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            RoundIconButton(Icons.Default.Mic, "Say it") {
                val i = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
                runCatching { speech.launch(i) }.onFailure { result = "Speech input isn't available on this device." }
            }
            Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                examples.forEach { ex -> Chip(ex) { setDraft(draft + (if (draft.isEmpty() || draft.endsWith("\n")) "" else "\n") + ex) } }
            }
            AccentButton("Sort it", icon = Icons.AutoMirrored.Filled.ArrowForward, enabled = draft.isNotBlank()) {
                var plan = 0; var list = 0
                draft.lines().forEach { line -> Repo.addEntry(line)?.let { if (it.kind == Parsed.Kind.ITEM) plan++ else list++ } }
                setDraft("")
                result = "Sorted: $plan into your plan, $list into The List."
            }
        }
        if (result.isNotEmpty()) Text(result, style = body(12.sp, th.accent))
    }
}

// MARK: Top 3

@Composable
fun Top3Card(d: PlannerData) {
    val th = t()
    val k = Repo.day
    val slots = d.day(k).top3
    val filled = slots.filter { it.text.isNotEmpty() }
    fun pad(l: List<Top3Slot>) = l + List(maxOf(0, 3 - l.size)) { Top3Slot() }
    Card("Top 3", Icons.Default.Flag, trailing = { Trailing("${filled.count { it.done }}/${maxOf(filled.size, 3)}") }) {
        for (i in 0 until 3) {
            val s = slots.getOrElse(i) { Top3Slot() }
            Row(verticalAlignment = Alignment.CenterVertically) {
                CheckCircle(s.done, enabled = s.text.isNotEmpty()) {
                    Repo.updateDay(k) { day -> day.copy(top3 = pad(day.top3).toMutableList().also { it[i] = it[i].copy(done = !it[i].done) }) }
                }
                InlineField(s.text, "Priority ${i + 1}", body(15.sp, if (s.done) th.muted else th.text), Modifier.weight(1f), strike = s.done) { v ->
                    Repo.updateDay(k) { day -> day.copy(top3 = pad(day.top3).toMutableList().also { it[i] = it[i].copy(text = v) }) }
                }
            }
            if (i < 2) HorizontalDivider(color = th.stroke)
        }
    }
}

// MARK: Today's plan

@Composable
fun PlanCard(d: PlannerData, now: LocalDateTime) {
    val th = t()
    val k = now.toLocalDate().toString()
    val items = d.itemsOn(k)
    val nextId = d.nextUp(k, DateKey.minutesNow(now.toLocalTime()))?.id
    var editing by remember { mutableStateOf<PlanItem?>(null) }
    val sections = listOf(
        "Anytime" to items.filter { it.time == null },
        "Morning" to items.filter { (it.time ?: -1) in 0 until 720 },
        "Afternoon" to items.filter { (it.time ?: -1) in 720 until 1020 },
        "Evening" to items.filter { (it.time ?: -1) >= 1020 },
    ).filter { it.second.isNotEmpty() }
    Card("Today's plan", Icons.AutoMirrored.Filled.List, trailing = { Trailing("${items.count { it.isDone(k) }} of ${items.size}") }) {
        if (items.isEmpty()) Text("Your day is clear. Add something below — try “lunch with Sam 1pm”.", style = body(13.sp, th.muted))
        sections.forEach { (title, list) ->
            SectionLabel(title)
            list.forEach { it -> PlanRow(it, k, it.id == nextId) { editing = it } }
        }
        EntryField("Add to today: lunch with Sam 1pm") { Repo.addEntry(it, defaultDate = k, forceItem = true) }
    }
    editing?.let { ItemEditor(it) { editing = null } }
}

@Composable
fun PlanRow(item: PlanItem, day: String, isNext: Boolean, onEdit: () -> Unit) {
    val th = t()
    val done = item.isDone(day)
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).clickable(onClick = onEdit).padding(vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(item.time?.let(DateKey::timeLabel) ?: "—", style = label(10.sp, th.muted), modifier = Modifier.width(58.dp))
        Box(Modifier.size(8.dp).clip(CircleShape).background(if (done) th.text.copy(alpha = 0.35f) else if (isNext) th.accent else th.bg)
            .border(1.5.dp, if (done) th.bg.copy(alpha = 0f) else th.accent, CircleShape))
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(item.title, style = body(14.sp, if (done) th.muted else th.text, FontWeight.SemiBold).copy(textDecoration = if (done) TextDecoration.LineThrough else null))
            val sub = listOfNotNull(item.duration?.let(DateKey::durationLabel), if (item.repeatDays.isNotEmpty()) "repeats" else null,
                item.alarm?.let { if (it == 0) "⏰ alarm" else "⏰ ${DateKey.durationLabel(it)} before" })
            if (sub.isNotEmpty()) Text(sub.joinToString(" · "), style = body(11.sp, th.muted))
        }
        CheckCircle(done) { Repo.toggleItem(item.id, day) }
    }
}

// MARK: Water / Sleep / Move

@Composable
fun WaterCard(d: PlannerData) {
    val th = t()
    val k = Repo.day
    val goal = maxOf(1, d.prefs.waterGoal)
    val n = d.day(k).water
    fun set(v: Int) = Repo.updateDay(k) { it.copy(water = v.coerceIn(0, 40)) }
    Card("Water", Icons.Default.WaterDrop, trailing = { Trailing("goal $goal") }) {
        Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            val fill = (n.toFloat() / goal).coerceIn(0f, 1f)
            Box(
                Modifier.size(58.dp, 96.dp).clip(RoundedCornerShape(topStart = 4.dp, topEnd = 4.dp, bottomStart = 12.dp, bottomEnd = 12.dp))
                    .background(th.text.copy(alpha = 0.06f)).border(1.5.dp, th.text.copy(alpha = 0.3f), RoundedCornerShape(topStart = 4.dp, topEnd = 4.dp, bottomStart = 12.dp, bottomEnd = 12.dp))
                    .clickable { set(n + 1) },
                contentAlignment = Alignment.BottomCenter,
            ) { Box(Modifier.fillMaxWidth().fillMaxHeight(fill).background(th.accent)) }
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                BigNumber("$n", "/$goal")
                Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                    repeat(minOf(goal, 12)) { i -> Box(Modifier.size(7.dp).clip(CircleShape).background(if (i < n) th.accent else th.text.copy(alpha = 0.15f))) }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    RoundIconButton(Icons.Default.Remove, "Remove a glass") { set(n - 1) }
                    RoundIconButton(Icons.Default.Add, "Add a glass", filled = true) { set(n + 1) }
                }
            }
        }
    }
}

@Composable
fun SleepCard(d: PlannerData) {
    val th = t()
    val k = Repo.day
    val v = d.day(k).sleep
    fun set(x: Double) = Repo.updateDay(k) { it.copy(sleep = x.coerceIn(0.0, 16.0)) }
    val avg = d.sleepAverage(k); val before = d.sleepAverage(DateKey.add(-7, k))
    Card("Sleep", Icons.Default.Bedtime, trailing = { Trailing(avg?.let { a -> "week avg %.1fh".format(a) + (before?.let { " · before %.1fh".format(it) } ?: "") } ?: "last night") }) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Box(Modifier.weight(1f)) { BigNumber(v?.let { if (it % 1.0 == 0.0) it.toInt().toString() else "%.1f".format(it) } ?: "–", "h") }
            RoundIconButton(Icons.Default.Remove, "Less sleep") { set((v ?: d.prefs.sleepGoal) - 0.5) }
            RoundIconButton(Icons.Default.Add, "More sleep", filled = true) { set((v ?: (d.prefs.sleepGoal - 0.5)) + 0.5) }
        }
        // The past seven nights, oldest first, each with its hours.
        Row(Modifier.fillMaxWidth().height(98.dp), horizontalArrangement = Arrangement.spacedBy(7.dp), verticalAlignment = Alignment.Bottom) {
            for (i in 0 until 7) {
                val day = DateKey.add(i - 6, k)
                val h = d.day(day).sleep ?: 0.0
                Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(d.day(day).sleep?.let { if (it % 1.0 == 0.0) it.toInt().toString() else "%.1f".format(it) } ?: "", style = label(8.sp, th.muted))
                    Box(Modifier.fillMaxWidth().height(maxOf(6.0, 64 * h / 11).dp).clip(RoundedCornerShape(5.dp))
                        .background(if (day == k) th.accent else th.text.copy(alpha = if (h > 0) 0.28f else 0.08f)))
                    Text(DateKey.weekdayShort[DateKey.weekday(day) - 1].take(1), style = label(9.sp, th.muted))
                }
            }
        }
    }
}

/** Projects (SPEC): progress, current task, tap a task to move it todo → doing → done. Claude can manage these too. */
@Composable
fun ProjectsCard(d: PlannerData) {
    val th = t()
    val ps = d.liveProjects
    Card("Projects", Icons.Default.Layers, trailing = { Trailing(if (ps.isEmpty()) "track progress" else "${ps.size} active") }) {
        if (ps.isEmpty()) Text("Add a project below, or ask Claude in Me → Claude.", style = body(12.sp, th.muted))
        ps.forEach { p ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(p.name, style = body(14.sp, th.text, FontWeight.SemiBold), modifier = Modifier.weight(1f))
                Text("${p.done}/${p.tasks.size}", style = label(10.sp, th.muted))
            }
            Bar(if (p.tasks.isEmpty()) 0f else p.done.toFloat() / p.tasks.size)
            p.current?.let { Text("Now: ${it.title}", style = body(12.sp, th.text)) }
            p.tasks.forEach { task ->
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).clickable {
                    Repo.updateProject(p.id) { pr ->
                        val next = mapOf("todo" to "doing", "doing" to "done", "done" to "todo")[task.status] ?: "todo"
                        pr.copy(tasks = pr.tasks.map { x -> when { x.id == task.id -> x.copy(status = next); next == "doing" && x.status == "doing" -> x.copy(status = "todo"); else -> x } })
                    }
                }.padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Icon(when (task.status) { "done" -> Icons.Default.CheckCircle; "doing" -> Icons.Default.PlayCircle; else -> Icons.Default.RadioButtonUnchecked }, task.status,
                        tint = if (task.status == "todo") th.muted else th.accent, modifier = Modifier.size(18.dp))
                    Text(task.title, style = body(13.sp, if (task.status == "done") th.muted else th.text).copy(textDecoration = if (task.status == "done") TextDecoration.LineThrough else null))
                }
            }
            EntryField("Add a task") { v -> Repo.updateProject(p.id) { it.copy(tasks = it.tasks + ProjectTask(title = v)) } }
        }
        EntryField("New project name") { v -> Repo.mutate { it.copy(projects = it.projects + Project(name = v)) } }
    }
}

@Composable
fun MoveCard(d: PlannerData) {
    val th = t()
    val k = Repo.day
    val goal = maxOf(1, d.prefs.moveGoal)
    val mins = d.day(k).move.sum()
    Card("Move", Icons.AutoMirrored.Filled.DirectionsWalk, trailing = { Trailing("goal $goal min") }) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            Box(Modifier.size(96.dp), contentAlignment = Alignment.Center) {
                Ring(mins.toFloat() / goal, Modifier.fillMaxSize(), 9.dp)
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text("$mins", style = display(30.sp, th.text)); Text("min", style = label(9.sp, th.muted))
                }
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                WideButton("+ 10", filled = true) { Repo.updateDay(k) { it.copy(move = it.move + 10) } }
                WideButton("+ 5") { Repo.updateDay(k) { it.copy(move = it.move + 5) } }
                Text("Undo", style = body(13.sp, th.muted), modifier = Modifier.clip(CircleShape)
                    .clickable(enabled = mins > 0) { Repo.updateDay(k) { it.copy(move = it.move.dropLast(1)) } }.padding(6.dp))
            }
        }
    }
}

