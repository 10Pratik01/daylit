package app.planner.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectDragGestures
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import kotlinx.coroutines.launch
import kotlin.math.roundToInt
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

/**
 * An event being dragged (after a long press): the occurrence picked up, the day under the finger then, the block's rect (px)
 * and how far the finger moved. `landing`: dropped, the lifted copy is gliding into the block's new place.
 */
private data class EventDrag(val item: PlanItem, val day: String, val from: String, val rect: Rect, val offset: Offset = Offset.Zero, val landing: Boolean = false)

/** One block on the grid (px). A multi-day item is placed once, from its first shown day to its last. */
private data class Placed(val item: PlanItem, val day: String, val rect: Rect)

private fun timedPlaced(d: PlannerData, days: List<String>, colPx: Float, hourPx: Float, gap: Float, minH: Float): List<Placed> {
    val out = mutableListOf<Placed>(); val seen = HashSet<String>()
    days.forEachIndexed { a, day ->
        val items = d.itemsOn(day).filter { it.time != null }
        val ln = lanes(items)
        for (it in items) {
            if (it.isMultiDay && !seen.add(it.id)) continue
            val b = if (it.isMultiDay) maxOf(a, days.indexOfLast { x -> it.occurs(x) }) else a
            val (lane, count) = ln[it.id] ?: (0 to 1)
            val w = (colPx - 2 * gap) / count
            val x = a * colPx + gap + lane * w
            val right = if (it.isMultiDay) (b + 1) * colPx - gap else x + w - gap
            val y = (it.time ?: 0) / 60f * hourPx + 1
            out += Placed(it, day, Rect(x, y, right, y + maxOf(minH, (it.duration ?: 45) / 60f * hourPx - 3 * gap / 2)))
        }
    }
    return out
}

/** Untimed items as bars, packed into rows; a multi-day bar spans its days. */
private fun allDayPlaced(d: PlannerData, days: List<String>, colPx: Float, gap: Float, rowPx: Float, barPx: Float): List<Placed> {
    val out = mutableListOf<Placed>(); val seen = HashSet<String>(); val rowEnds = mutableListOf<Int>()
    days.forEachIndexed { i, day ->
        for (it in d.itemsOn(day).filter { it.time == null }) {
            if (it.isMultiDay && !seen.add(it.id)) continue
            val b = if (it.isMultiDay) maxOf(i, days.indexOfLast { x -> it.occurs(x) }) else i
            var row = rowEnds.indexOfFirst { e -> e < i }
            if (row < 0) { rowEnds += -1; row = rowEnds.size - 1 }
            rowEnds[row] = b
            out += Placed(it, day, Rect(i * colPx + gap, row * rowPx, (b + 1) * colPx - gap, row * rowPx + barPx))
        }
    }
    return out
}

