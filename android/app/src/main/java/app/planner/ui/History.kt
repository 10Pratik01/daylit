package app.planner.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.planner.data.*
import java.time.LocalDate
import java.time.format.DateTimeFormatter

private fun pretty(k: String, pattern: String = "EEE, MMM d") = LocalDate.parse(k).format(DateTimeFormatter.ofPattern(pattern))

/** Today's day navigator: step back through past days; every card then reads and writes that day. */
@Composable
fun DayNav(viewing: String?) {
    val th = t()
    val real = Repo.today
    val k = viewing ?: real
    val go = { x: String -> Repo.viewDay.value = if (x >= real) null else x }
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp))
            .background(if (viewing != null) th.accent.copy(alpha = 0.10f) else androidx.compose.ui.graphics.Color.Transparent)
            .padding(if (viewing != null) 10.dp else 0.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton({ go(DateKey.add(-1, k)) }) { Text(if (viewing == null) "‹ Yesterday" else "‹ Previous") }
            Text(if (viewing == null) "Today" else pretty(k), style = body(15.sp, th.text, FontWeight.SemiBold), modifier = Modifier.weight(1f))
            if (viewing != null) OutlinedButton({ go(DateKey.add(1, k)) }) { Text("Next ›") }
        }
        if (viewing != null) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AccentButton("Back to today") { go(real) }
            Text("Looking back: changes are saved to this day.", style = body(11.sp, th.muted))
        }
    }
}

/** Day record: what was added and done on the day Today is showing. */
@Composable
fun RecordCard(d: PlannerData) {
    val th = t()
    val k = Repo.day
    val r = d.record(k); val l = r.log
    val facts = listOfNotNull(if (l.water > 0) "${l.water} glasses of water" else null, l.sleep?.let { "${it}h sleep" },
        if (l.move.isNotEmpty()) "${l.move.sum()} min moving" else null, if (l.pages > 0) "${l.pages} pages read" else null, l.mood?.let { "mood $it/5" })
    val done = r.doneItems.map { it.title } + r.habitsDone.map { "${it.name} (habit)" }
    Card("Day record", Icons.Default.Inventory2, trailing = { Trailing(if (k == Repo.today) "today so far" else pretty(k, "MMM d")) }) {
        if (facts.isEmpty() && done.isEmpty() && r.addedItems.isEmpty() && r.addedList.isEmpty() && r.addedNotes.isEmpty())
            Text("Nothing recorded for this day yet.", style = body(13.sp, th.muted))
        if (facts.isNotEmpty()) Text(facts.joinToString(" · "), style = body(13.sp, th.text))
        @Composable fun group(title: String, xs: List<String>) {
            if (xs.isEmpty()) return
            Text(title.uppercase(), style = label(9.sp, th.muted), modifier = Modifier.padding(top = 4.dp))
            xs.forEach { Text("· $it", style = body(13.sp, th.text)) }
        }
        group("Done", done)
        group("Added to the plan", r.addedItems.map { it.title })
        group("Added to The List", r.addedList.map { it.title })
        group("Notes written", r.addedNotes.map { it.title.ifBlank { "Untitled note" } })
        if (l.line.isNotBlank()) group("One line", listOf(l.line))
    }
}

