package app.planner.ui

import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.text.font.DeviceFontFamilyName
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import app.planner.data.Prefs
import app.planner.data.ThemeColors

data class ThemePreset(val id: String, val name: String, val colors: ThemeColors)

object Themes {
    val presets = listOf(
        ThemePreset("ember", "Ember", ThemeColors("#0B0B0C", "#1A1A1C", "#F5F2EE", "#FF5A1F")),
        ThemePreset("ocean", "Ocean", ThemeColors("#060B12", "#111A24", "#EAF2FA", "#2EA8FF")),
        ThemePreset("forest", "Forest", ThemeColors("#070C09", "#121A15", "#ECF4EE", "#3DDC84")),
        ThemePreset("violet", "Violet", ThemeColors("#0A0812", "#17132A", "#F0ECFA", "#8B5CF6")),
        ThemePreset("rose", "Rose", ThemeColors("#0F080B", "#1E1217", "#FAEEF2", "#FF4D8D")),
        ThemePreset("mono", "Mono", ThemeColors("#000000", "#141414", "#FFFFFF", "#E6E6E6")),
        ThemePreset("sand", "Sand", ThemeColors("#F3EDE4", "#FFFDF9", "#1E1A16", "#E8590C")),
        ThemePreset("paper", "Paper", ThemeColors("#F5F6F8", "#FFFFFF", "#111418", "#2563EB")),
    )
    fun colors(p: Prefs): ThemeColors =
        if (p.themeId == "custom" && p.custom != null) p.custom else presets.firstOrNull { it.id == p.themeId }?.colors ?: presets[0].colors
}

fun hex(s: String): Color {
    val h = s.trim().removePrefix("#")
    val v = h.toLongOrNull(16) ?: 0
    return if (h.length == 3) Color(((v shr 8 and 0xF) * 17).toInt(), ((v shr 4 and 0xF) * 17).toInt(), ((v and 0xF) * 17).toInt())
    else Color((v shr 16 and 0xFF).toInt(), (v shr 8 and 0xFF).toInt(), (v and 0xFF).toInt())
}

fun Color.toHex(): String = "#%02X%02X%02X".format((red * 255).toInt(), (green * 255).toInt(), (blue * 255).toInt())

data class Theme(
    val bg: Color, val surface: Color, val text: Color, val accent: Color, val glass: Float, val corner: Float,
) {
    val isLight get() = bg.luminance() > 0.5f
    val muted get() = text.copy(alpha = 0.55f)
    val faint get() = text.copy(alpha = 0.08f)
    val stroke get() = text.copy(alpha = if (isLight) 0.10f else 0.08f)
    val onAccent get() = if (accent.luminance() > 0.6f) Color.Black else Color.White
    val cardFill get() = surface.copy(alpha = (0.92f - glass * 3).coerceAtLeast(0.15f))

    companion object {
        fun from(p: Prefs): Theme {
            val c = Themes.colors(p)
            return Theme(hex(c.bg), hex(c.surface), hex(c.text), hex(c.accent), p.glass.toFloat(), p.corner.toFloat())
        }
    }
}

val LocalTheme = staticCompositionLocalOf { Theme.from(Prefs()) }

/** Condensed heavy headlines, mono labels — echoing the reference design. */
object Fonts {
    val display = FontFamily(Font(DeviceFontFamilyName("sans-serif-condensed"), FontWeight.Bold))
    val mono = FontFamily.Monospace
}
