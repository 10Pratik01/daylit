package app.planner.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.*
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Device-local settings (never synced). */
@Serializable data class DeviceSettings(
    val mode: String = "separate",          // "separate" | "combined"
    val syncEnabled: Boolean = false,
    val serverURL: String = "",
    val deviceId: String = newId(),
    val lastSync: Long? = null,
    /** Signed-in account. The password is never stored; the device token is encrypted with the Android Keystore. */
    val username: String = "",
    val displayName: String = "",
    /** Hub version of this planner at the last sync (for the cheap change check). */
    val version: Long = 0,
    /** This device's own look; null = use the shared look in prefs. */
    val look: DeviceLook? = null,
) { val env get() = if (mode == "combined") "combined" else "android" }

/** The look fields of Prefs, kept per device when "Use a different look on this device" is on. */
@Serializable data class DeviceLook(val themeId: String = "ember", val custom: ThemeColors? = null, val glass: Double = 0.06, val corner: Double = 22.0) {
    fun applyTo(p: Prefs) = p.copy(themeId = themeId, custom = custom, glass = glass, corner = corner)
    companion object { fun of(p: Prefs) = DeviceLook(p.themeId, p.custom, p.glass, p.corner) }
}

/** Prefs as this device draws them: the shared look, or the device's own when it has one. */
fun PlannerData.lookPrefs(dev: DeviceSettings): Prefs = dev.look?.applyTo(prefs) ?: prefs

/** One JSON file per environment in app-private storage. All access goes through [lock]. */
class Store(private val dir: File) {
    private val lock = Any()
    private fun dataFile(env: String) = File(dir, "planner-$env.json")
    private val deviceFile get() = File(dir, "device.json")

    fun loadDevice(): DeviceSettings = synchronized(lock) {
        runCatching { PlannerJson.decodeFromString(DeviceSettings.serializer(), deviceFile.readText()) }.getOrNull()
            ?: DeviceSettings().also { writeAtomic(deviceFile, PlannerJson.encodeToString(DeviceSettings.serializer(), it)) }
    }
    fun saveDevice(s: DeviceSettings) = synchronized(lock) { writeAtomic(deviceFile, PlannerJson.encodeToString(DeviceSettings.serializer(), s)) }

    fun load(env: String): PlannerData? = synchronized(lock) {
        val f = dataFile(env)
        if (!f.exists()) null else runCatching { PlannerData.load(f.readText()) }.getOrNull()
    }

    fun save(d: PlannerData, env: String) = synchronized(lock) {
        val f = dataFile(env)
        if (f.exists()) f.copyTo(File(dir, f.name + ".bak"), overwrite = true)   // one rolling backup
        writeAtomic(f, d.encode())
    }

    private fun writeAtomic(f: File, text: String) {
        val tmp = File(f.parentFile, f.name + ".tmp")
        tmp.writeText(text)
        if (!tmp.renameTo(f)) { f.delete(); tmp.renameTo(f) }
    }
}

/** Process-wide state. The activity and the widgets (same process) both use it. */
object Repo {
    private lateinit var store: Store
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var saveJob: Job? = null
    private var syncJob: Job? = null
    private var syncing = false
    var onSaved: (() -> Unit)? = null           // set by the app to refresh widgets
    var token: () -> String? = { null }          // set by init (keystore); swapped in tests
    var storeToken: (String?) -> Unit = {}
    /** The hosted backend, built in (android/gradle.properties planner.hubUrl); tests override it. */
    var hubUrl: () -> String = { app.planner.BuildConfig.HUB_URL }
    /** Local edits not yet pushed. When false, the minute timer only asks the hub whether anything changed. */
    @Volatile private var dirty = true
    /** Week-calendar undo: each entry is an item as it was before a drag (SPEC). Local only, newest last. */
    val moveUndo = MutableStateFlow<List<PlanItem>>(emptyList())

    private val _data = MutableStateFlow(PlannerData())
    val data: StateFlow<PlannerData> = _data.asStateFlow()
    private val _device = MutableStateFlow(DeviceSettings())
    val device: StateFlow<DeviceSettings> = _device.asStateFlow()
    val syncStatus = MutableStateFlow("")

    val today: String get() = DateKey.today()
    /** The day Today shows: null = today; a past day picked with the day navigator. */
    val viewDay = MutableStateFlow<String?>(null)
    val day: String get() = viewDay.value?.let { minOf(it, today) } ?: today
    private var ready = false

