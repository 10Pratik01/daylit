package app.planner.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.planner.data.*
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EditorSheet(title: String, onDismiss: () -> Unit, onSave: () -> Unit, onDelete: (() -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) {
    val th = t()
    ModalBottomSheet(onDismissRequest = onDismiss, containerColor = th.bg, contentColor = th.text) {
        Column(Modifier.padding(horizontal = 20.dp).padding(bottom = 28.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Text(title, style = display(30.sp, th.text))
            content()
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (onDelete != null) TextButton(onDelete) { Text("Delete", color = MaterialTheme.colorScheme.error) }
                Spacer(Modifier.weight(1f))
                TextButton(onDismiss) { Text("Cancel", color = th.muted) }
                AccentButton("Save", onClick = onSave)
            }
        }
    }
}

@Composable
fun WeekdayPicker(days: List<Int>, label: String, onChange: (List<Int>) -> Unit) {
    val th = t()
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(label, style = body(13.sp, th.muted))
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            for (d in 1..7) {
                val on = d in days
                Box(
                    Modifier.weight(1f).height(34.dp).clip(RoundedCornerShape(8.dp)).background(if (on) th.accent else th.faint)
                        .clickable { onChange(if (on) days - d else (days + d).sorted()) },
                    contentAlignment = Alignment.Center,
                ) { Text(DateKey.weekdayShort[d - 1].take(2), style = label(11.sp, if (on) th.onAccent else th.text)) }
            }
        }
    }
}

@Composable
fun field(value: String, label: String, onChange: (String) -> Unit, number: Boolean = false) = OutlinedTextField(
    value, onChange, label = { Text(label) }, singleLine = true, modifier = Modifier.fillMaxWidth(),
    keyboardOptions = if (number) KeyboardOptions(keyboardType = KeyboardType.Decimal) else KeyboardOptions.Default,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ItemEditor(item: PlanItem, onDismiss: () -> Unit) {
    val th = t()
    var title by remember { mutableStateOf(item.title) }
    var date by remember { mutableStateOf(item.date ?: Repo.today) }
    var time by remember { mutableStateOf(item.time) }
    var duration by remember { mutableIntStateOf(item.duration ?: 0) }
    var repeat by remember { mutableStateOf(item.repeatDays) }
    var pickDate by remember { mutableStateOf(false) }
    var until by remember { mutableStateOf(item.endDate) }
    var pickUntil by remember { mutableStateOf(false) }
    var pickTime by remember { mutableStateOf(false) }
    var alarm by remember { mutableStateOf(item.alarm) }
    var pickAlarm by remember { mutableStateOf(false) }
    EditorSheet("Plan item", onDismiss, onSave = {
        Repo.updateItem(item.id) { it.copy(title = title.ifBlank { "Untitled" }, date = date, time = time, duration = duration.takeIf { d -> d > 0 }, repeatDays = repeat, endDate = until?.takeIf { u -> u > date }, alarm = alarm) }
        onDismiss()
    }, onDelete = { Repo.updateItem(item.id) { it.copy(deleted = true) }; onDismiss() }) {
        field(title, "Title", { title = it })
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AccentButton((if (repeat.isEmpty()) "Date " else "Starts ") + date, filled = false) { pickDate = true }
            AccentButton(time?.let { DateKey.timeLabel(it) } ?: "Any time", filled = false) { pickTime = true }
            if (time != null) TextButton({ time = null }) { Text("Clear time", color = th.muted) }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Duration: " + (if (duration > 0) DateKey.durationLabel(duration) else "none"), style = body(14.sp, th.text), modifier = Modifier.weight(1f))
            RoundIconButton(Icons.Default.Remove, "Shorter") { duration = maxOf(0, duration - 15) }
            Spacer(Modifier.width(8.dp))
            RoundIconButton(Icons.Default.Add, "Longer", filled = true) { duration = minOf(720, duration + 15) }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            AccentButton(until?.let { "Until $it" } ?: (if (repeat.isEmpty()) "More than one day…" else "Stop repeating on…"), filled = false) { pickUntil = true }
            if (until != null) TextButton({ until = null }) { Text("One day only", color = th.muted) }
        }
        WeekdayPicker(repeat, "Repeats on") { repeat = it }
        Box {
            AccentButton(alarmChoices.firstOrNull { it.second == alarm }?.first?.let { if (alarm == null) "Alarm: off" else "⏰ $it" + if (time == null) " (9am)" else "" } ?: "Alarm",
                filled = alarm != null) { pickAlarm = true }
            DropdownMenu(pickAlarm, { pickAlarm = false }) {
                alarmChoices.forEach { (label, v) -> DropdownMenuItem({ Text(label) }, { alarm = v; pickAlarm = false }) }
            }
        }
    }
    if (pickUntil) {
        val state = rememberDatePickerState(initialSelectedDateMillis = LocalDate.parse(until ?: DateKey.add(1, date)).atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli())
        DatePickerDialog(onDismissRequest = { pickUntil = false }, confirmButton = {
            TextButton({ state.selectedDateMillis?.let { until = Instant.ofEpochMilli(it).atZone(ZoneOffset.UTC).toLocalDate().toString() }; pickUntil = false }) { Text("OK") }
        }) { DatePicker(state) }
    }
    if (pickDate) {
        val state = rememberDatePickerState(initialSelectedDateMillis = LocalDate.parse(date).atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli())
        DatePickerDialog(onDismissRequest = { pickDate = false }, confirmButton = {
            TextButton({ state.selectedDateMillis?.let { date = Instant.ofEpochMilli(it).atZone(ZoneOffset.UTC).toLocalDate().toString() }; pickDate = false }) { Text("OK") }
        }) { DatePicker(state) }
    }
    if (pickTime) {
        val state = rememberTimePickerState(initialHour = (time ?: 540) / 60, initialMinute = (time ?: 540) % 60)
        AlertDialog(onDismissRequest = { pickTime = false }, text = { TimePicker(state) },
            confirmButton = { TextButton({ time = state.hour * 60 + state.minute; pickTime = false }) { Text("OK") } },
            dismissButton = { TextButton({ pickTime = false }) { Text("Cancel") } })
    }
}

