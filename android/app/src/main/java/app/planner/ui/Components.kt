package app.planner.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable fun t() = LocalTheme.current

@Composable
fun Card(
    title: String, icon: ImageVector?, modifier: Modifier = Modifier, hero: Boolean = false,
    trailing: (@Composable () -> Unit)? = null, content: @Composable ColumnScope.() -> Unit,
) {
    val th = t()
    val shape = RoundedCornerShape(th.corner.dp)
    Column(
        modifier
            .fillMaxWidth()
            .clip(shape)
            .background(th.cardFill)
            .then(if (hero) Modifier.background(Brush.linearGradient(listOf(th.accent.copy(alpha = 0.55f), th.accent.copy(alpha = 0.12f), Color.Transparent))) else Modifier)
            .border(1.dp, if (hero) th.accent.copy(alpha = 0.35f) else th.stroke, shape)
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        if (title.isNotEmpty()) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                if (icon != null) IconBadge(icon)
                Text(title.uppercase(), style = label(11.sp, th.text.copy(alpha = 0.85f)), modifier = Modifier.weight(1f), maxLines = 1)
                trailing?.invoke()
            }
        }
        content()
    }
}

fun label(size: TextUnit = 11.sp, color: Color) = TextStyle(fontFamily = FontFamily.Monospace, fontWeight = FontWeight.SemiBold, fontSize = size, letterSpacing = 1.4.sp, color = color)
fun body(size: TextUnit = 14.sp, color: Color, weight: FontWeight = FontWeight.Medium) = TextStyle(fontSize = size, fontWeight = weight, color = color)
fun display(size: TextUnit, color: Color) = TextStyle(fontFamily = Fonts.display, fontWeight = FontWeight.Bold, fontSize = size, color = color, lineHeight = size)

@Composable fun Trailing(text: String) = Text(text, style = label(10.sp, t().muted))

@Composable
fun IconBadge(icon: ImageVector) {
    val th = t()
    Box(
        Modifier.size(26.dp).clip(RoundedCornerShape(7.dp)).background(th.accent.copy(alpha = 0.16f))
            .border(1.dp, th.accent.copy(alpha = 0.25f), RoundedCornerShape(7.dp)),
        contentAlignment = Alignment.Center,
    ) { Icon(icon, null, tint = th.accent, modifier = Modifier.size(14.dp)) }
}

@Composable
fun Ring(progress: Float, modifier: Modifier = Modifier, width: Dp = 8.dp) {
    val th = t()
    val p by animateFloatAsState(progress.coerceIn(0f, 1f), label = "ring")
    Canvas(modifier) {
        val sw = width.toPx()
        val inset = sw / 2
        val sz = androidx.compose.ui.geometry.Size(size.width - sw, size.height - sw)
        drawArc(th.faint, 0f, 360f, false, Offset(inset, inset), sz, style = Stroke(sw))
        drawArc(th.accent, -90f, 360f * maxOf(0.001f, p), false, Offset(inset, inset), sz, style = Stroke(sw, cap = StrokeCap.Round))
    }
}

@Composable
fun CheckCircle(done: Boolean, size: Dp = 22.dp, enabled: Boolean = true, onClick: () -> Unit) {
    val th = t()
    Box(
        Modifier.size(size + 10.dp).clip(CircleShape).clickable(enabled = enabled, onClick = onClick)
            .semantics { contentDescription = if (done) "Mark not done" else "Mark done" },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier.size(size).clip(CircleShape).background(if (done) th.accent else Color.Transparent)
                .border(1.5.dp, if (done) th.accent else th.text.copy(alpha = 0.35f), CircleShape),
            contentAlignment = Alignment.Center,
        ) { if (done) Icon(Icons.Default.Check, null, tint = th.onAccent, modifier = Modifier.size(size * 0.6f)) }
    }
}

@Composable
fun RoundIconButton(icon: ImageVector, desc: String, filled: Boolean = false, size: Dp = 36.dp, onClick: () -> Unit) {
    val th = t()
    Box(
        Modifier.size(size).clip(CircleShape).background(if (filled) th.accent else th.faint)
            .border(1.dp, if (filled) Color.Transparent else th.stroke, CircleShape)
            .clickable(onClick = onClick).semantics { contentDescription = desc },
        contentAlignment = Alignment.Center,
    ) { Icon(icon, null, tint = if (filled) th.onAccent else th.text, modifier = Modifier.size(size * 0.45f)) }
}

@Composable
fun AccentButton(text: String, modifier: Modifier = Modifier, filled: Boolean = true, enabled: Boolean = true, icon: ImageVector? = null, onClick: () -> Unit) {
    val th = t()
    Row(
        modifier.clip(CircleShape).background(if (filled) th.accent.copy(alpha = if (enabled) 1f else 0.4f) else th.faint)
            .border(1.dp, if (filled) Color.Transparent else th.stroke, CircleShape)
            .clickable(enabled = enabled, onClick = onClick).padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(text, style = body(13.sp, if (filled) th.onAccent else th.text, FontWeight.SemiBold))
        if (icon != null) Icon(icon, null, tint = if (filled) th.onAccent else th.text, modifier = Modifier.size(16.dp))
    }
}

