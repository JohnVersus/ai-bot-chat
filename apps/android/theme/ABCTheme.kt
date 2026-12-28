// AI Bot Chat design tokens for Jetpack Compose. Generated from design/tokens.json; keep in sync.
package chat.aibot.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/** Chat-specific colours that Material roles do not cover (bubbles, agent badges, verification). */
data class ABCColors(
    val bg: Color,
    val surface: Color,
    val surfaceSunken: Color,
    val border: Color,
    val text: Color,
    val textMuted: Color,
    val accent: Color,
    val onAccent: Color,
    val bubbleOutgoing: Color,
    val bubbleIncoming: Color,
    val agent: Color,
    val agentContainer: Color,
    val verified: Color,
    val warning: Color,
    val danger: Color,
)

val ABCLightColors = ABCColors(
    bg = Color(0xFFF7F6F3),
    surface = Color(0xFFFFFFFF),
    surfaceSunken = Color(0xFFEEECE7),
    border = Color(0xFFE1DED7),
    text = Color(0xFF1B1D1F),
    textMuted = Color(0xFF5F6368),
    accent = Color(0xFF0F6E6B),
    onAccent = Color(0xFFFFFFFF),
    bubbleOutgoing = Color(0xFFD8EEEB),
    bubbleIncoming = Color(0xFFFFFFFF),
    agent = Color(0xFF7A4E0D),
    agentContainer = Color(0xFFFBEFD9),
    verified = Color(0xFF1E7A46),
    warning = Color(0xFF8A5A00),
    danger = Color(0xFFB3261E),
)

val ABCDarkColors = ABCColors(
    bg = Color(0xFF111315),
    surface = Color(0xFF1A1D20),
    surfaceSunken = Color(0xFF0C0E10),
    border = Color(0xFF2C3136),
    text = Color(0xFFECEDEF),
    textMuted = Color(0xFFA3A8AE),
    accent = Color(0xFF5CC8C2),
    onAccent = Color(0xFF06201F),
    bubbleOutgoing = Color(0xFF1E3F3D),
    bubbleIncoming = Color(0xFF23272B),
    agent = Color(0xFFF0BE6A),
    agentContainer = Color(0xFF3A2E17),
    verified = Color(0xFF6FD39A),
    warning = Color(0xFFF0BE6A),
    danger = Color(0xFFFF8A80),
)

val LocalABCColors = staticCompositionLocalOf { ABCLightColors }

object ABCSpacing {
    val xxs = 2.dp
    val xs = 4.dp
    val sm = 8.dp
    val md = 12.dp
    val lg = 16.dp
    val xl = 24.dp
    val xxl = 32.dp
}

object ABCRadius {
    val sm = 6.dp
    val md = 10.dp
    val lg = 16.dp
    val bubble = 18.dp
    val pill = 999.dp
}

private val LightScheme = lightColorScheme(
    primary = ABCLightColors.accent,
    onPrimary = ABCLightColors.onAccent,
    background = ABCLightColors.bg,
    onBackground = ABCLightColors.text,
    surface = ABCLightColors.surface,
    onSurface = ABCLightColors.text,
    surfaceVariant = ABCLightColors.surfaceSunken,
    onSurfaceVariant = ABCLightColors.textMuted,
    outline = ABCLightColors.border,
    error = ABCLightColors.danger,
)

private val DarkScheme = darkColorScheme(
    primary = ABCDarkColors.accent,
    onPrimary = ABCDarkColors.onAccent,
    background = ABCDarkColors.bg,
    onBackground = ABCDarkColors.text,
    surface = ABCDarkColors.surface,
    onSurface = ABCDarkColors.text,
    surfaceVariant = ABCDarkColors.surfaceSunken,
    onSurfaceVariant = ABCDarkColors.textMuted,
    outline = ABCDarkColors.border,
    error = ABCDarkColors.danger,
)

/** Wrap every screen in this theme. Dynamic colour is intentionally off so chat identity stays consistent. */
@Composable
fun ABCTheme(darkTheme: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    val abc = if (darkTheme) ABCDarkColors else ABCLightColors
    CompositionLocalProvider(LocalABCColors provides abc) {
        MaterialTheme(
            colorScheme = if (darkTheme) DarkScheme else LightScheme,
            content = content,
        )
    }
}
