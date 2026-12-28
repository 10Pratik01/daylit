package app.planner.ui

import androidx.compose.runtime.mutableStateListOf
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.autofill.ContentType
import kotlinx.coroutines.launch
import androidx.compose.runtime.rememberCoroutineScope
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.staggeredgrid.LazyVerticalStaggeredGrid
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.planner.data.*
import java.text.DateFormat
import java.util.Date

// MARK: Notes

@Composable
fun NotesScreen(d: PlannerData) {
    val th = t()
    var openId by rememberSaveableString()
    var search by remember { mutableStateOf("") }
    val notes = d.liveNotes.filter { search.isEmpty() || it.title.contains(search, true) || it.body.contains(search, true) }
        .sortedWith(compareByDescending<Note> { it.pinned }.thenByDescending { it.updatedAt })
    val open = d.liveNotes.firstOrNull { it.id == openId }
    if (open != null) {
        BackHandler { openId = "" }
        NoteEditor(open) { openId = "" }
        return
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(search, { search = it }, placeholder = { Text("Search notes") }, singleLine = true, modifier = Modifier.weight(1f),
                leadingIcon = { Icon(Icons.Default.Search, null) })
            Spacer(Modifier.width(10.dp))
            RoundIconButton(Icons.Default.Add, "New note", filled = true, size = 48.dp) {
                val n = Note(); Repo.mutate { it.copy(notes = it.notes + n) }; openId = n.id
            }
        }
        if (notes.isEmpty()) Text(if (search.isEmpty()) "No notes yet. Tap + to write one." else "No matches.", style = body(14.sp, th.muted), modifier = Modifier.padding(top = 20.dp))
        LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp), contentPadding = PaddingValues(bottom = 24.dp)) {
            items(notes, key = { it.id }) { n ->
                Column(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(th.corner.dp)).background(th.cardFill).border(1.dp, th.stroke, RoundedCornerShape(th.corner.dp))
                        .clickable { openId = n.id }.padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(3.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        if (n.pinned) Icon(Icons.Default.PushPin, null, tint = th.accent, modifier = Modifier.size(14.dp).padding(end = 4.dp))
                        Text(n.title.ifEmpty { "Untitled" }, style = body(15.sp, th.text, FontWeight.SemiBold), maxLines = 1)
                    }
                    Text(n.body.ifEmpty { "No text" }, style = body(12.sp, th.muted), maxLines = 2)
                    Text(DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(n.updatedAt)), style = label(9.sp, th.muted.copy(alpha = 0.8f)))
                }
            }
        }
    }
}

@Composable
private fun rememberSaveableString() = androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf("") }