private fun lengthLabel(it: PlanItem): String {
    val len = it.duration ?: 45
    val l = if (len >= 60) "${len / 60}h" + (if (len % 60 > 0) " ${len % 60}m" else "") else "${len}m"
    return (if (it.time != null) l else "") + (if (it.isMultiDay) (if (it.time != null) " · " else "") + "until ${DateKey.weekdayShort[DateKey.weekday(it.endDate!!) - 1]}" else "")
}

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
                HourGrid(d, listOf(selected), days, k, now, onDay = { selected = it }) { editing = it }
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
private fun HourGrid(d0: PlannerData, days: List<String>, week: List<String>, today: String, now: LocalDateTime, onDay: (String) -> Unit = {}, onEdit: (PlanItem) -> Unit) {
    val th = t()
    val scroll = rememberScrollState()
    val density = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    var drag by remember { mutableStateOf<EventDrag?>(null) }
    var resizing by remember { mutableStateOf<PlanItem?>(null) }   // live preview while a handle is dragged
    var resizeBase by remember { mutableStateOf<PlanItem?>(null) }
    var resizeTotal by remember { mutableStateOf(Offset.Zero) }
    val ghost = remember { Animatable(Rect.Zero, Rect.VectorConverter) }
    val lift = remember { Animatable(0f) }
    val d = resizing?.let { r -> d0.copy(items = d0.items.map { if (it.id == r.id) r else it }) } ?: d0
    fun px(v: Dp) = with(density) { v.toPx() }
    fun dp(v: Float) = with(density) { v.toDp() }
    val hourPx = px(hourH); val gap = px(2.dp); val minH = px(26.dp)
    /** Pixels per day for sideways moves: a column when several days show; on a phone, 1/7 of the width. */
    fun dayStep(colPx: Float) = if (days.size > 1) colPx else colPx / 7f
    fun target(dr: EventDrag, colPx: Float): Pair<String, Int> {
        val list = if (days.size > 1) days else week
        val tgt = list[(list.indexOf(dr.from) + Math.round(dr.offset.x / dayStep(colPx))).coerceIn(0, list.size - 1)]
        val mins = Math.round((dr.rect.top - 1 + dr.offset.y) / hourPx * 60)
        return tgt to (dr.item.moved(dr.from, tgt, mins).time ?: mins)
    }
    /** Drop: move it, then glide the lifted copy into the block's new place before the real block takes over. */
    fun drop(colPx: Float) {
        val dr = drag ?: return
        val (tg, m) = target(dr, colPx)
        val moved = dr.item.moved(dr.from, tg, m)
        Repo.moveItem(dr.item.id, dr.from, tg, m)
        val after = d0.copy(items = d0.items.map { if (it.id == moved.id) moved else it })
        val landDay = if (moved.isMultiDay) days.firstOrNull { moved.occurs(it) } else tg.takeIf { it in days }
        val land = landDay?.let { ld -> timedPlaced(after, days, colPx, hourPx, gap, minH).firstOrNull { it.item.id == moved.id && it.day == ld }?.rect }
        if (land == null) {
            drag = null
            // on a phone (one day shown) follow the event to the day it moved to
            if (days.size == 1) (if (moved.isMultiDay) moved.date else tg)?.takeIf { it in week }?.let(onDay)
            return
        }
        drag = dr.copy(item = moved, day = landDay ?: dr.day, landing = true)   // that occurrence stays hidden until the copy lands
        scope.launch {
            ghost.snapTo(dr.rect.translate(dr.offset))
            launch { lift.animateTo(0f, tween(280)) }
            ghost.animateTo(land, spring(dampingRatio = 0.72f, stiffness = 420f))
            if (drag?.landing == true && drag?.item?.id == moved.id) drag = null
        }
    }
    fun resizeStart(it: PlanItem) { resizeBase = d0.items.firstOrNull { x -> x.id == it.id } ?: it; resizeTotal = Offset.Zero }
    fun resizeDrag(a: Offset, colPx: Float, edge: Boolean) {
        val base = resizeBase ?: return
        resizeTotal += a
        var n = base
        val tm = base.time
        if (tm != null && !edge) n = n.copy(duration = (Math.round(((base.duration ?: 45) + resizeTotal.y / hourPx * 60) / 15f) * 15).coerceIn(15, 24 * 60 - tm))
        val start = base.date
        if (base.repeatDays.isEmpty() && start != null) {
            val end = DateKey.add(Math.round(resizeTotal.x / dayStep(colPx)), base.endDate ?: start)
            n = n.copy(endDate = if (end > start) end else null)
        }
        if (n != resizing) resizing = n
    }
    fun resizeEnd() { resizing?.let { Repo.resizeItem(it.id, it.duration, it.endDate) }; resizing = null; resizeBase = null }
    LaunchedEffect(Unit) { scroll.scrollTo(with(density) { (hourH * minOf(7, maxOf(0, now.hour - 2))).roundToPx() }) }

    // Untimed items: one bar each, multi-day ones across their days
    if (days.any { day -> d.itemsOn(day).any { it.time == null } }) {
        Row(Modifier.fillMaxWidth()) {
            Text("all day", style = label(9.sp, th.muted), modifier = Modifier.width(48.dp))
            BoxWithConstraints(Modifier.weight(1f)) {
                val colPx = constraints.maxWidth / days.size.toFloat()
                val bars = allDayPlaced(d, days, colPx, gap, px(29.dp), px(26.dp))
                Box(Modifier.fillMaxWidth().height(dp(bars.maxOfOrNull { it.rect.bottom } ?: 0f))) {
                    bars.forEach { p ->
                        key(p.item.id + "|" + p.day) {
                            Box(Modifier.offset { IntOffset(p.rect.left.roundToInt(), p.rect.top.roundToInt()) }.size(dp(p.rect.width), dp(p.rect.height))) {
                                EventBlock(p.item, p.day, Modifier.fillMaxSize(), compact = true) { onEdit(p.item) }
                                if (p.item.repeatDays.isEmpty()) ResizeGrip(true, Modifier.align(Alignment.CenterEnd),
                                    { resizeStart(p.item) }, { a -> resizeDrag(a, colPx, true) }, { resizeEnd() })
                                if (resizing?.id == p.item.id && days.size == 1) Text(lengthLabel(resizing!!), style = label(10.sp, th.onAccent),
                                    modifier = Modifier.align(Alignment.CenterEnd).padding(end = 24.dp).clip(RoundedCornerShape(50)).background(th.accent).padding(horizontal = 8.dp, vertical = 2.dp))
                            }
                        }
                    }
                }
            }
        }
    }
    Row(Modifier.fillMaxSize().verticalScroll(scroll)) {
        Column(Modifier.width(48.dp)) {
            for (h in 0 until 24) Box(Modifier.height(hourH)) { Text(DateKey.timeLabel(h * 60), style = label(9.sp, th.muted)) }
        }
        BoxWithConstraints(Modifier.weight(1f).height(hourH * 24)) {
            val colPx = constraints.maxWidth / days.size.toFloat()
            Row(Modifier.fillMaxSize()) {
                days.forEach { day ->
                    Box(
                        Modifier.weight(1f).fillMaxHeight().background(if (day == today && days.size > 1) th.accent.copy(alpha = 0.07f) else th.bg.copy(alpha = 0f))
                            .pointerInput(day) {
                                detectTapGestures(onDoubleTap = { o ->
                                    val mins = ((o.y / hourH.toPx()) * 2).toInt().coerceIn(0, 47) * 30
                                    val it = PlanItem(title = "New event", date = day, time = mins, duration = 60, createdAt = nowMs())
                                    Repo.mutate { x -> x.copy(items = x.items + it) }
                                    onEdit(it)
                                })
                            },
                    ) {
                        for (h in 0 until 24) Box(Modifier.offset(y = hourH * h).fillMaxWidth().height(1.dp).background(th.stroke))
                        Box(Modifier.width(1.dp).fillMaxHeight().background(th.stroke))
                    }
                }
            }
            // every timed block in one layer, so a multi-day block can run across columns
            val clashes = days.associateWith { d.collisions(it) }
            timedPlaced(d, days, colPx, hourPx, gap, minH).forEach { p ->
                key(p.item.id + "|" + p.day) {
                    val dr = drag
                    val picked = dr != null && dr.item.id == p.item.id && (dr.day == p.day || p.item.isMultiDay)
                    val clash = if (p.item.isMultiDay) days.any { x -> p.item.occurs(x) && clashes[x]?.contains(p.item.id) == true } else clashes[p.day]?.contains(p.item.id) == true
                    Box(Modifier.offset { IntOffset(p.rect.left.roundToInt(), p.rect.top.roundToInt()) }.size(dp(p.rect.width), dp(p.rect.height))
                        .zIndex(if (resizing?.id == p.item.id) 4f else 0f)
                        // picked up: the original stays (dimmed); once dropped it hides until the lifted copy has landed on it
                        .alpha(if (picked) (if (dr!!.landing) 0f else 0.28f) else 1f)
                        // Long-press then drag moves the event; a plain tap still opens it.
                        .pointerInput(p.item, p.rect, colPx) {
                            detectDragGesturesAfterLongPress(
                                onDragStart = { o ->
                                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                    val from = if (days.size > 1) days[((p.rect.left + o.x) / colPx).toInt().coerceIn(0, days.size - 1)] else p.day
                                    drag = EventDrag(p.item, p.day, from, p.rect)
                                    scope.launch { lift.snapTo(0f); lift.animateTo(1f, spring(dampingRatio = 0.55f, stiffness = 500f)) }
                                },
                                onDragEnd = { drop(colPx) },
                                onDragCancel = { drag = null },
                            ) { change, amount -> change.consume(); drag = drag?.let { x -> if (x.landing) x else x.copy(offset = x.offset + amount) } }
                        }) {
                        EventBlock(p.item, p.day, Modifier.fillMaxSize(), compact = p.rect.height < px(40.dp), collision = clash) { onEdit(p.item) }
                        ResizeGrip(false, Modifier.align(Alignment.BottomEnd), { resizeStart(p.item) }, { a -> resizeDrag(a, colPx, false) }, { resizeEnd() })
                        if (resizing?.id == p.item.id) Text(lengthLabel(resizing!!), style = label(10.sp, th.onAccent), maxLines = 1,
                            modifier = Modifier.align(Alignment.BottomEnd).offset(y = 26.dp).wrapContentWidth(unbounded = true, align = Alignment.End)
                                .clip(RoundedCornerShape(50)).background(th.accent).padding(horizontal = 8.dp, vertical = 3.dp))
                    }
                }
            }
            val ti = days.indexOf(today)
            if (ti >= 0) {
                val y = hourH * (DateKey.minutesNow(now.toLocalTime()) / 60f)
                Box(Modifier.offset(x = dp(ti * colPx), y = y - 1.dp).width(dp(colPx)).height(2.dp).background(th.accent))
                Box(Modifier.offset(x = dp(ti * colPx) - 4.dp, y = y - 4.5.dp).size(9.dp).clip(CircleShape).background(th.accent))
            }
            // the drag: a dashed slot where it will land (gliding between 15-minute steps) and the event itself, lifted
            drag?.let { dr ->
                if (!dr.landing) {
                    val (tg, m) = target(dr, colPx)
                    val mv = dr.item.moved(dr.from, tg, m)
                    val cols = days.indices.filter { if (mv.isMultiDay) mv.occurs(days[it]) else days[it] == tg }
                    if (cols.isNotEmpty()) {
                        val sx by animateFloatAsState(cols.first() * colPx + gap, spring(stiffness = 900f), label = "slotX")
                        val sy by animateFloatAsState(m / 60f * hourPx + 1, spring(stiffness = 900f), label = "slotY")
                        val accent = th.accent
                        Box(Modifier.offset { IntOffset(sx.roundToInt(), sy.roundToInt()) }.size(dp((cols.last() - cols.first() + 1) * colPx - 2 * gap), dp(dr.rect.height))
                            .clip(RoundedCornerShape(8.dp)).background(accent.copy(alpha = 0.16f))
                            .drawBehind { drawRoundRect(accent, cornerRadius = CornerRadius(8.dp.toPx()), style = Stroke(2.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(14f, 10f)))) })
                    }
                }
                val r = if (dr.landing) ghost.value else dr.rect.translate(dr.offset)
                Box(Modifier.offset { IntOffset(r.left.roundToInt(), r.top.roundToInt()) }.size(dp(r.width), dp(r.height)).zIndex(5f)
                    .graphicsLayer { val l = lift.value; scaleX = 1f + 0.05f * l; scaleY = 1f + 0.05f * l; rotationZ = -1.5f * l; shadowElevation = 4f + 22f * l; shape = RoundedCornerShape(8.dp) }) {
                    EventBlock(dr.item, dr.day, Modifier.fillMaxSize(), compact = r.height < px(40.dp)) {}
                }
                if (!dr.landing) {
                    val (tg, m) = target(dr, colPx)
                    val mv = dr.item.moved(dr.from, tg, m)
                    val text = if (mv.isMultiDay) "${DateKey.weekdayShort[DateKey.weekday(mv.date!!) - 1]} → ${DateKey.weekdayShort[DateKey.weekday(mv.endDate!!) - 1]} ${DateKey.timeLabel(m)}"
                               else "${DateKey.weekdayShort[DateKey.weekday(tg) - 1]} ${DateKey.timeLabel(m)}"
                    Text(text, style = label(10.sp, th.onAccent), modifier = Modifier.offset { IntOffset(r.left.roundToInt(), (r.top - px(26.dp)).roundToInt()) }
                        .zIndex(6f).clip(RoundedCornerShape(50)).background(th.accent).padding(horizontal = 8.dp, vertical = 3.dp))
                }
            }
        }
    }
}

