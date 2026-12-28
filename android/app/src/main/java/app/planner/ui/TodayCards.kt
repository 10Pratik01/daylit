package app.planner.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.planner.data.*
import java.time.format.DateTimeFormatter

private val shortDate = DateTimeFormatter.ofPattern("MMM d")

// MARK: Habits

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun HabitsCard(d: PlannerData) {
    val th = t()
    val k = Repo.day
    val habits = d.liveHabits
    val due = habits.filter { it.isDue(k) }
    val week = (0 until 7).map { DateKey.add(it, DateKey.weekStart(k)) }
    var editing by remember { mutableStateOf<Habit?>(null) }
    Card("Habits", Icons.Default.Autorenew, trailing = { Trailing("${due.count { k in it.doneDates }}/${due.size} today") }) {
        habits.forEach { h ->
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).combinedClickable(onClick = { Repo.toggleHabit(h.id, k) }, onLongClick = { editing = h }),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                CheckCircle(k in h.doneDates) { Repo.toggleHabit(h.id, k) }
                Column(Modifier.weight(1f)) {
                    Text(h.name, style = body(14.sp, if (h.isDue(k)) th.text else th.muted, FontWeight.SemiBold))
                    if (h.days.size < 7) Text(h.days.joinToString(" ") { DateKey.weekdayShort[it - 1] }, style = body(11.sp, th.muted))
                }
                DotStrip(week.map { day -> if (h.isDue(day)) day in h.doneDates else null }, week.indexOf(k))
                Text("${h.streak(k)}d", style = label(10.sp, th.muted), modifier = Modifier.width(34.dp).padding(start = 6.dp))
            }
        }
        if (habits.isNotEmpty()) Text("Long-press a habit to edit its days", style = body(10.sp, th.muted.copy(alpha = 0.7f)))
        EntryField("New habit — e.g. Stretch 5 minutes") { v -> Repo.mutate { it.copy(habits = it.habits + Habit(name = NLParser.capitalized(v))) } }
    }
    editing?.let { HabitEditor(it) { editing = null } }
}

// MARK: Reading

@Composable
fun ReadingCard(d: PlannerData) {
    val th = t()
    val k = Repo.day
    val goal = maxOf(1, d.prefs.readingGoal)
    val pages = d.day(k).pages
    fun set(v: Int) = Repo.updateDay(k) { it.copy(pages = v.coerceIn(0, 2000)) }
    Card("Reading", Icons.Default.MenuBook, trailing = { Trailing("$goal pages a day") }) {
        InlineField(d.prefs.book, "What are you reading?", body(16.sp, th.text, FontWeight.SemiBold), Modifier.fillMaxWidth()) { v -> Repo.updatePrefs { it.copy(book = v) } }
        BigNumber("$pages", "/$goal pages")
        Bar(pages.toFloat() / goal)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            RoundIconButton(Icons.Default.Remove, "One page less") { set(pages - 1) }
            RoundIconButton(Icons.Default.Add, "One page more", filled = true) { set(pages + 1) }
            Spacer(Modifier.weight(1f))
            Chip("+5") { set(pages + 5) }
            Chip("+10") { set(pages + 10) }
        }
    }
}

// MARK: Check-in

@Composable
fun CheckInCard(d: PlannerData) {
    val th = t()
    val k = Repo.day
    val day = d.day(k)
    val moods = listOf("😞", "🙁", "😐", "🙂", "😄")
    Card("Check-in", Icons.Default.Favorite, trailing = { Trailing("10 seconds") }) {
        SectionLabel("Mood")
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for (i in 1..5) {
                val sel = day.mood == i
                Box(
                    Modifier.weight(1f).clip(RoundedCornerShape(10.dp)).background(if (sel) th.accent.copy(alpha = 0.3f) else th.faint)
                        .border(1.dp, if (sel) th.accent else th.faint.copy(alpha = 0f), RoundedCornerShape(10.dp))
                        .clickable { Repo.updateDay(k) { it.copy(mood = if (it.mood == i) null else i) } }.padding(vertical = 8.dp)
                        .alpha(if (day.mood == null || sel) 1f else 0.45f),
                    contentAlignment = Alignment.Center,
                ) { Text(moods[i - 1], fontSize = 22.sp) }
            }
        }
        SectionLabel("Energy")
        Row(Modifier.height(32.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.Bottom) {
            for (i in 1..5) {
                Box(Modifier.weight(1f).height((10 + i * 4).dp).clip(RoundedCornerShape(5.dp))
                    .background(if (i <= (day.energy ?: 0)) th.accent else th.text.copy(alpha = 0.12f))
                    .clickable { Repo.updateDay(k) { it.copy(energy = if (it.energy == i) null else i) } })
            }
        }
    }
}