    @Synchronized fun init(context: Context) {
        if (ready) return
        ready = true
        val app = context.applicationContext
        store = Store(app.filesDir)
        val secure = SecureToken(app)
        token = { secure.get() }
        storeToken = { secure.set(it) }
        _device.value = store.loadDevice()
        _data.value = store.load(_device.value.env) ?: Seed.initial().also { store.save(it, _device.value.env) }
        // Offline-first: edits are saved locally at once; this retries every 30 s until the hub is reachable.
        scope.launch { while (isActive) { delay(60_000); tick() } }
        syncNow()
    }

    /** For tests: use a folder and skip keystore/timers. */
    fun initForTest(dir: File) {
        store = Store(dir); ready = true
        _device.value = store.loadDevice()
        _data.value = store.load(_device.value.env) ?: Seed.initial()
    }

    // MARK: persistence

    fun mutate(change: (PlannerData) -> PlannerData) {
        _data.value = change(_data.value)
        saveJob?.cancel()
        saveJob = scope.launch { delay(350); saveNow() }
    }

    fun saveNow() {
        saveJob?.cancel()
        store.save(_data.value, _device.value.env)
        onSaved?.invoke()
        changed()
    }

    fun setMode(mode: String) {
        if (mode == _device.value.mode) return
        saveNow()
        _device.value = _device.value.copy(mode = mode).also(store::saveDevice)
        _data.value = store.load(_device.value.env) ?: if (mode == "combined") PlannerData() else Seed.initial()
        onSaved?.invoke()
        changed()
    }

    fun updateDevice(change: (DeviceSettings) -> DeviceSettings) {
        _device.value = change(_device.value).also(store::saveDevice)
    }

    fun replaceAll(d: PlannerData) {
        val t = nowMs()
        _data.value = d.copy(
            profile = d.profile.copy(updatedAt = t), prefs = d.prefs.copy(updatedAt = t),
            items = d.items.map { it.copy(updatedAt = t) }, list = d.list.map { it.copy(updatedAt = t) },
            days = d.days.map { it.copy(updatedAt = t) }, habits = d.habits.map { it.copy(updatedAt = t) },
            streaks = d.streaks.map { it.copy(updatedAt = t) }, goals = d.goals.map { it.copy(updatedAt = t) },
            years = d.years.map { it.copy(updatedAt = t) }, notes = d.notes.map { it.copy(updatedAt = t) },
            trackers = d.trackers.map { it.copy(updatedAt = t) }, projects = d.projects.map { it.copy(updatedAt = t) },
        )
        saveNow()
    }

    // MARK: typed helpers (each bumps updatedAt)

    fun updateItem(id: String, f: (PlanItem) -> PlanItem) = mutate { d -> d.copy(items = d.items.map { if (it.id == id) f(it).copy(updatedAt = nowMs()) else it }) }
    fun updateList(id: String, f: (ListItem) -> ListItem) = mutate { d -> d.copy(list = d.list.map { if (it.id == id) f(it).copy(updatedAt = nowMs()) else it }) }
    fun updateHabit(id: String, f: (Habit) -> Habit) = mutate { d -> d.copy(habits = d.habits.map { if (it.id == id) f(it).copy(updatedAt = nowMs()) else it }) }
    fun updateStreak(id: String, f: (Streak) -> Streak) = mutate { d -> d.copy(streaks = d.streaks.map { if (it.id == id) f(it).copy(updatedAt = nowMs()) else it }) }
    fun updateGoal(id: String, f: (Goal) -> Goal) = mutate { d -> d.copy(goals = d.goals.map { if (it.id == id) f(it).copy(updatedAt = nowMs()) else it }) }
    fun updateNote(id: String, f: (Note) -> Note) = mutate { d -> d.copy(notes = d.notes.map { if (it.id == id) f(it).copy(updatedAt = nowMs()) else it }) }
    fun updateProject(id: String, f: (Project) -> Project) = mutate { d -> d.copy(projects = d.projects.map { if (it.id == id) f(it).copy(updatedAt = nowMs()) else it }) }
    fun updateTracker(id: String, f: (Tracker) -> Tracker) = mutate { d -> d.copy(trackers = d.trackers.map { if (it.id == id) f(it).copy(updatedAt = nowMs()) else it }) }

