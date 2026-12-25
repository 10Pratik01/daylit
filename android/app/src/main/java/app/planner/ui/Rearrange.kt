package app.planner.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.DragHandle
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import app.planner.data.*

private val ROW = 52.dp

/** Mobile rearranging: card names in a list, drag the handle to reorder, Done applies the new order. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RearrangeSheet(d: PlannerData, onDismiss: () -> Unit) {
    val th = t()
    val order = remember { Cards.ordered(d).toMutableStateList() }
    var dragging by remember { mutableStateOf<String?>(null) }
    var resetAll by remember { mutableStateOf(false) }
    var offset by remember { mutableFloatStateOf(0f) }
    val rowPx = with(LocalDensity.current) { ROW.toPx() }
    fun move(from: Int, to: Int) { if (to in order.indices) order.add(to, order.removeAt(from)) }

    // Swipe-to-dismiss is off so a downward drag on a handle never closes the sheet.
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        sheetGesturesEnabled = false, containerColor = th.bg, contentColor = th.text) {
        Column(Modifier.padding(horizontal = 20.dp).padding(bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("Rearrange", style = display(30.sp, th.text))
            Text("Drag ≡ to move a card. Done puts Today in this order.", style = body(13.sp, th.muted))
            // shortcut: no auto-scroll while dragging; a very long list is moved in two drags. Add it if people keep many custom cards.
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                order.forEach { id ->
                    key(id) {
                        val i = order.indexOf(id)
                        val active = dragging == id
                        val hidden = id in d.prefs.hiddenCards && !resetAll
                        Row(
                            Modifier.fillMaxWidth().height(ROW).zIndex(if (active) 1f else 0f)
                                .graphicsLayer { translationY = if (active) offset else 0f; shadowElevation = if (active) 12f else 0f }
                                .clip(RoundedCornerShape(12.dp))
                                .background(if (active) th.surface else th.bg)
                                .semantics {
                                    customActions = listOf(
                                        CustomAccessibilityAction("Move up") { move(i, i - 1); true },
                                        CustomAccessibilityAction("Move down") { move(i, i + 1); true },
                                    )
                                }
                                .padding(start = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text("${i + 1}", style = label(11.sp, th.muted), modifier = Modifier.width(26.dp))
                            Text(Cards.name(id, d).uppercase(), style = label(12.sp, if (hidden) th.muted else th.text), modifier = Modifier.weight(1f))
                            if (hidden && !resetAll) Text("hidden", style = body(11.sp, th.muted), modifier = Modifier.padding(end = 6.dp))
                            Icon(Icons.Default.DragHandle, "Drag ${Cards.name(id, d)}", tint = if (active) th.accent else th.muted,
                                modifier = Modifier.size(48.dp).padding(12.dp).pointerInput(id) {
                                    detectDragGestures(
                                        onDragStart = { dragging = id; offset = 0f },
                                        onDragEnd = { dragging = null; offset = 0f },
                                        onDragCancel = { dragging = null; offset = 0f },
                                    ) { change, delta ->
                                        change.consume()
                                        offset += delta.y
                                        // Swap with a neighbour once the row passes half of it.
                                        while (offset > rowPx / 2 && order.indexOf(id) < order.lastIndex) { val at = order.indexOf(id); move(at, at + 1); offset -= rowPx }
                                        while (offset < -rowPx / 2 && order.indexOf(id) > 0) { val at = order.indexOf(id); move(at, at - 1); offset += rowPx }
                                    }
                                })
                        }
                    }
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton({ order.clear(); order.addAll(Cards.defaults + d.liveTrackers.map { "tracker:${it.id}" }); resetAll = true }) { Text("Reset", color = th.muted) }
                Spacer(Modifier.weight(1f))
                TextButton(onDismiss) { Text("Cancel", color = th.muted) }
                AccentButton("Done") {
                    // Reset brings back the full default layout (also fixed mode, no hidden cards, no floating spots).
                    Repo.updatePrefs { p -> (if (resetAll) p.resetLayout() else p).copy(cardOrder = order.toList()) }
                    onDismiss()
                }
            }
        }
    }
}