// MARK: The List

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun ListCard(d: PlannerData) {
    val th = t()
    val items = d.liveList
    val open = items.filter { !it.done }.sortedBy { it.createdAt }
    val done = items.filter { it.done }
    var menuFor by remember { mutableStateOf<String?>(null) }
    Card("The List", Icons.AutoMirrored.Filled.List, trailing = { Trailing("${open.size} open") }) {
        if (items.isEmpty()) Text("Things without a date land here.", style = body(13.sp, th.muted))
        (open + done).forEach { it ->
            Box {
                Row(
                    Modifier.fillMaxWidth().combinedClickable(onClick = { Repo.updateList(it.id) { x -> x.copy(done = !x.done) } }, onLongClick = { menuFor = it.id }),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    CheckCircle(it.done) { Repo.updateList(it.id) { x -> x.copy(done = !x.done) } }
                    Text(it.title, style = body(14.sp, if (it.done) th.muted else th.text).copy(textDecoration = if (it.done) TextDecoration.LineThrough else null))
                }
                DropdownMenu(expanded = menuFor == it.id, onDismissRequest = { menuFor = null }) {
                    DropdownMenuItem(text = { Text("Schedule for today") }, onClick = {
                        Repo.mutate { x -> x.copy(items = x.items + PlanItem(title = it.title, date = Repo.day, createdAt = nowMs())) }
                        Repo.updateList(it.id) { x -> x.copy(deleted = true) }; menuFor = null
                    })
                    DropdownMenuItem(text = { Text("Delete") }, onClick = { Repo.updateList(it.id) { x -> x.copy(deleted = true) }; menuFor = null })
                }
            }
        }
        EntryField("Add to the list") { v -> Repo.mutate { it.copy(list = it.list + ListItem(title = NLParser.capitalized(v))) } }
        if (done.isNotEmpty()) Text("Clear done", style = body(12.sp, th.muted), modifier = Modifier.clip(CircleShape)
            .clickable { done.forEach { x -> Repo.updateList(x.id) { it.copy(deleted = true) } } }.padding(6.dp))
    }
}

// MARK: Streaks

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun StreaksCard(d: PlannerData) {
    val th = t()
    val k = Repo.day
    var reset by remember { mutableStateOf<Streak?>(null) }
    var menuFor by remember { mutableStateOf<String?>(null) }
    Card("Streaks", Icons.Default.LocalFireDepartment, trailing = { Trailing("days since") }) {
        val streaks = d.liveStreaks
        if (streaks.isEmpty()) Text("Count the days since you quit something.", style = body(13.sp, th.muted))
        streaks.forEach { s ->
            Box {
                Row(Modifier.fillMaxWidth().combinedClickable(onClick = {}, onLongClick = { menuFor = s.id }),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text("${maxOf(0, DateKey.daysBetween(s.start, k))}", style = display(32.sp, th.accent), modifier = Modifier.widthIn(min = 44.dp))
                    Column(Modifier.weight(1f)) {
                        Text(s.name, style = body(14.sp, th.text, FontWeight.SemiBold))
                        Text("since ${DateKey.date(s.start)?.format(shortDate) ?: s.start}", style = body(11.sp, th.muted))
                    }
                    RoundIconButton(Icons.Default.Refresh, "Reset ${s.name}", size = 30.dp) { reset = s }
                }
                DropdownMenu(expanded = menuFor == s.id, onDismissRequest = { menuFor = null }) {
                    DropdownMenuItem(text = { Text("Delete") }, onClick = { Repo.updateStreak(s.id) { it.copy(deleted = true) }; menuFor = null })
                }
            }
        }
        EntryField("Quit something — e.g. No sugar") { v -> Repo.mutate { it.copy(streaks = it.streaks + Streak(name = NLParser.capitalized(v), start = k)) } }
    }
    reset?.let { s ->
        AlertDialog(onDismissRequest = { reset = null }, title = { Text("Reset “${s.name}” to today?") },
            confirmButton = { TextButton({ Repo.updateStreak(s.id) { it.copy(start = k) }; reset = null }) { Text("Reset") } },
            dismissButton = { TextButton({ reset = null }) { Text("Cancel") } })
    }
}

// MARK: One line a day

@Composable
fun OneLineCard(d: PlannerData) {
    val th = t()
    val k = Repo.day
    val past = d.days.filter { it.id < k && it.line.isNotEmpty() }.sortedByDescending { it.id }
    val onThisDay = past.filter { it.id.drop(5) == k.drop(5) }
    Card("One line a day", Icons.Default.EditNote, trailing = { Trailing("${past.size + if (d.day(k).line.isEmpty()) 0 else 1} written") }) {
        InlineField(d.day(k).line, "One line about today…", body(16.sp, th.text), Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(th.faint).padding(12.dp), singleLine = false) { v ->
            Repo.updateDay(k) { it.copy(line = v) }
        }
        (onThisDay + past.filter { it !in onThisDay }).take(3).forEach { log ->
            val isAnniv = log in onThisDay
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(if (isAnniv) log.id.take(4) else DateKey.date(log.id)?.format(shortDate) ?: log.id,
                    style = label(10.sp, if (isAnniv) th.accent else th.muted), modifier = Modifier.width(56.dp))
                Text(log.line, style = body(13.sp, th.text.copy(alpha = 0.8f)), maxLines = 2)
            }
        }
    }
}