    fun updateDay(k: String, f: (DayLog) -> DayLog) = mutate { d ->
        val existing = d.days.firstOrNull { it.id == k }
        val next = f(existing ?: DayLog(id = k)).copy(updatedAt = nowMs())
        d.copy(days = if (existing != null) d.days.map { if (it.id == k) next else it } else d.days + next)
    }
    /** Look changes go to this device only when it has its own look, otherwise to the shared (synced) prefs. */
    fun updateLook(f: (Prefs) -> Prefs) {
        val dev = _device.value
        if (dev.look == null) { updatePrefs(f); return }
        updateDevice { it.copy(look = DeviceLook.of(f(_data.value.lookPrefs(dev)))) }
        onSaved?.invoke()
    }
    fun setOwnLook(on: Boolean) { updateDevice { it.copy(look = if (on) DeviceLook.of(_data.value.prefs) else null) }; onSaved?.invoke() }

    fun updatePrefs(f: (Prefs) -> Prefs) = mutate { it.copy(prefs = f(it.prefs).copy(updatedAt = nowMs())) }
    fun updateProfile(f: (Profile) -> Profile) = mutate { it.copy(profile = f(it.profile).copy(updatedAt = nowMs())) }
    fun updateYear(y: Int, f: (YearPlan) -> YearPlan) = mutate { d ->
        val id = y.toString()
        val existing = d.years.firstOrNull { it.id == id }
        val next = f(existing ?: YearPlan(id = id)).copy(updatedAt = nowMs())
        d.copy(years = if (existing != null) d.years.map { if (it.id == id) next else it } else d.years + next)
    }

    /** Natural-language add. `forceItem` = quick-add contexts where everything becomes a plan item. */
    fun addEntry(text: String, ref: String? = null, defaultDate: String? = null, forceItem: Boolean = false): Parsed? {
        var p = NLParser.parse(text, ref ?: today, defaultDate) ?: return null
        if (forceItem && p.kind == Parsed.Kind.LIST) p = p.copy(kind = Parsed.Kind.ITEM, date = defaultDate ?: today)
        when (p.kind) {
            Parsed.Kind.ITEM -> mutate { it.copy(items = it.items + PlanItem(title = p.title, date = p.date, endDate = p.endDate, alarm = p.alarm, time = p.time, duration = p.duration, repeatDays = p.repeatDays, createdAt = nowMs())) }
            Parsed.Kind.LIST -> mutate { it.copy(list = it.list + ListItem(title = p.title)) }
        }
        return p
    }

    // MARK: calendar moves

    fun moveItem(id: String, day: String, target: String, minutes: Int) {
        val old = _data.value.items.firstOrNull { it.id == id } ?: return
        val new = old.moved(day, target, minutes)
        if (new.date == old.date && new.time == old.time && new.repeatDays == old.repeatDays) return
        moveUndo.value = (moveUndo.value + old).takeLast(50)
        mutate { d -> d.copy(items = d.items.map { if (it.id == id) new else it }) }
    }

    /** Resize from the corner handle: new length and/or last day. Undoable like a move. */
    fun resizeItem(id: String, duration: Int?, endDate: String?) {
        val old = _data.value.items.firstOrNull { it.id == id } ?: return
        if (old.duration == duration && old.endDate == endDate) return
        moveUndo.value = (moveUndo.value + old).takeLast(50)
        updateItem(id) { it.copy(duration = duration, endDate = endDate) }
    }

    /** Move a habit up (-1) or down (+1); every habit gets its new rank so the order syncs. */
    fun moveHabit(id: String, delta: Int) {
        val hs = _data.value.liveHabits.toMutableList()
        val i = hs.indexOfFirst { it.id == id }
        if (i < 0 || i + delta !in hs.indices) return
        java.util.Collections.swap(hs, i, i + delta)
        val rank = hs.withIndex().associate { it.value.id to it.index.toDouble() }
        val t = nowMs()
        mutate { d -> d.copy(habits = d.habits.map { h -> rank[h.id]?.takeIf { it != h.order }?.let { h.copy(order = it, updatedAt = t) } ?: h }) }
    }

    fun undoMove() {
        val stack = moveUndo.value
        val old = stack.lastOrNull() ?: return
        moveUndo.value = stack.dropLast(1)
        val restored = old.copy(updatedAt = nowMs())   // newer than the move, so the undo also wins on other devices
        mutate { d -> d.copy(items = d.items.map { if (it.id == old.id) restored else it }) }
    }

    fun toggleItem(id: String, k: String) = updateItem(id) { it.copy(doneDates = if (k in it.doneDates) it.doneDates - k else it.doneDates + k) }
    fun toggleHabit(id: String, k: String) = updateHabit(id) { it.copy(doneDates = if (k in it.doneDates) it.doneDates - k else it.doneDates + k) }