@Composable
fun WideButton(text: String, modifier: Modifier = Modifier, filled: Boolean = false, onClick: () -> Unit) {
    val th = t()
    Box(
        modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(if (filled) th.accent else th.faint)
            .border(1.dp, if (filled) Color.Transparent else th.stroke, RoundedCornerShape(12.dp))
            .clickable(onClick = onClick).padding(vertical = 11.dp),
        contentAlignment = Alignment.Center,
    ) { Text(text, style = body(14.sp, if (filled) th.onAccent else th.text, FontWeight.Bold)) }
}

@Composable
fun Chip(text: String, onClick: (() -> Unit)? = null) {
    val th = t()
    Text(
        text, maxLines = 1, style = body(12.sp, th.muted),
        modifier = Modifier.clip(CircleShape).background(th.faint).border(1.dp, th.stroke, CircleShape)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 11.dp, vertical = 6.dp),
    )
}

/** Single-line input; submits on IME Done and clears. */
@Composable
fun EntryField(placeholder: String, modifier: Modifier = Modifier, onSubmit: (String) -> Unit) {
    val th = t()
    var text by remember { mutableStateOf("") }
    fun submit() { val v = text.trim(); if (v.isNotEmpty()) { onSubmit(v); text = "" } }
    BasicTextField(
        value = text, onValueChange = { text = it }, singleLine = true,
        textStyle = body(14.sp, th.text), cursorBrush = SolidColor(th.accent),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { submit() }),
        modifier = modifier.fillMaxWidth(),
        decorationBox = { inner ->
            Row(
                Modifier.clip(RoundedCornerShape(10.dp)).background(th.faint).border(1.dp, th.stroke, RoundedCornerShape(10.dp))
                    .padding(start = 12.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.weight(1f).padding(vertical = 5.dp)) {
                    if (text.isEmpty()) Text(placeholder, style = body(14.sp, th.muted.copy(alpha = 0.8f)), maxLines = 1)
                    inner()
                }
                if (text.isNotBlank()) {
                    Text("Add", style = body(12.sp, th.accent, FontWeight.Bold), modifier = Modifier.clip(CircleShape).clickable { submit() }.padding(8.dp))
                }
            }
        },
    )
}

/** Text bound to a model value; pushes every edit (the repo debounces saving). */
@Composable
fun InlineField(
    value: String, placeholder: String, style: TextStyle, modifier: Modifier = Modifier,
    singleLine: Boolean = true, strike: Boolean = false, onChange: (String) -> Unit,
) {
    val th = t()
    var text by remember(value) { mutableStateOf(value) }
    BasicTextField(
        value = text, onValueChange = { text = it; onChange(it) }, singleLine = singleLine,
        textStyle = style.copy(textDecoration = if (strike) TextDecoration.LineThrough else null),
        cursorBrush = SolidColor(th.accent), modifier = modifier,
        decorationBox = { inner ->
            Box {
                if (text.isEmpty()) Text(placeholder, style = style.copy(color = th.muted.copy(alpha = 0.7f)), maxLines = if (singleLine) 1 else 3)
                inner()
            }
        },
    )
}

@Composable
fun Bar(progress: Float, modifier: Modifier = Modifier, height: Dp = 5.dp) {
    val th = t()
    val p by animateFloatAsState(progress.coerceIn(0f, 1f), label = "bar")
    Box(modifier.fillMaxWidth().height(height).clip(CircleShape).background(th.text.copy(alpha = 0.12f))) {
        Box(Modifier.fillMaxWidth(maxOf(p, 0.01f)).fillMaxHeight().clip(CircleShape)
            .background(Brush.horizontalGradient(listOf(th.accent.copy(alpha = 0.7f), th.accent))))
    }
}

@Composable
fun DotStrip(states: List<Boolean?>, highlight: Int?) {
    val th = t()
    Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        states.forEachIndexed { i, s ->
            Box(
                Modifier.size(10.dp).border(1.5.dp, if (i == highlight) th.accent else Color.Transparent, CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                Box(Modifier.size(6.dp).clip(CircleShape).background(
                    when (s) { true -> th.accent; null -> th.faint.copy(alpha = 0.04f); false -> th.text.copy(alpha = 0.18f) }
                ))
            }
        }
    }
}

@Composable
fun BigNumber(value: String, unit: String = "", size: TextUnit = 46.sp) {
    val th = t()
    Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
        Text(value, style = display(size, th.text))
        if (unit.isNotEmpty()) Text(unit, style = label(13.sp, th.muted), modifier = Modifier.padding(bottom = 6.dp))
    }
}

@Composable
fun SectionLabel(text: String) = Text(text.uppercase(), style = label(9.sp, t().muted))