@Composable
fun NoteEditor(note: Note, onBack: () -> Unit) {
    val th = t()
    Column(Modifier.fillMaxSize().padding(horizontal = 14.dp).imePadding(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconButton(onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back", tint = th.text) }
            Spacer(Modifier.weight(1f))
            IconButton({ Repo.updateNote(note.id) { it.copy(pinned = !it.pinned) } }) {
                Icon(Icons.Default.PushPin, if (note.pinned) "Unpin" else "Pin", tint = if (note.pinned) th.accent else th.muted)
            }
            IconButton({ Repo.updateNote(note.id) { it.copy(deleted = true) }; onBack() }) { Icon(Icons.Default.DeleteOutline, "Delete note", tint = th.muted) }
        }
        InlineField(note.title, "Title", display(36.sp, th.text), Modifier.fillMaxWidth()) { v -> Repo.updateNote(note.id) { it.copy(title = v) } }
        Text(DateFormat.getDateInstance(DateFormat.FULL).format(Date(note.createdAt)), style = label(10.sp, th.muted))
        InlineField(note.body, "Start writing…", body(15.sp, th.text, FontWeight.Normal), Modifier.fillMaxSize(), singleLine = false) { v ->
            Repo.updateNote(note.id) { it.copy(body = v) }
        }
    }
}

// MARK: Me

@Composable
fun MeScreen(d: PlannerData, dev: DeviceSettings, status: String) {
    LazyVerticalStaggeredGrid(
        columns = StaggeredGridCells.Adaptive(340.dp),
        contentPadding = PaddingValues(start = 14.dp, end = 14.dp, bottom = 24.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalItemSpacing = 12.dp,
    ) {
        item { ProfileCard(d) }
        item { EnvironmentCard(dev, status) }
        item { LookCard(d) }
        item { AssistantCard(dev) }
        item { LayoutCard(d) }
        item { GoalPrefsCard(d) }
        item { TrackersCard(d) }
        item { BackupCard(dev) }
        item { Card("Widgets", Icons.Default.Widgets) { Text("Long-press your home screen → Widgets → Daylit. Today, Water, Habits and Up next are available; Water and Habits work right from the widget.", style = body(13.sp, t().text.copy(alpha = 0.8f))) } }
    }
}

@Composable
private fun ProfileCard(d: PlannerData) {
    val th = t()
    Card("You", Icons.Default.Person) {
        Text("Your name shows in the greeting.", style = body(12.sp, th.muted))
        InlineField(d.profile.name, "Your name", display(34.sp, th.text), Modifier.fillMaxWidth()) { v -> Repo.updateProfile { it.copy(name = v) } }
    }
}

@Composable
private fun LookCard(d: PlannerData) {
    val th = t()
    val dev by Repo.device.collectAsStateWithLifecycle()
    val p = d.lookPrefs(dev)
    var editing by remember { mutableStateOf<String?>(null) }
    Card("Look", Icons.Default.Palette, trailing = { Trailing("8 looks + custom") }) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Use a different look on this phone", style = body(14.sp, th.text, FontWeight.SemiBold))
                Text(if (dev.look != null) "Changes here stay on this phone. Your other devices keep their own look."
                     else "Off: every signed-in device shares the same look.", style = body(11.sp, th.muted))
            }
            Switch(dev.look != null, { Repo.setOwnLook(it) }, colors = SwitchDefaults.colors(checkedTrackColor = th.accent))
        }
        Themes.presets.chunked(4).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                row.forEach { preset ->
                    val sel = p.themeId == preset.id
                    Column(Modifier.weight(1f).clickable { Repo.updateLook { it.copy(themeId = preset.id) } }, horizontalAlignment = Alignment.CenterHorizontally) {
                        Box(Modifier.fillMaxWidth().height(44.dp).clip(RoundedCornerShape(9.dp)).background(hex(preset.colors.bg))
                            .border(if (sel) 2.dp else 1.dp, if (sel) th.accent else th.stroke, RoundedCornerShape(9.dp)), contentAlignment = Alignment.BottomEnd) {
                            Box(Modifier.padding(6.dp).size(12.dp).clip(CircleShape).background(hex(preset.colors.accent)))
                        }
                        Text(preset.name, style = body(11.sp, if (sel) th.text else th.muted, FontWeight.SemiBold))
                    }
                }
            }
        }
        HorizontalDivider(color = th.stroke)
        SectionLabel("Custom colors")
        val c = Themes.colors(p)
        Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            listOf("bg" to "Background", "surface" to "Cards", "text" to "Text", "accent" to "Accent").forEach { (key, name) ->
                val value = when (key) { "bg" -> c.bg; "surface" -> c.surface; "text" -> c.text; else -> c.accent }
                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.clickable { editing = key }) {
                    Box(Modifier.size(34.dp).clip(CircleShape).background(hex(value)).border(1.dp, th.stroke, CircleShape))
                    Text(name, style = body(10.sp, th.muted))
                }
            }
        }
        Text("Glass", style = body(13.sp, th.text))
        Slider(p.glass.toFloat(), { v -> Repo.updateLook { it.copy(glass = v.toDouble()) } }, valueRange = 0f..0.25f)
        Text("Corners", style = body(13.sp, th.text))
        Slider(p.corner.toFloat(), { v -> Repo.updateLook { it.copy(corner = v.toDouble()) } }, valueRange = 4f..32f)
    }
    editing?.let { key -> ColorDialog(key, Themes.colors(p)) { editing = null } }
}

