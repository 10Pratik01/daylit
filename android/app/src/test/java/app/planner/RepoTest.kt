package app.planner

import app.planner.data.*
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import kotlinx.serialization.json.*
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test
import java.io.File
import java.net.InetSocketAddress
import java.nio.file.Files

@OptIn(ExperimentalCoroutinesApi::class)
class RepoTest {
    private lateinit var dir: File

    @Before fun setUp() {
        Dispatchers.setMain(UnconfinedTestDispatcher())
        dir = Files.createTempDirectory("planner").toFile()
        Repo.initForTest(dir)
    }
    @After fun tearDown() { Dispatchers.resetMain(); dir.deleteRecursively() }

    private fun disk(env: String) = PlannerData.load(File(dir, "planner-$env.json").readText())

    @Test fun deviceLookStaysOnThisDevice() {
        Repo.updateLook { it.copy(themeId = "ocean") }
        assertEquals("ocean", Repo.data.value.prefs.themeId)
        Repo.setOwnLook(true)
        Repo.updateLook { it.copy(themeId = "forest", corner = 10.0) }
        assertEquals("ocean", Repo.data.value.prefs.themeId)
        assertEquals("forest", Repo.data.value.lookPrefs(Repo.device.value).themeId)
        assertEquals(10.0, Repo.device.value.look!!.corner, 0.0)
        Repo.setOwnLook(false)
        assertEquals("ocean", Repo.data.value.lookPrefs(Repo.device.value).themeId)
    }

    @Test fun addEntryRoutesAndSaves() {
        assertEquals(4, Repo.data.value.habits.size)
        Repo.addEntry("dentist tue 4pm"); Repo.addEntry("buy flowers"); Repo.addEntry("walk", defaultDate = "2026-12-18", forceItem = true)
        Repo.saveNow()
        assertEquals(listOf("Dentist", "Walk"), disk("android").items.map { it.title })
        assertEquals("2026-12-18", disk("android").items[1].date)
        assertEquals(listOf("Buy flowers"), disk("android").list.map { it.title })
    }

    @Test fun toggleBumpsUpdatedAt() {
        Repo.mutate { it.copy(items = it.items + PlanItem(id = "x", title = "A", date = "2026-12-15", updatedAt = 1)) }
        Repo.toggleItem("x", "2026-12-15")
        val it = Repo.data.value.items.first { it.id == "x" }
        assertEquals(listOf("2026-12-15"), it.doneDates)
        assertTrue(it.updatedAt > 1)
    }

    @Test fun modeSwitchUsesSeparateFiles() {
        Repo.mutate { it.copy(list = it.list + ListItem(title = "Phone only")) }
        Repo.setMode("combined")
        assertEquals("combined", Repo.device.value.env)
        assertTrue(Repo.data.value.list.isEmpty())
        Repo.mutate { it.copy(list = it.list + ListItem(title = "Shared")) }
        Repo.setMode("separate")
        assertEquals(listOf("Phone only"), Repo.data.value.list.map { it.title })
        assertEquals(listOf("Shared"), disk("combined").list.map { it.title })
    }

    @Test fun replaceAllOverwrites() {
        Repo.mutate { it.copy(list = it.list + ListItem(title = "Old")) }
        Repo.replaceAll(PlannerData(list = listOf(ListItem(title = "From backup", updatedAt = 1))))
        assertEquals(listOf("From backup"), disk("android").list.map { it.title })
    }