@Composable
fun HabitEditor(habit: Habit, onDismiss: () -> Unit) {
    var name by remember { mutableStateOf(habit.name) }
    var days by remember { mutableStateOf(habit.days) }
    EditorSheet("Habit", onDismiss, onSave = {
        Repo.updateHabit(habit.id) { it.copy(name = name.ifBlank { it.name }, days = days) }; onDismiss()
    }, onDelete = { Repo.updateHabit(habit.id) { it.copy(deleted = true) }; onDismiss() }) {
        field(name, "Name", { name = it })
        WeekdayPicker(days, "Counts on") { days = it }
    }
}

@Composable
fun TrackerEditor(initial: Tracker, isNew: Boolean, onDismiss: () -> Unit) {
    val th = t()
    var tr by remember { mutableStateOf(initial) }
    var newItem by remember { mutableStateOf("") }
    fun addItem() { val v = newItem.trim(); if (v.isNotEmpty()) { tr = tr.copy(items = tr.items + v); newItem = "" } }
    EditorSheet(if (isNew) "New card" else "Edit card", onDismiss, onSave = {
        addItem()
        val final = tr.copy(name = tr.name.ifBlank { "My card" }, updatedAt = nowMs())
        if (isNew) Repo.mutate { it.copy(trackers = it.trackers + final) } else Repo.updateTracker(final.id) { final }
        onDismiss()
    }, onDelete = if (isNew) null else ({ Repo.updateTracker(tr.id) { it.copy(deleted = true) }; onDismiss() })) {
        field(tr.name, "Name (e.g. Weekly chores)", { tr = tr.copy(name = it) })
        Text("Type", style = body(13.sp, th.muted))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            TrackerKind.entries.forEach { k -> FilterChip(tr.kind == k, { tr = tr.copy(kind = k) }, label = { Text(k.name.lowercase().replaceFirstChar { it.uppercase() }) }) }
        }
        Text("Resets", style = body(13.sp, th.muted))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf(TrackerPeriod.DAY to "Every day", TrackerPeriod.WEEK to "Every week", TrackerPeriod.MONTH to "Every month").forEach { (p, l) ->
                FilterChip(tr.period == p, { tr = tr.copy(period = p) }, label = { Text(l) })
            }
        }
        if (tr.kind == TrackerKind.CHECKLIST) {
            Text("Items", style = body(13.sp, th.muted))
            tr.items.forEachIndexed { i, item ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(item, { v -> tr = tr.copy(items = tr.items.toMutableList().also { it[i] = v }) }, singleLine = true, modifier = Modifier.weight(1f))
                    IconButton({ tr = tr.copy(items = tr.items.filterIndexed { j, _ -> j != i }) }) { Icon(Icons.Default.RemoveCircleOutline, "Remove item") }
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(newItem, { newItem = it }, label = { Text("Add item") }, singleLine = true, modifier = Modifier.weight(1f))
                IconButton(::addItem) { Icon(Icons.Default.AddCircle, "Add item", tint = th.accent) }
            }
        }
        if (tr.kind == TrackerKind.COUNTER || tr.kind == TrackerKind.NUMBER) {
            field(tr.goal?.let { if (it % 1.0 == 0.0) it.toInt().toString() else it.toString() } ?: "", "Goal (optional)", { tr = tr.copy(goal = it.toDoubleOrNull()) }, number = true)
            field(tr.unit, "Unit (optional, e.g. km)", { tr = tr.copy(unit = it) })
        }
    }
}