    // MARK: sync (SPEC "Sync API")

    /** Push local edits, or else one cheap version check and a sync only when the hub changed (saves database calls). */
    fun tick() {
        val dev = _device.value
        if (!dev.syncEnabled || syncing) return
        if (dirty) { syncNow(); return }
        val base = validBase(hubUrl()).getOrNull() ?: return
        val tok = token() ?: return
        scope.launch {
            val changed = runCatching { withContext(Dispatchers.IO) { request("GET", "$base/api/v1/changes?env=${dev.env}&since=${dev.version}", tok, null) } }
                .getOrNull()?.takeIf { it.first == 200 }?.let { PlannerJson.parseToJsonElement(it.second).jsonObject["changed"]?.jsonPrimitive?.booleanOrNull } ?: false
            if (changed && _device.value.env == dev.env) syncNow()
        }
    }

    private fun changed() {
        dirty = true
        syncJob?.cancel()
        syncJob = scope.launch { delay(2000); syncNow() }
    }

    /** https only, except for a hub on this device / the emulator host. Returns the base URL or an error message. */
    fun validBase(raw: String): Result<String> {
        val base = raw.trim().trimEnd('/')
        val u = runCatching { URL(base) }.getOrNull()
        if (u == null || u.host.isNullOrEmpty() || u.protocol !in setOf("http", "https")) return Result.failure(IllegalArgumentException("Add the website address, like https://your-planner.vercel.app"))
        if (u.host.lowercase().startsWith("your-planner")) return Result.failure(IllegalArgumentException("This build has no Daylit website address yet (set planner.hubUrl in gradle.properties)."))
        if (u.protocol == "http" && u.host !in setOf("localhost", "127.0.0.1", "10.0.2.2")) return Result.failure(IllegalArgumentException("Use https for remote servers"))
        return Result.success(base)
    }

    fun syncNow() {
        val dev = _device.value
        if (!dev.syncEnabled || syncing) return
        val base = validBase(hubUrl()).getOrElse { syncStatus.value = it.message ?: ""; return }
        val tok = token()
        if (tok.isNullOrEmpty()) { syncStatus.value = "Sign in to sync"; return }
        syncing = true
        dirty = false
        syncStatus.value = "Syncing…"
        val env = dev.env
        val body = buildJsonObject {
            put("env", env); put("deviceId", dev.deviceId); put("platform", "android")
            put("data", PlannerData.toJsonElement(_data.value))
        }.toString()
        scope.launch {
            try {
                val (code, text) = withContext(Dispatchers.IO) { request("POST", "$base/api/v1/sync", tok, body) }
                when {
                    code == 401 -> { dirty = true; syncStatus.value = "Signed out on the website — sign in again" }
                    code != 200 -> { dirty = true; syncStatus.value = "Server error $code — will retry" }
                    _device.value.env != env -> Unit   // switched environment mid-request
                    else -> {
                        val root = PlannerJson.parseToJsonElement(text).jsonObject
                        val remote = root["data"]?.let(PlannerData::fromJsonElement)
                        if (remote == null) syncStatus.value = "Unexpected server reply"
                        else {
                            val merged = Merge.data(_data.value, remote)
                            if (merged != _data.value) { _data.value = merged; store.save(merged, env); onSaved?.invoke() }
                            val name = root["account"]?.jsonObject?.get("displayName")?.jsonPrimitive?.contentOrNull
                            val version = root["version"]?.jsonPrimitive?.longOrNull
                            updateDevice { it.copy(lastSync = nowMs(), displayName = name ?: it.displayName, version = version ?: it.version) }
                            syncStatus.value = "Synced"
                        }
                    }
                }
            } catch (e: Exception) {
                dirty = true
                syncStatus.value = "Offline — will retry"
            } finally { syncing = false }
        }
    }

    // MARK: account