/** Hue/brightness swatch grid plus hex entry; editing any color switches to the custom look. */
@Composable
private fun ColorDialog(key: String, current: ThemeColors, onDone: () -> Unit) {
    val start = when (key) { "bg" -> current.bg; "surface" -> current.surface; "text" -> current.text; else -> current.accent }
    var hexText by remember { mutableStateOf(start) }
    fun apply(h: String) {
        if (!Regex("^#?[0-9a-fA-F]{6}$").matches(h)) return
        val v = if (h.startsWith("#")) h.uppercase() else "#${h.uppercase()}"
        Repo.updateLook { p ->
            val c = Themes.colors(p)
            p.copy(themeId = "custom", custom = when (key) { "bg" -> c.copy(bg = v); "surface" -> c.copy(surface = v); "text" -> c.copy(text = v); else -> c.copy(accent = v) })
        }
    }
    val swatches = remember {
        val hues = listOf(0f, 20f, 40f, 60f, 120f, 170f, 200f, 220f, 260f, 290f, 330f)
        listOf(0.95f, 0.75f, 0.5f, 0.25f, 0.08f).map { l -> hues.map { h -> Color.hsl(h, 0.85f, l).toHex() } + Color.hsl(0f, 0f, l).toHex() }
    }
    AlertDialog(onDismissRequest = onDone, confirmButton = { TextButton({ apply(hexText); onDone() }) { Text("Done") } },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                swatches.forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        row.forEach { h -> Box(Modifier.weight(1f).aspectRatio(1f).clip(RoundedCornerShape(4.dp)).background(hex(h)).clickable { hexText = h; apply(h) }) }
                    }
                }
                OutlinedTextField(hexText, { hexText = it; apply(it) }, label = { Text("Hex") }, singleLine = true, modifier = Modifier.padding(top = 8.dp))
            }
        })
}

@Composable
private fun LayoutCard(d: PlannerData) {
    val th = t()
    val order = Cards.ordered(d)
    fun name(id: String) = if (id.startsWith("tracker:")) d.liveTrackers.firstOrNull { "tracker:${it.id}" == id }?.name ?: "Custom card" else Cards.names[id] ?: id
    Card("Today layout", Icons.Default.Dashboard, trailing = { Trailing("show · hide · reorder") }) {
        order.forEachIndexed { i, id ->
            val shown = id !in d.prefs.hiddenCards
            Row(verticalAlignment = Alignment.CenterVertically) {
                Switch(shown, { on -> Repo.updatePrefs { p -> p.copy(hiddenCards = p.hiddenCards.filter { it != id } + if (on) emptyList() else listOf(id)) } },
                    modifier = Modifier.height(30.dp))
                Text(name(id), style = body(13.sp, if (shown) th.text else th.muted), modifier = Modifier.weight(1f).padding(start = 8.dp))
                IconButton({ Repo.updatePrefs { it.copy(cardOrder = order.toMutableList().also { o -> o[i] = o[i - 1].also { o[i - 1] = o[i] } }) } }, enabled = i > 0, modifier = Modifier.size(32.dp)) {
                    Icon(Icons.Default.KeyboardArrowUp, "Move ${name(id)} up", tint = th.muted)
                }
                IconButton({ Repo.updatePrefs { it.copy(cardOrder = order.toMutableList().also { o -> o[i] = o[i + 1].also { o[i + 1] = o[i] } }) } }, enabled = i < order.size - 1, modifier = Modifier.size(32.dp)) {
                    Icon(Icons.Default.KeyboardArrowDown, "Move ${name(id)} down", tint = th.muted)
                }
            }
        }
        Text("Reset layout", style = body(12.sp, th.accent), modifier = Modifier.clickable { Repo.updatePrefs { it.resetLayout() } }.padding(4.dp))
    }
}

@Composable
private fun Stepper(label: String, value: String, onMinus: () -> Unit, onPlus: () -> Unit) {
    val th = t()
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(label, style = body(14.sp, th.text), modifier = Modifier.weight(1f))
        RoundIconButton(Icons.Default.Remove, "Less $label", size = 30.dp, onClick = onMinus)
        Text(value, style = body(13.sp, th.text, FontWeight.SemiBold), modifier = Modifier.widthIn(min = 84.dp).padding(horizontal = 8.dp), textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        RoundIconButton(Icons.Default.Add, "More $label", size = 30.dp, onClick = onPlus)
    }
}

