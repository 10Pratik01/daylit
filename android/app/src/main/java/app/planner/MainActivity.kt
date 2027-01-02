package app.planner

import android.app.Application
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import app.planner.alarm.Alarms
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import app.planner.data.*
import app.planner.data.planYear
import app.planner.ui.*
import app.planner.widget.PlannerWidgets
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter

class PlannerApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Repo.init(this)
        Repo.onSaved = { PlannerWidgets.refresh(this); Alarms.schedule(this) }
        Alarms.channel(this)
        Alarms.schedule(this)
    }
}

enum class Tab(val icon: ImageVector) { Today(Icons.Default.WbSunny), Week(Icons.Default.CalendarMonth), Habits(Icons.Default.CheckBox), Year(Icons.Default.TrackChanges), Notes(Icons.Default.Description), Me(Icons.Default.Person) }

class MainActivity : ComponentActivity() {
    private val tab = mutableStateOf(Tab.Today)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        intent?.getStringExtra("tab")?.let { name -> Tab.entries.firstOrNull { it.name.equals(name, true) }?.let { tab.value = it } }
        // Save when leaving the app so nothing waits on the debounce.
        lifecycleScope.launch { repeatOnLifecycle(Lifecycle.State.STARTED) { try { delay(Long.MAX_VALUE) } finally { Repo.saveNow() } } }
        setContent { App(tab) }
        // Ask to show notifications once there is an alarm to ring (Android 13+).
        lifecycleScope.launch {
            Repo.data.collect { d ->
                if (!asked && Build.VERSION.SDK_INT >= 33 && d.items.any { !it.deleted && it.alarm != null } &&
                    checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                    asked = true
                    askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
                }
            }
        }
    }
    private var asked = false
    private val askNotifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }

    override fun onNewIntent(intent: android.content.Intent) {
        super.onNewIntent(intent)
        intent.getStringExtra("tab")?.let { name -> Tab.entries.firstOrNull { it.name.equals(name, true) }?.let { tab.value = it } }
    }
}

@Composable
fun App(tabState: MutableState<Tab>) {
    val d by Repo.data.collectAsStateWithLifecycle()
    val dev by Repo.device.collectAsStateWithLifecycle()
    val status by Repo.syncStatus.collectAsStateWithLifecycle()
    var now by remember { mutableStateOf(LocalDateTime.now()) }
    LaunchedEffect(Unit) { while (true) { delay(20_000); now = LocalDateTime.now() } }
    val th = Theme.from(d.lookPrefs(dev))
    val scheme = if (th.isLight) lightColorScheme(primary = th.accent, onPrimary = th.onAccent, background = th.bg, surface = th.surface, onSurface = th.text, onBackground = th.text, surfaceContainerLow = th.surface, surfaceContainerHigh = th.surface)
                 else darkColorScheme(primary = th.accent, onPrimary = th.onAccent, background = th.bg, surface = th.surface, onSurface = th.text, onBackground = th.text, surfaceContainerLow = th.surface, surfaceContainerHigh = th.surface)
    CompositionLocalProvider(LocalTheme provides th) {
        MaterialTheme(colorScheme = scheme) {
            Box(Modifier.fillMaxSize().background(th.bg)
                .background(Brush.radialGradient(listOf(th.accent.copy(alpha = if (th.isLight) 0.18f else 0.32f), Color.Transparent), center = Offset.Zero, radius = 1400f))) {
                Column(Modifier.fillMaxSize().systemBarsPadding()) {
                    Header(now)
                    Box(Modifier.weight(1f)) {
                        when (tabState.value) {
                            Tab.Today -> TodayScreen(d, now)
                            Tab.Week -> WeekScreen(d, now)
                            Tab.Habits -> HabitsScreen(d)
                            Tab.Year -> YearScreen(d)
                            Tab.Notes -> NotesScreen(d)
                            Tab.Me -> MeScreen(d, dev, status)
                        }
                    }
                    TabBar(tabState.value, d.planYear, d.hasCollisionInWeek(now.toLocalDate().toString())) { tabState.value = it }
                }
            }
        }
    }
}

@Composable
private fun Header(now: LocalDateTime) {
    val th = t()
    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(32.dp).clip(RoundedCornerShape(9.dp)).background(th.accent), contentAlignment = Alignment.Center) {
            Icon(Icons.Default.AutoAwesome, null, tint = th.onAccent, modifier = Modifier.size(18.dp))
        }
        Text("DAYLIT", style = display(22.sp, th.text), modifier = Modifier.padding(start = 10.dp).weight(1f))
        Column(horizontalAlignment = Alignment.End) {
            Text(now.format(DateTimeFormatter.ofPattern("h:mm a")), style = label(12.sp, th.text))
            Text(now.format(DateTimeFormatter.ofPattern("EEE, d MMM")), style = label(10.sp, th.muted))
        }
    }
}

@Composable
private fun TabBar(current: Tab, year: Int, weekClash: Boolean, onSelect: (Tab) -> Unit) {
    val th = t()
    Row(
        Modifier.padding(horizontal = 12.dp, vertical = 8.dp).fillMaxWidth().clip(CircleShape).background(th.surface.copy(alpha = 0.92f))
            .border(1.dp, th.stroke, CircleShape).padding(5.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Tab.entries.forEach { tab ->
            val sel = tab == current
            Column(
                Modifier.weight(1f).clip(CircleShape).background(if (sel) (if (th.isLight) Color.Black else Color.White) else Color.Transparent)
                    .clickable { onSelect(tab) }.padding(vertical = 8.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                val c = if (sel) (if (th.isLight) Color.White else Color.Black) else th.text.copy(alpha = 0.75f)
                Box {
                    Icon(tab.icon, null, tint = c, modifier = Modifier.size(18.dp))
                    if (tab == Tab.Week && weekClash) Icon(Icons.Default.Warning, "Collisions this week", tint = app.planner.ui.CollisionRed,
                        modifier = Modifier.size(12.dp).align(Alignment.TopEnd).offset(x = 9.dp, y = (-4).dp))
                }
                Text(if (tab == Tab.Year) "$year" else tab.name, style = body(11.sp, c, FontWeight.SemiBold))
            }
        }
    }
}