    /** Username + password → a device token for this phone. Turns sync on. Returns an error message, or null. */
    suspend fun signIn(username: String, password: String): String? {
        val base = validBase(hubUrl()).getOrElse { return it.message }
        val body = buildJsonObject {
            put("username", username.trim()); put("password", password); put("platform", "android")
            put("deviceName", (android.os.Build.MODEL ?: "Android").take(60))
        }.toString()
        val (code, text) = try { withContext(Dispatchers.IO) { request("POST", "$base/api/v1/login", null, body) } }
                           catch (e: Exception) { return "Can't reach the website. Check the address and your connection." }
        val json = runCatching { PlannerJson.parseToJsonElement(text).jsonObject }.getOrNull()
        if (code != 200) return json?.get("error")?.jsonPrimitive?.contentOrNull ?: "Server error $code"
        val t = json?.get("token")?.jsonPrimitive?.contentOrNull ?: return "Unexpected server reply"
        storeToken(t)
        updateDevice {
            it.copy(serverURL = base, syncEnabled = true,
                username = json["username"]?.jsonPrimitive?.contentOrNull ?: username.trim(),
                displayName = json["displayName"]?.jsonPrimitive?.contentOrNull ?: username.trim())
        }
        syncNow()
        return null
    }

    /** Revokes this phone's token on the hub (best effort) and forgets it. Local data stays. */
    fun signOut() {
        val t = token()
        val base = validBase(hubUrl()).getOrNull()
        if (t != null && base != null) scope.launch { runCatching { withContext(Dispatchers.IO) { request("POST", "$base/api/v1/logout", t, "{}") } } }
        storeToken(null)
        updateDevice { it.copy(syncEnabled = false, username = "", displayName = "") }
        syncStatus.value = ""
    }

    /** Account name: free text, shared by every device signed in to this account. Returns an error message, or null. */
    suspend fun setAccountName(name: String): String? {
        val t = token() ?: return "Sign in first"
        val base = validBase(hubUrl()).getOrElse { return it.message }
        val body = buildJsonObject { put("displayName", name) }.toString()
        val (code, text) = try { withContext(Dispatchers.IO) { request("PUT", "$base/api/v1/account", t, body) } }
                           catch (e: Exception) { return "Offline — try again when you're connected" }
        val json = runCatching { PlannerJson.parseToJsonElement(text).jsonObject }.getOrNull()
        if (code != 200) return json?.get("error")?.jsonPrimitive?.contentOrNull ?: "Server error $code"
        updateDevice { it.copy(displayName = json?.get("displayName")?.jsonPrimitive?.contentOrNull ?: name) }
        return null
    }

    // MARK: Assistant (the user's own Gemini or Claude key, stored encrypted on the hub)

    private suspend fun hub(method: String, path: String, body: String? = null): Pair<Int, JsonObject?> {
        val t = token() ?: return 401 to null
        val base = validBase(hubUrl()).getOrElse { return 400 to null }
        val (code, text) = withContext(Dispatchers.IO) { request(method, "$base$path", t, body) }
        return code to runCatching { PlannerJson.parseToJsonElement(text).jsonObject }.getOrNull()
    }
    private fun err(code: Int, j: JsonObject?) = j?.get("error")?.jsonPrimitive?.contentOrNull ?: "Server error $code"

    /** Returns the assistant setup (enabled by the admin, key saved, provider, model), or null when offline / signed out. */
    suspend fun assistantStatus(): AssistantStatus? = runCatching {
        val (code, j) = hub("GET", "/api/v1/assistant")
        if (code != 200 || j == null) null else AssistantStatus(
            j["enabled"]?.jsonPrimitive?.booleanOrNull ?: false, j["hasKey"]?.jsonPrimitive?.booleanOrNull ?: false,
            j["provider"]?.jsonPrimitive?.contentOrNull, j["model"]?.jsonPrimitive?.contentOrNull)
    }.getOrNull()

    private fun models(j: JsonObject?) = (j?.get("models") as? JsonArray).orEmpty().mapNotNull { el ->
        val o = el as? JsonObject ?: return@mapNotNull null
        AIModel(o["id"]?.jsonPrimitive?.contentOrNull ?: return@mapNotNull null, o["name"]?.jsonPrimitive?.contentOrNull ?: "",
            o["free"]?.jsonPrimitive?.booleanOrNull ?: false, o["preview"]?.jsonPrimitive?.booleanOrNull ?: false)
    }

    /** Saves (or with null removes) the key for `provider` ("gemini" or "anthropic"). Returns (status, models) or an error message. */
    suspend fun saveAssistantKey(key: String?, provider: String = "gemini"): Result<Pair<AssistantStatus, List<AIModel>>> = try {
        val (code, j) = if (key == null) hub("DELETE", "/api/v1/assistant/key")
            else hub("PUT", "/api/v1/assistant/key", buildJsonObject { put("apiKey", key.trim()); put("provider", provider) }.toString())
        if (code == 200) Result.success(AssistantStatus(true, key != null, j?.get("provider")?.jsonPrimitive?.contentOrNull, j?.get("model")?.jsonPrimitive?.contentOrNull) to models(j))
        else Result.failure(Exception(err(code, j)))
    } catch (e: Exception) { Result.failure(Exception("Can't reach the website right now.")) }

