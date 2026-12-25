package app.planner.ui

import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.zIndex
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.planner.data.*
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter

private val hourH = 56.dp
val CollisionRed = Color(0xFFFF453A)

/** An event being dragged (after a long press): where it started and how far the finger moved, in px. */
private data class EventDrag(val id: String, val day: String, val offset: Offset)

@Composable
fun WeekScreen(d: PlannerData, now: LocalDateTime) {
    val th = t()
    val k = now.toLocalDate().toString()
    var weekStart by remember { mutableStateOf(DateKey.weekStart(k)) }
    var selected by remember { mutableStateOf(k) }
    var editing by remember { mutableStateOf<PlanItem?>(null) }
    val days = (0 until 7).map { DateKey.add(it, weekStart) }
    if (selected !in days) selected = if (k in days) k else weekStart
    // In another week, weekday words resolve inside that week.
    val ref = if (k in days) k else weekStart

    BoxWithConstraints(Modifier.fillMaxSize().padding(horizontal = 14.dp)) {
        val wide = maxWidth >= 840.dp
        Card("", null, hero = true, modifier = Modifier.fillMaxSize().padding(bottom = 14.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(rangeTitle(days), style = display(if (wide) 44.sp else 34.sp, th.text), maxLines = 1, modifier = Modifier.weight(1f))
                RoundIconButton(Icons.AutoMirrored.Filled.KeyboardArrowLeft, "Previous week", size = 34.dp) { weekStart = DateKey.add(-7, weekStart) }
                Chip("This week") { weekStart = DateKey.weekStart(k); selected = k }
                RoundIconButton(Icons.AutoMirrored.Filled.KeyboardArrowRight, "Next week", size = 34.dp) { weekStart = DateKey.add(7, weekStart) }
            }
            EntryField("Type it like you would say it: dentist tue 4pm") { Repo.addEntry(it, ref = ref, defaultDate = if (wide) ref else selected, forceItem = true) }
            Upcoming(d, k, now) { editing = it }
            CalendarBar(d, days)
            if (wide) {
                DayHeaders(days, k, null) {}
                HourGrid(d, days, days, k, now) { editing = it }
            } else {
                DayHeaders(days, k, selected) { selected = it }
                HourGrid(d, listOf(selected), days, k, now) { editing = it }
            }
        }
    }
    editing?.let { ItemEditor(it) { editing = null } }
}

/** Collision count for the shown week and the Undo button (after a move). */
@Composable
private fun CalendarBar(d: PlannerData, days: List<String>) {
    val th = t()
    val undo by Repo.moveUndo.collectAsState()
    val clashes = days.sumOf { d.collisions(it).size }
    if (clashes == 0 && undo.isEmpty()) return
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (clashes > 0) Row(
            Modifier.clip(RoundedCornerShape(50)).background(CollisionRed.copy(alpha = 0.16f)).padding(horizontal = 10.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(Icons.Default.Warning, null, tint = CollisionRed, modifier = Modifier.size(14.dp))
            Text(" $clashes in collision — long-press and drag one to a free time", style = body(12.sp, CollisionRed, FontWeight.SemiBold))
        }
        Spacer(Modifier.weight(1f))
        if (undo.isNotEmpty()) AccentButton("Undo", filled = false, icon = Icons.AutoMirrored.Filled.Undo) { Repo.undoMove() }
    }
}

private fun rangeTitle(days: List<String>): String {
    val a = DateKey.date(days[0])!!; val b = DateKey.date(days[6])!!
    val f = DateTimeFormatter.ofPattern("MMM d")
    val right = if (a.month == b.month) b.dayOfMonth.toString() else b.format(f)
    return "${a.format(f)} – $right".uppercase()
}

@Composable
private fun Upcoming(d: PlannerData, k: String, now: LocalDateTime, onEdit: (PlanItem) -> Unit) {
    val chips = mutableListOf<Pair<String, PlanItem>>()
    var day = k
    val nowMin = DateKey.minutesNow(now.toLocalTime())
    for (n in 0 until 21) {
        for (it in d.itemsOn(day)) {
            if (chips.size >= 6) break
            if (it.isDone(day) || chips.any { c -> c.second.id == it.id }) continue
            if (day == k && (it.time ?: 24 * 60) < nowMin) continue
            val wd = if (day == k) "today" else DateKey.weekdayShort[DateKey.weekday(day) - 1].lowercase()
            chips += "${it.title.lowercase()} $wd${it.time?.let { t -> " " + DateKey.timeLabel(t) } ?: ""}" to it
        }
        day = DateKey.add(1, day)
    }
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        if (chips.isEmpty()) Chip("Nothing coming up — add something above")
        chips.forEach { (text, item) -> Chip(text) { onEdit(item) } }
    }
}