/** The window-corner handle: drag down for longer, sideways for more days. All-day bars get it on the right edge (days only). */
@Composable
private fun ResizeGrip(edge: Boolean, modifier: Modifier, onStart: () -> Unit, onDrag: (Offset) -> Unit, onEnd: () -> Unit) {
    val th = t()
    val start by rememberUpdatedState(onStart); val move by rememberUpdatedState(onDrag); val end by rememberUpdatedState(onEnd)
    val color = th.text.copy(alpha = 0.45f)
    Box(modifier.size(if (edge) 22.dp else 26.dp)
        .pointerInput(Unit) { detectDragGestures(onDragStart = { start() }, onDragEnd = { end() }, onDragCancel = { end() }) { c, a -> c.consume(); move(a) } }
        .semantics { contentDescription = if (edge) "Make it last more days" else "Resize" }
        .drawBehind {
            if (edge) drawRoundRect(color, Offset(size.width - 7.dp.toPx(), size.height / 2 - 6.dp.toPx()), Size(3.dp.toPx(), 12.dp.toPx()), CornerRadius(2.dp.toPx()))
            else for (k in listOf(4f, 8f, 12f)) {
                val e = size.width - 3.dp.toPx(); val kk = k.dp.toPx()
                drawLine(color, Offset(e, e - kk), Offset(e - kk, e), strokeWidth = 1.3.dp.toPx(), cap = StrokeCap.Round)
            }
        })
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
                if (item.alarm != null) Text("⏰", style = label(9.sp, th.accent), modifier = Modifier.padding(end = 2.dp).semantics { contentDescription = "Alarm" })
                Text(item.title, maxLines = if (compact) 1 else 2,
                    style = body(12.sp, if (done) th.muted else th.text, FontWeight.SemiBold).copy(textDecoration = if (done) TextDecoration.LineThrough else null))
            }
            if (!compact) Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                item.time?.let { Text(DateKey.timeLabel(it), style = label(9.sp, th.muted)) }
                if (item.isMultiDay) Text(item.spanLabel, style = label(9.sp, th.muted), maxLines = 1)
                if (collision) Text("COLLISION", style = label(8.sp, CollisionRed))
            }
        }
    }
}