/** User-defined card: checklist / counter / number / text, resetting daily, weekly or monthly. */
@Composable
fun TrackerCard(tracker: Tracker) {
    val th = t()
    val key = DateKey.periodKey(tracker.period, Repo.today)
    val e = tracker.entries[key] ?: TrackerEntry()
    var editing by remember { mutableStateOf(false) }
    fun entry(f: (TrackerEntry) -> TrackerEntry) = Repo.updateTracker(tracker.id) { it.copy(entries = it.entries + (key to f(it.entries[key] ?: TrackerEntry()))) }
    fun fmt(v: Double) = if (v % 1.0 == 0.0) v.toInt().toString() else "%.1f".format(v)
    val period = when (tracker.period) { TrackerPeriod.DAY -> "today"; TrackerPeriod.WEEK -> "this week"; TrackerPeriod.MONTH -> "this month" }
    val icon = when (tracker.kind) { TrackerKind.CHECKLIST -> Icons.Default.Checklist; TrackerKind.COUNTER -> Icons.Default.Exposure; TrackerKind.NUMBER -> Icons.Default.Numbers; TrackerKind.TEXT -> Icons.Default.FormatQuote }
    Card(tracker.name, icon, trailing = {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Trailing(if (tracker.kind == TrackerKind.CHECKLIST) "${e.checks.count { it < tracker.items.size }}/${tracker.items.size} $period" else period)
            IconButton({ editing = true }, Modifier.size(28.dp)) { Icon(Icons.Default.Tune, "Edit card", tint = th.muted, modifier = Modifier.size(16.dp)) }
        }
    }) {
        when (tracker.kind) {
            TrackerKind.CHECKLIST -> {
                if (tracker.items.isEmpty()) Text("No items yet — edit the card to add some.", style = body(13.sp, th.muted))
                tracker.items.forEachIndexed { i, item ->
                    val on = i in e.checks
                    Row(Modifier.fillMaxWidth().clickable { entry { en -> en.copy(checks = if (on) en.checks - i else en.checks + i) } }, verticalAlignment = Alignment.CenterVertically) {
                        CheckCircle(on) { entry { en -> en.copy(checks = if (on) en.checks - i else en.checks + i) } }
                        Text(item, style = body(14.sp, if (on) th.muted else th.text).copy(textDecoration = if (on) TextDecoration.LineThrough else null))
                    }
                }
            }
            TrackerKind.COUNTER -> {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Box(Modifier.weight(1f)) { BigNumber(fmt(e.value), tracker.goal?.let { "/${fmt(it)} ${tracker.unit}" } ?: tracker.unit) }
                    RoundIconButton(Icons.Default.Remove, "Decrease") { entry { it.copy(value = maxOf(0.0, it.value - 1)) } }
                    RoundIconButton(Icons.Default.Add, "Increase", filled = true) { entry { it.copy(value = it.value + 1) } }
                }
                tracker.goal?.takeIf { it > 0 }?.let { Bar((e.value / it).toFloat()) }
            }
            TrackerKind.NUMBER -> {
                var text by remember(e.value) { mutableStateOf(if (e.value == 0.0) "" else fmt(e.value)) }
                OutlinedTextField(text, { text = it; it.toDoubleOrNull()?.let { v -> entry { en -> en.copy(value = v) } } },
                    label = { Text(tracker.unit.ifEmpty { "Value" }) }, singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.fillMaxWidth())
                tracker.goal?.takeIf { it > 0 }?.let { Bar((e.value / it).toFloat()) }
            }
            TrackerKind.TEXT -> InlineField(e.text, "Write something…", body(14.sp, th.text),
                Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).background(th.faint).padding(10.dp), singleLine = false) { v -> entry { it.copy(text = v) } }
        }
    }
    if (editing) TrackerEditor(tracker, isNew = false) { editing = false }
}


/** Alarm choices for a plan item: off, at the start, or some minutes before (no time → rings at 9:00). */
val alarmChoices: List<Pair<String, Int?>> = listOf("Off" to null, "At the start" to 0, "5 min before" to 5, "10 min before" to 10,
    "15 min before" to 15, "30 min before" to 30, "1 hour before" to 60, "1 day before" to 1440)