@Composable
private fun DayHeaders(days: List<String>, today: String, selected: String?, onSelect: (String) -> Unit) {
    val th = t()
    Row(Modifier.fillMaxWidth().padding(start = if (selected == null) 48.dp else 0.dp)) {
        days.forEach { day ->
            val sel = selected == day
            Column(
                Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).background(if (sel) th.accent.copy(alpha = 0.18f) else th.bg.copy(alpha = 0f))
                    .then(if (selected != null) Modifier.clickable { onSelect(day) } else Modifier).padding(vertical = 6.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(DateKey.weekdayShort[DateKey.weekday(day) - 1].uppercase(), style = label(10.sp, th.muted))
                Text(DateKey.date(day)!!.dayOfMonth.toString(), style = display(26.sp, if (day == today) th.accent else th.text))
            }
        }
    }
}

@Composable
private fun HourGrid(d: PlannerData, days: List<String>, week: List<String>, today: String, now: LocalDateTime, onEdit: (PlanItem) -> Unit) {
    val th = t()
    val scroll = rememberScrollState()
    val density = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    var drag by remember { mutableStateOf<EventDrag?>(null) }
    val hourPx = with(density) { hourH.toPx() }
    /** Target day and start minute for a drag: one column per day when several are shown; on a phone, 1/7 of the width per day. */
    fun target(it: PlanItem, dr: EventDrag, colPx: Float): Pair<String, Int> {
        val dayIdx = if (days.size > 1) (days.indexOf(dr.day) + Math.round(dr.offset.x / colPx)).coerceIn(0, days.size - 1)
                     else (week.indexOf(dr.day) + Math.round(dr.offset.x / (colPx / 7f))).coerceIn(0, 6)
        val tgt = if (days.size > 1) days[dayIdx] else week[dayIdx]
        val mins = Math.round(((it.time ?: 0) / 60f * hourPx + dr.offset.y) / hourPx * 60)
        return tgt to (it.moved(dr.day, tgt, mins).time ?: mins)
    }
    LaunchedEffect(Unit) { scroll.scrollTo(with(density) { (hourH * minOf(7, maxOf(0, now.hour - 2))).roundToPx() }) }

    // Untimed items on top
    val untimed = days.map { day -> d.itemsOn(day).filter { it.time == null } }
    if (untimed.any { it.isNotEmpty() }) {
        Row(Modifier.fillMaxWidth()) {
            Text("all day", style = label(9.sp, th.muted), modifier = Modifier.width(48.dp))
            days.forEachIndexed { i, day ->
                Column(Modifier.weight(1f).padding(horizontal = 2.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    untimed[i].forEach { EventBlock(it, day, Modifier.height(26.dp), compact = true) { onEdit(it) } }
                }
            }
        }
    }
    Row(Modifier.fillMaxSize().verticalScroll(scroll)) {
        Column(Modifier.width(48.dp)) {
            for (h in 0 until 24) Box(Modifier.height(hourH)) { Text(DateKey.timeLabel(h * 60), style = label(9.sp, th.muted)) }
        }
        days.forEach { day ->
            val items = d.itemsOn(day).filter { it.time != null }
            val lanes = lanes(items)
            val clashes = d.collisions(day)
            BoxWithConstraints(
                Modifier.weight(1f).height(hourH * 24).zIndex(if (drag?.day == day) 1f else 0f).background(if (day == today && days.size > 1) th.accent.copy(alpha = 0.07f) else th.bg.copy(alpha = 0f))
                    .pointerInput(day) {
                        detectTapGestures(onDoubleTap = { o ->
                            val mins = ((o.y / hourH.toPx()) * 2).toInt().coerceIn(0, 47) * 30
                            val it = PlanItem(title = "New event", date = day, time = mins, duration = 60)
                            Repo.mutate { x -> x.copy(items = x.items + it) }
                            onEdit(it)
                        })
                    },
            ) {
                for (h in 0 until 24) Box(Modifier.offset(y = hourH * h).fillMaxWidth().height(1.dp).background(th.stroke))
                Box(Modifier.width(1.dp).fillMaxHeight().background(th.stroke))
                val colW = maxWidth
                val colPx = with(density) { colW.toPx() }
                items.forEach { it ->
                    val (lane, count) = lanes[it.id] ?: (0 to 1)
                    val w = (colW - 4.dp) / count
                    val top = hourH * ((it.time ?: 0) / 60f)
                    val h = maxOf(26.dp, hourH * ((it.duration ?: 45) / 60f) - 3.dp)
                    val dr = drag?.takeIf { x -> x.id == it.id && x.day == day }
                    Box(Modifier.offset(x = 2.dp + w * lane, y = top + 1.dp).width(w - 2.dp).height(h)
                        .zIndex(if (dr != null) 1f else 0f)
                        .graphicsLayer { if (dr != null) { translationX = dr.offset.x; translationY = dr.offset.y; shadowElevation = 16f; scaleX = 1.03f; scaleY = 1.03f } }
                        // Long-press then drag moves the event; a plain tap still opens it.
                        .pointerInput(it.id, day) {
                            detectDragGesturesAfterLongPress(
                                onDragStart = { _ -> haptics.performHapticFeedback(HapticFeedbackType.LongPress); drag = EventDrag(it.id, day, Offset.Zero) },
                                onDragEnd = {
                                    drag?.let { x -> val (tg, m) = target(it, x, colPx); Repo.moveItem(it.id, day, tg, m) }
                                    drag = null
                                },
                                onDragCancel = { drag = null },
                            ) { change, amount -> change.consume(); drag = drag?.let { x -> x.copy(offset = x.offset + amount) } }
                        }) {
                        EventBlock(it, day, Modifier.fillMaxSize(), compact = h < 40.dp, collision = it.id in clashes) { onEdit(it) }
                        if (dr != null) {
                            val (tg, m) = target(it, dr, colPx)
                            Text("${DateKey.weekdayShort[DateKey.weekday(tg) - 1]} ${DateKey.timeLabel(m)}", style = label(10.sp, th.onAccent),
                                modifier = Modifier.offset(y = (-24).dp).clip(RoundedCornerShape(50)).background(th.accent).padding(horizontal = 8.dp, vertical = 3.dp))
                        }
                    }
                }
                if (day == today) {
                    val y = hourH * (DateKey.minutesNow(now.toLocalTime()) / 60f)
                    Box(Modifier.offset(y = y - 1.dp).fillMaxWidth().height(2.dp).background(th.accent))
                    Box(Modifier.offset(x = (-4).dp, y = y - 4.5.dp).size(9.dp).clip(CircleShape).background(th.accent))
                }
            }
        }
    }
}

/** Greedy lane assignment so overlapping events sit side by side. id → (lane, lanes in cluster). */
fun lanes(items: List<PlanItem>): Map<String, Pair<Int, Int>> {
    val result = HashMap<String, Pair<Int, Int>>()
    val cluster = mutableListOf<Pair<PlanItem, Int>>()
    val ends = mutableListOf<Int>()
    var clusterEnd = -1
    fun flush() { val n = maxOf(1, ends.size); cluster.forEach { (it, lane) -> result[it.id] = lane to n }; cluster.clear(); ends.clear() }
    for (it in items.sortedBy { it.time ?: 0 }) {
        val s = it.time ?: 0; val e = s + maxOf(30, it.duration ?: 45)
        if (s >= clusterEnd) flush()
        val free = ends.indexOfFirst { end -> end <= s }
        if (free >= 0) { ends[free] = e; cluster += it to free } else { ends += e; cluster += it to ends.size - 1 }
        clusterEnd = maxOf(clusterEnd, e)
    }
    flush()
    return result
}

@Composable
fun EventBlock(item: PlanItem, day: String, modifier: Modifier, compact: Boolean, collision: Boolean = false, onClick: () -> Unit) {
    val th = t()
    val done = item.isDone(day)
    val oneOff = item.repeatDays.isEmpty()
    val shape = RoundedCornerShape(8.dp)
    Row(
        modifier.clip(shape).background(if (oneOff && !done) th.accent.copy(alpha = 0.22f) else th.surface.copy(alpha = 0.95f))
            .then(if (collision) Modifier.background(CollisionRed.copy(alpha = 0.16f)) else Modifier)
            .border(if (collision) 2.dp else 1.dp, if (collision) CollisionRed else if (oneOff && !done) th.accent.copy(alpha = 0.6f) else th.stroke, shape)
            .clickable(onClick = onClick)
            .semantics { if (collision) contentDescription = "${item.title}, collision" },
    ) {
        Box(Modifier.width(3.dp).fillMaxHeight().background(if (done) th.text.copy(alpha = 0.2f) else if (oneOff) th.accent else th.text.copy(alpha = 0.45f)))
        Column(Modifier.padding(horizontal = 6.dp, vertical = if (compact) 3.dp else 5.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (collision) Icon(Icons.Default.Warning, null, tint = CollisionRed, modifier = Modifier.size(11.dp).padding(end = 2.dp))
                Text(item.title, maxLines = if (compact) 1 else 2,
                    style = body(12.sp, if (done) th.muted else th.text, FontWeight.SemiBold).copy(textDecoration = if (done) TextDecoration.LineThrough else null))
            }
            if (!compact) Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                item.time?.let { Text(DateKey.timeLabel(it), style = label(9.sp, th.muted)) }
                if (collision) Text("COLLISION", style = label(8.sp, CollisionRed))
            }
        }
    }
}