@Composable
private fun GoalPrefsCard(d: PlannerData) {
    val p = d.prefs
    Card("Daily goals", Icons.Default.TrackChanges) {
        Stepper("Water", "${p.waterGoal} glasses", { Repo.updatePrefs { it.copy(waterGoal = maxOf(1, it.waterGoal - 1)) } }, { Repo.updatePrefs { it.copy(waterGoal = minOf(20, it.waterGoal + 1)) } })
        Stepper("Sleep", "%.1f h".format(p.sleepGoal), { Repo.updatePrefs { it.copy(sleepGoal = maxOf(4.0, it.sleepGoal - 0.5)) } }, { Repo.updatePrefs { it.copy(sleepGoal = minOf(12.0, it.sleepGoal + 0.5)) } })
        Stepper("Move", "${p.moveGoal} min", { Repo.updatePrefs { it.copy(moveGoal = maxOf(5, it.moveGoal - 5)) } }, { Repo.updatePrefs { it.copy(moveGoal = minOf(240, it.moveGoal + 5)) } })
        Stepper("Reading", "${p.readingGoal} pages", { Repo.updatePrefs { it.copy(readingGoal = maxOf(1, it.readingGoal - 1)) } }, { Repo.updatePrefs { it.copy(readingGoal = minOf(200, it.readingGoal + 1)) } })
        Stepper("Plan year", p.planYear?.toString() ?: "Auto (${d.planYear})",
            { Repo.updatePrefs { it.copy(planYear = (it.planYear ?: d.planYear) - 1) } }, { Repo.updatePrefs { it.copy(planYear = (it.planYear ?: d.planYear) + 1) } })
        if (p.planYear != null) Text("Back to automatic", style = body(12.sp, t().accent), modifier = Modifier.clickable { Repo.updatePrefs { it.copy(planYear = null) } }.padding(4.dp))
    }
}

@Composable
private fun TrackersCard(d: PlannerData) {
    val th = t()
    var editing by remember { mutableStateOf<Tracker?>(null) }
    var isNew by remember { mutableStateOf(false) }
    Card("Custom cards", Icons.Default.AddBox) {
        Text("Make your own: e.g. a weekly checklist with two items, a daily counter, a monthly number.", style = body(12.sp, th.muted))
        d.liveTrackers.forEach { tr ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(tr.name, style = body(14.sp, th.text, FontWeight.SemiBold))
                    Text("${tr.kind.name.lowercase()} · ${if (tr.period == TrackerPeriod.DAY) "daily" else tr.period.name.lowercase() + "ly"}", style = body(11.sp, th.muted))
                }
                TextButton({ isNew = false; editing = tr }) { Text("Edit", color = th.accent) }
            }
        }
        AccentButton("New custom card", icon = Icons.Default.Add) { isNew = true; editing = Tracker() }
    }
    editing?.let { TrackerEditor(it, isNew) { editing = null } }
}