    suspend fun assistantModels(): List<AIModel> = runCatching { hub("GET", "/api/v1/assistant/models").let { (c, j) -> if (c == 200) models(j) else emptyList() } }.getOrDefault(emptyList())

    /** Switches the Gemini model. Returns an error message, or null. */
    suspend fun setAssistantModel(id: String): String? = try {
        val (code, j) = hub("PUT", "/api/v1/assistant/model", buildJsonObject { put("model", id) }.toString())
        if (code == 200) null else err(code, j)
    } catch (e: Exception) { "Can't reach the website right now." }

    /** One chat turn. Returns (reply, error); merges any planner changes the assistant made. */
    suspend fun ask(history: List<Pair<String, String>>): Pair<String?, String?> = try {
        val env = _device.value.env
        val body = buildJsonObject {
            put("env", env); put("today", today)
            put("messages", buildJsonArray { history.forEach { (r, t) -> add(buildJsonObject { put("role", r); put("text", t) }) } })
        }.toString()
        val (code, j) = hub("POST", "/api/v1/assistant/chat", body)
        if (code != 200 || j == null) null to err(code, j) else {
            if (j["changed"]?.jsonPrimitive?.booleanOrNull == true && _device.value.env == env) {
                j["data"]?.let(PlannerData::fromJsonElement)?.let { remote ->
                    val merged = Merge.data(_data.value, remote)
                    if (merged != _data.value) { _data.value = merged; store.save(merged, env); onSaved?.invoke() }
                }
                j["version"]?.jsonPrimitive?.longOrNull?.let { v -> updateDevice { it.copy(version = v) } }
            }
            (j["reply"]?.jsonPrimitive?.contentOrNull ?: "") to null
        }
    } catch (e: Exception) { null to "Can't reach the website right now." }

    private fun request(method: String, url: String, token: String?, body: String?): Pair<Int, String> {
        val c = URL(url).openConnection() as HttpURLConnection
        return try {
            c.requestMethod = method; c.connectTimeout = 15_000; c.readTimeout = 20_000
            c.setRequestProperty("Content-Type", "application/json")
            if (token != null) c.setRequestProperty("Authorization", "Bearer $token")
            if (body != null) { c.doOutput = true; c.outputStream.use { it.write(body.toByteArray()) } }
            val code = c.responseCode
            code to ((if (code < 400) c.inputStream else c.errorStream)?.bufferedReader()?.readText() ?: "")
        } finally { c.disconnect() }
    }
}

object Seed {
    fun initial() = PlannerData(habits = listOf("Move for 30 minutes", "Read before bed", "Phone down by 10", "Plan tomorrow").map { Habit(name = it) })
}

/** Sync token encrypted with an Android Keystore AES key. */
class SecureToken(context: Context) {
    private val prefs = context.getSharedPreferences("secure", Context.MODE_PRIVATE)
    private val alias = "planner-sync-token"

    private fun key(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(alias, null) as? SecretKey)?.let { return it }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build())
        return gen.generateKey()
    }

    fun get(): String? = runCatching {
        val iv = Base64.decode(prefs.getString("iv", null) ?: return null, Base64.NO_WRAP)
        val ct = Base64.decode(prefs.getString("ct", null) ?: return null, Base64.NO_WRAP)
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, iv)) }
        String(c.doFinal(ct))
    }.getOrNull()

    fun set(value: String?) {
        if (value.isNullOrEmpty()) { prefs.edit().remove("iv").remove("ct").apply(); return }
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key()) }
        val ct = c.doFinal(value.toByteArray())
        prefs.edit().putString("iv", Base64.encodeToString(c.iv, Base64.NO_WRAP)).putString("ct", Base64.encodeToString(ct, Base64.NO_WRAP)).apply()
    }
}

data class AssistantStatus(val enabled: Boolean, val hasKey: Boolean, val provider: String? = null, val model: String? = null) {
    val who get() = providerName(provider)
}
data class AIModel(val id: String, val name: String, val free: Boolean, val preview: Boolean) {
    val label get() = name.ifBlank { id } + if (free) " · free tier" else if (preview) " · preview" else ""
}
fun providerName(p: String?) = when (p) { "gemini" -> "Gemini"; "anthropic" -> "Claude"; else -> "AI" }