    @Test fun syncRoundTripWithHub() {
        var seenAuth: String? = null
        var seenBody: JsonObject? = null
        val remote = PlannerData(list = listOf(ListItem(title = "From Mac", updatedAt = nowMs())))
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/api/v1/sync") { ex ->
                seenAuth = ex.requestHeaders.getFirst("Authorization")
                seenBody = Json.parseToJsonElement(ex.requestBody.readBytes().decodeToString()).jsonObject
                val out = buildJsonObject { put("data", PlannerData.toJsonElement(remote)); put("serverTime", 0) }.toString().toByteArray()
                ex.sendResponseHeaders(200, out.size.toLong()); ex.responseBody.use { it.write(out) }
            }
            start()
        }
        try {
            Repo.token = { "secret" }
            Repo.mutate { it.copy(list = it.list + ListItem(title = "Local")) }
            Repo.hubUrl = { "http://127.0.0.1:${server.address.port}" }; Repo.updateDevice { it.copy(syncEnabled = true) }
            Repo.syncNow()
            awaitStatus("Synced")
            assertEquals("Synced", Repo.syncStatus.value)
            assertEquals(setOf("Local", "From Mac"), Repo.data.value.list.map { it.title }.toSet())
            assertEquals("Bearer secret", seenAuth)
            assertEquals("android", seenBody!!["env"]!!.jsonPrimitive.content)
            assertEquals("android", seenBody!!["platform"]!!.jsonPrimitive.content)
        } finally { server.stop(0) }
    }

    @Test fun signInStoresTokenNotPassword() {
        var stored: String? = null
        Repo.storeToken = { stored = it }
        Repo.token = { stored }
        var accept = false
        var loginBody: JsonObject? = null
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/api/v1/login") { ex ->
                loginBody = Json.parseToJsonElement(ex.requestBody.readBytes().decodeToString()).jsonObject
                val (code, out) = if (accept) 200 to """{"token":"tok123","username":"alex","displayName":"Alex"}"""
                                  else 401 to """{"error":"Wrong username or password"}"""
                val bytes = out.toByteArray(); ex.sendResponseHeaders(code, bytes.size.toLong()); ex.responseBody.use { it.write(bytes) }
            }
            createContext("/api/v1/sync") { ex -> ex.sendResponseHeaders(500, -1); ex.close() }
            createContext("/api/v1/logout") { ex -> ex.sendResponseHeaders(200, -1); ex.close() }
            start()
        }
        try {
            val url = "http://127.0.0.1:${server.address.port}"
            assertEquals("Wrong username or password", kotlinx.coroutines.runBlocking { Repo.also { it.hubUrl = { url } }.signIn("alex", "nope nope") })
            assertNull(stored); assertFalse(Repo.device.value.syncEnabled)
            accept = true
            assertNull(kotlinx.coroutines.runBlocking { Repo.signIn(" alex ", "correct horse") })
            assertEquals("tok123", stored)
            assertEquals("alex", Repo.device.value.username)
            assertEquals("Alex", Repo.device.value.displayName)
            assertTrue(Repo.device.value.syncEnabled)
            assertEquals("android", loginBody!!["platform"]!!.jsonPrimitive.content)
            assertFalse(File(dir, "device.json").readText().contains("correct horse"))
            Repo.signOut()
            assertNull(stored); assertEquals("", Repo.device.value.username); assertFalse(Repo.device.value.syncEnabled)
            assertEquals("Add the website address, like https://your-planner.vercel.app", kotlinx.coroutines.runBlocking { Repo.also { it.hubUrl = { "not a url" } }.signIn("a", "b") })
        } finally { server.stop(0) }
    }

    @Test fun moveAndUndo() {
        Repo.mutate { it.copy(items = it.items + PlanItem(id = "e", title = "Call", date = "2026-12-15", time = 600, updatedAt = 1)) }
        Repo.moveItem("e", "2026-12-15", "2026-12-17", 900)
        Repo.moveItem("e", "2026-12-17", "2026-12-17", 960)
        assertEquals(2, Repo.moveUndo.value.size)
        Repo.undoMove()
        assertEquals(900, Repo.data.value.items.first { it.id == "e" }.time)
        Repo.undoMove()
        val e = Repo.data.value.items.first { it.id == "e" }
        assertEquals("2026-12-15", e.date); assertEquals(600, e.time); assertTrue(e.updatedAt > 1)
        Repo.undoMove()
        assertTrue(Repo.moveUndo.value.isEmpty())
    }

    @Test fun refusesPlainHttpToRemoteHost() {
        Repo.token = { "secret" }
        Repo.hubUrl = { "http://evil.example" }; Repo.updateDevice { it.copy(syncEnabled = true) }
        Repo.syncNow()
        awaitStatus("Use https for remote servers")
        assertEquals("Use https for remote servers", Repo.syncStatus.value)
    }

    /** Sync runs in the background: wait (up to 10 s) for the status instead of a fixed sleep, so a busy machine doesn't fail the test. */
    private fun awaitStatus(expected: String, timeoutMs: Long = 10_000) {
        val end = System.currentTimeMillis() + timeoutMs
        while (Repo.syncStatus.value != expected && System.currentTimeMillis() < end) Thread.sleep(25)
    }
}