/** Habits tab: habits down the side, the week's days across; a ticked box = that habit done that day. */
@Composable
fun HabitsScreen(d: PlannerData) {
    val th = t()
    val real = Repo.today
    var weekStart by remember { mutableStateOf<String?>(null) }
    val start = weekStart ?: DateKey.weekStart(real)
    val days = (0 until 7).map { DateKey.add(it, start) }
    val hs = d.liveHabits
    var reorder by remember { mutableStateOf(false) }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(14.dp)) {
        item {
            Card("Habit checks", Icons.Default.CheckBox) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton({ weekStart = DateKey.add(-7, start) }) { Text("‹") }
                    Text("${pretty(days[0], "MMM d")} – ${pretty(days[6], "MMM d")}", style = body(14.sp, th.text, FontWeight.SemiBold), modifier = Modifier.weight(1f))
                    OutlinedButton({ val n = DateKey.add(7, start); weekStart = if (n >= DateKey.weekStart(real)) null else n }, enabled = weekStart != null) { Text("›") }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (weekStart != null) AccentButton("This week") { weekStart = null }
                    Spacer(Modifier.weight(1f))
                    if (hs.size > 1) AccentButton(if (reorder) "Done" else "Reorder", filled = reorder,
                        icon = if (reorder) Icons.Default.Check else Icons.Default.SwapVert) { reorder = !reorder }
                }
                if (hs.isEmpty()) Text("No habits yet. Add them on Today in the Habits card.", style = body(13.sp, th.muted))
                else Column(Modifier.horizontalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.Bottom) {
                        Spacer(Modifier.width(120.dp))
                        days.forEach { k ->
                            Column(Modifier.width(40.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                                Text(DateKey.weekdayShort[DateKey.weekday(k) - 1], style = label(9.sp, if (k == real) th.accent else th.muted))
                                Text(k.takeLast(2).trimStart('0'), style = display(20.sp, if (k == real) th.accent else th.text))
                            }
                        }
                    }
                    hs.forEach { h ->
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                            if (reorder) {
                                val i = hs.indexOf(h)
                                Column {
                                    IconButton({ Repo.moveHabit(h.id, -1) }, enabled = i > 0, modifier = Modifier.size(30.dp)) {
                                        Icon(Icons.Default.KeyboardArrowUp, "Move ${h.name} up", tint = th.text) }
                                    IconButton({ Repo.moveHabit(h.id, 1) }, enabled = i < hs.size - 1, modifier = Modifier.size(30.dp)) {
                                        Icon(Icons.Default.KeyboardArrowDown, "Move ${h.name} down", tint = th.text) }
                                }
                                Text("${i + 1}", style = display(22.sp, th.accent), modifier = Modifier.width(22.dp))
                            }
                            Column(Modifier.width(120.dp)) {
                                Text(h.name, style = body(13.sp, th.text, FontWeight.SemiBold), maxLines = 2)
                                Text("${days.count { it in h.doneDates }}/${days.count { h.isDue(it) && it <= real }} this week", style = body(10.sp, th.muted))
                            }
                            days.forEach { k ->
                                val on = k in h.doneDates; val due = h.isDue(k); val future = k > real
                                Box(
                                    Modifier.size(40.dp).alpha(if (future) 0.2f else if (due || on) 1f else 0.35f)
                                        .clip(RoundedCornerShape(10.dp)).background(if (on) th.accent else th.text.copy(alpha = 0.08f))
                                        .border(if (k == real) 2.dp else 1.dp, if (k == real) th.accent.copy(alpha = 0.7f) else th.text.copy(alpha = 0.1f), RoundedCornerShape(10.dp))
                                        .clickable(enabled = !future) { Repo.mutate { x -> x.copy(habits = x.habits.map { if (it.id != h.id) it else it.copy(doneDates = if (on) it.doneDates - k else it.doneDates + k, updatedAt = nowMs()) }) } }
                                        .semantics { contentDescription = "${h.name}, $k: ${if (on) "done" else if (due) "not done" else "not scheduled"}" },
                                    contentAlignment = Alignment.Center,
                                ) { if (on) Icon(Icons.Default.Check, null, tint = th.onAccent) }
                            }
                        }
                    }
                }
                Text(if (reorder) "Use the arrows to rank your habits. The order is used everywhere, Today and widgets too."
                     else "Tap a box to mark that habit done on that day. Faded boxes are days it isn't scheduled.", style = body(11.sp, th.muted))
            }
        }
    }
}

/** Year tab header: step back to past years, with that year in numbers. */
@Composable
fun YearNav(year: Int, planYear: Int, onYear: (Int?) -> Unit) {
    val th = t()
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedButton({ onYear(year - 1) }) { Text("‹ ${year - 1}") }
        Text("$year", style = display(28.sp, th.text))
        if (year < planYear) OutlinedButton({ onYear(if (year + 1 == planYear) null else year + 1) }) { Text("${year + 1} ›") }
        if (year != planYear) AccentButton("Back to $planYear") { onYear(null) }
    }
}

@Composable
fun YearNumbersCard(d: PlannerData, year: Int) {
    val th = t()
    val s = d.yearStats(year, Repo.today)
    val items = listOf("${s.activeDays}" to "days logged", "${Math.round(s.avgScore * 100)}%" to "avg day score", "${s.habitChecks}" to "habit check-ins",
        "${s.itemsDone}" to "plan items done", (s.avgSleep?.let { "%.1f".format(it) } ?: "–") to "avg sleep (h)", "${s.water}" to "glasses of water",
        "${s.pages}" to "pages read", "${s.moveMin}" to "minutes moving", "${s.lines}" to "one-liners written", "${s.goalsDone}/${s.goals}" to "goals completed")
    Card("$year in numbers", Icons.Default.Numbers) {
        items.chunked(2).forEach { row ->
            Row(Modifier.fillMaxWidth()) {
                row.forEach { (v, l) -> Column(Modifier.weight(1f)) { Text(v, style = display(28.sp, th.text)); Text(l, style = body(11.sp, th.muted)) } }
            }
        }
    }
}