@Composable
private fun EnvironmentCard(dev: DeviceSettings, status: String) {
    val th = t()
    val scope = rememberCoroutineScope()
    var username by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var error by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var name by remember(dev.displayName) { mutableStateOf(dev.displayName) }
    Card("Account & sync", Icons.Default.Sync) {
        SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
            listOf("separate" to "Separate", "combined" to "Combined").forEachIndexed { i, (m, l) ->
                SegmentedButton(dev.mode == m, { Repo.setMode(m) }, SegmentedButtonDefaults.itemShape(i, 2)) { Text(l) }
            }
        }
        Text(if (dev.mode == "separate") "This phone has its own planner (“android”). The website can show it on its own."
             else "This phone shares one planner with your Mac, PC and the website (“combined”), stored in your account's database.", style = body(12.sp, th.muted))
        HorizontalDivider(color = th.stroke)
        if (dev.username.isNotEmpty()) {
            OutlinedTextField(name, { name = it }, label = { Text("Account name") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
                supportingText = { Text("@${dev.username} · shown on all your devices; doesn't need to be unique") },
                trailingIcon = {
                    if (name.trim() != dev.displayName && name.isNotBlank()) TextButton({
                        scope.launch { error = Repo.setAccountName(name.trim()) ?: "" }
                    }) { Text("Save") }
                })
            Row(verticalAlignment = Alignment.CenterVertically) {
                AccentButton("Sync now", icon = Icons.Default.Refresh) { Repo.syncNow() }
                Spacer(Modifier.weight(1f))
                Column(horizontalAlignment = Alignment.End) {
                    Text(status, style = body(12.sp, th.text.copy(alpha = 0.8f)))
                    dev.lastSync?.let { Text("Last sync " + DateFormat.getTimeInstance(DateFormat.SHORT).format(Date(it)), style = body(11.sp, th.muted)) }
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Works offline: changes stay on this phone and are sent when you're back online.", style = body(11.sp, th.muted), modifier = Modifier.weight(1f))
                TextButton({ Repo.signOut() }) { Text("Sign out", color = th.muted) }
            }
        } else {
            Text("Sign in to sync. Create your account on the website first.", style = body(12.sp, th.muted))
            OutlinedTextField(username, { username = it }, label = { Text("Username") }, singleLine = true,
                keyboardOptions = KeyboardOptions(autoCorrectEnabled = false), modifier = Modifier.fillMaxWidth().semantics { contentType = ContentType.Username })
            OutlinedTextField(password, { password = it }, label = { Text("Password") }, singleLine = true, visualTransformation = PasswordVisualTransformation(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password), modifier = Modifier.fillMaxWidth().semantics { contentType = ContentType.Password })
            Row(verticalAlignment = Alignment.CenterVertically) {
                AccentButton(if (busy) "Signing in…" else "Sign in", icon = Icons.Default.Login, enabled = !busy && username.isNotBlank() && password.isNotEmpty()) {
                    busy = true; error = ""
                    scope.launch {
                        val e = Repo.signIn(username, password)
                        busy = false
                        if (e == null) password = "" else error = e
                    }
                }
                Spacer(Modifier.weight(1f))
                Text("Off: everything stays on this phone.", style = body(11.sp, th.muted))
            }
        }
        if (error.isNotEmpty()) Text(error, style = body(12.sp, MaterialTheme.colorScheme.error))
    }
}

/** Me → Assistant: paste your own Gemini (free) or Claude key once (stored encrypted on the hub), then chat. Changes sync everywhere. */
@Composable
private fun AssistantCard(dev: DeviceSettings) {
    val th = t()
    val scope = rememberCoroutineScope()
    var status by remember { mutableStateOf<AssistantStatus?>(null) }
    var models by remember { mutableStateOf<List<AIModel>>(emptyList()) }
    var provider by remember { mutableStateOf("gemini") }
    var key by remember { mutableStateOf("") }
    var input by remember { mutableStateOf("") }
    var menu by remember { mutableStateOf(false) }
    val history = remember { mutableStateListOf<Pair<String, String>>() }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf("") }
    LaunchedEffect(dev.username) {
        if (dev.username.isNotEmpty()) {
            status = Repo.assistantStatus()
            if (status?.hasKey == true && status?.provider == "gemini") models = Repo.assistantModels()
        }
    }
    val s = status
    Card(if (s?.hasKey == true) s.who else "Assistant", Icons.Default.AutoAwesome) {
        when {
            dev.username.isEmpty() -> Text("Sign in (Account & sync) to talk to your own AI here.", style = body(12.sp, th.muted))
            s == null -> Text("Connecting…", style = body(12.sp, th.muted))
            !s.enabled -> Text("The assistant is turned off on this hub.", style = body(12.sp, th.muted))
            !s.hasKey -> {
                Text("Your own AI can create projects, add and update tasks, and put things on your calendar.", style = body(12.sp, th.muted))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf("gemini" to "Gemini (free)", "anthropic" to "Claude").forEach { (id, label) ->
                        FilterChip(selected = provider == id, onClick = { provider = id; error = "" }, label = { Text(label) })
                    }
                }
                Text(if (provider == "gemini") "Create a free key at aistudio.google.com → Get API key. Free keys have daily limits; Flash models are the free ones."
                     else "Paste a Claude API key from console.anthropic.com → API keys (billed to your Claude account).", style = body(12.sp, th.muted))
                OutlinedTextField(key, { key = it }, label = { Text(if (provider == "gemini") "Gemini API key" else "Claude API key") }, singleLine = true,
                    visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth())
                AccentButton(if (busy) "Checking…" else "Save key", enabled = !busy && key.isNotBlank()) {
                    busy = true; error = ""
                    scope.launch {
                        Repo.saveAssistantKey(key, provider).onSuccess { (st, m) -> key = ""; status = st; models = m }.onFailure { error = it.message ?: "" }
                        busy = false
                    }
                }
            }
            else -> {
                if (s.provider == "gemini" && models.isNotEmpty()) {
                    Box {
                        TextButton({ menu = true }) { Text("Model: ${models.firstOrNull { it.id == s.model }?.label ?: s.model ?: "choose"} ▾", color = th.text) }
                        DropdownMenu(menu, { menu = false }) {
                            models.forEach { m ->
                                DropdownMenuItem(text = { Text(m.label) }, onClick = {
                                    menu = false
                                    scope.launch { val e = Repo.setAssistantModel(m.id); if (e == null) status = s.copy(model = m.id) else error = e }
                                })
                            }
                        }
                    }
                } else Text(if (s.provider == "gemini") s.model ?: "" else "Claude Opus 5.6", style = body(11.sp, th.muted))
                if (history.isEmpty()) Text("Ask about your day, or tell ${s.who} what to set up.", style = body(12.sp, th.muted))
                history.forEach { (role, text) ->
                    Text(text, style = body(13.sp, th.text), modifier = Modifier.fillMaxWidth(if (role == "user") 1f else 0.92f)
                        .clip(RoundedCornerShape(12.dp)).background(if (role == "user") th.accent.copy(alpha = 0.2f) else th.surface).padding(10.dp))
                }
                if (busy) LinearProgressIndicator(Modifier.fillMaxWidth(), color = th.accent)
                OutlinedTextField(input, { input = it }, label = { Text("Message ${s.who}") }, placeholder = { Text("Create a project “Website launch” with 4 tasks") },
                    modifier = Modifier.fillMaxWidth(), enabled = !busy, maxLines = 4)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    AccentButton("Send", icon = Icons.AutoMirrored.Filled.Send, enabled = !busy && input.isNotBlank()) {
                        val text = input.trim(); input = ""; history.add("user" to text); busy = true; error = ""
                        scope.launch {
                            val (reply, e) = Repo.ask(history.toList())
                            busy = false
                            if (reply != null) history.add("assistant" to reply) else { history.removeAt(history.lastIndex); error = e ?: "" }
                        }
                    }
                    Spacer(Modifier.weight(1f))
                    TextButton({ scope.launch { Repo.saveAssistantKey(null).onSuccess { history.clear(); models = emptyList(); status = AssistantStatus(true, false) } } }) { Text("Remove key", color = th.muted) }
                }
            }
        }
        if (error.isNotEmpty()) Text(error, style = body(12.sp, MaterialTheme.colorScheme.error))
    }
}

@Composable
private fun BackupCard(dev: DeviceSettings) {
    val th = t()
    val ctx = LocalContext.current
    var message by remember { mutableStateOf("") }
    var pending by remember { mutableStateOf<PlannerData?>(null) }
    var confirmErase by remember { mutableStateOf(false) }
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri != null) message = runCatching {
            ctx.contentResolver.openOutputStream(uri)!!.use { it.write(Repo.data.value.encode().toByteArray()) }; "Backup saved."
        }.getOrElse { "Could not save: ${it.message}" }
    }
    val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) runCatching { PlannerData.load(ctx.contentResolver.openInputStream(uri)!!.bufferedReader().readText()) }
            .onSuccess { pending = it }.onFailure { message = "That file isn't a planner backup." }
    }
    Card("Backup", Icons.Default.Save) {
        Text("Everything is saved on this phone. Save a backup file whenever you like.", style = body(12.sp, th.muted))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AccentButton("Save backup", icon = Icons.Default.Download) { save.launch("planner-backup-${Repo.today}.json") }
            AccentButton("Restore…", filled = false, icon = Icons.Default.Upload) { open.launch(arrayOf("application/json", "text/plain", "*/*")) }
        }
        if (message.isNotEmpty()) Text(message, style = body(12.sp, th.accent))
        Text("Erase everything in this environment…", style = body(12.sp, Color(0xFFE5484D)), modifier = Modifier.clickable { confirmErase = true }.padding(4.dp))
    }
    pending?.let { p ->
        AlertDialog(onDismissRequest = { pending = null }, title = { Text("Restore this backup?") },
            text = { Text("Merge keeps the newest version of each item. Replace overwrites this environment.") },
            confirmButton = { TextButton({ Repo.replaceAll(p); pending = null; message = "Backup restored." }) { Text("Replace") } },
            dismissButton = { TextButton({ Repo.mutate { Merge.data(it, p) }; pending = null; message = "Backup merged." }) { Text("Merge") } })
    }
    if (confirmErase) AlertDialog(onDismissRequest = { confirmErase = false }, title = { Text("Erase everything in “${dev.env}”?") },
        text = { Text("This can't be undone unless you saved a backup.") },
        confirmButton = { TextButton({ Repo.replaceAll(Seed.initial()); confirmErase = false; message = "Erased." }) { Text("Erase") } },
        dismissButton = { TextButton({ confirmErase = false }) { Text("Cancel") } })
}

