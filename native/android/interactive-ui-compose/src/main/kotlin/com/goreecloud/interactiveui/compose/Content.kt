package com.goreecloud.interactiveui.compose

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.goreecloud.interactiveui.ViewNode
import kotlin.math.abs
import kotlin.math.floor

internal val Gap = 16.dp

/** Draw a component of the standard set. */
@Composable
internal fun InterfaceScope.Standard(node: ViewNode, first: Boolean) {
    when (node.component) {
        "Text" -> Text(show(node, "text"), style = MaterialTheme.typography.bodyLarge)
        "Heading" -> Heading(node)
        "Row" -> AdaptiveRow(node.children)
        "Column" -> Stack { Children(node.children) }
        "Section" -> Section(node, first)
        "Metric" -> Metric(node)
        "Progress" -> Progress(node)
        "Status" -> StatusBadge(node)
        "Warning" -> Warning(node)
        "TextInput" -> TextInput(node)
        "NumberInput" -> NumberInput(node)
        "Slider" -> SliderInput(node)
        "Switch" -> SwitchInput(node)
        "Select" -> Select(node)
        "Button" -> ActionButton(node)
        "Table" -> Table(node)
        "Chart" -> Chart(node)
        "Unsupported" -> Unsupported(node)
        else -> Children(node.children)
    }
}

@Composable
internal fun Stack(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Gap)) { content() }
}

@Composable
private fun InterfaceScope.Heading(node: ViewNode) {
    val style = when (node.props["level"] as? Long ?: 1L) {
        in Long.MIN_VALUE..1L -> MaterialTheme.typography.headlineSmall
        2L -> MaterialTheme.typography.titleLarge
        else -> MaterialTheme.typography.titleMedium
    }
    Text(show(node, "text"), Modifier.semantics { heading() }, style = style)
}

/** Components that keep their own width and sit beside each other. */
private val COMPACT = setOf("Button", "Switch", "Status")

/**
 * Places components side by side where there is room for them, and below each
 * other where there is not.
 */
@Composable
private fun InterfaceScope.AdaptiveRow(nodes: List<ViewNode>) {
    // Conditions decide what to show but are not something to place.
    val flat = nodes.flatMap { if (it.component == "When" || it.component == "Else") it.children else listOf(it) }
    if (flat.all { it.component in COMPACT }) {
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(Gap),
            verticalArrangement = Arrangement.spacedBy(Gap / 2),
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            flat.forEach { Child(it, first = true) }
        }
        return
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val columns = ((maxWidth + Gap) / (200.dp + Gap)).toInt().coerceIn(1, flat.size)
        Stack {
            flat.chunked(columns).forEach { line ->
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(Gap),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    line.forEach { Box(Modifier.weight(1f)) { Child(it, first = true) } }
                    repeat(columns - line.size) { Box(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun InterfaceScope.Section(node: ViewNode, first: Boolean) {
    Stack {
        if (!first) HorizontalDivider()
        Text(
            show(node, "title"),
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
        Children(node.children)
    }
}

private enum class Tone(val symbol: String) {
    Info("i"), Success("✓"), Warning("!"), Danger("✕")
}

private fun toneOf(node: ViewNode): Tone? = when (node.props["tone"]) {
    "info" -> Tone.Info
    "success" -> Tone.Success
    "warning" -> Tone.Warning
    "danger" -> Tone.Danger
    else -> null
}

/** A shape and a spoken word, so that color is never the only signal. */
@Composable
private fun InterfaceScope.ToneMark(tone: Tone) {
    val (color, word) = when (tone) {
        Tone.Info -> MaterialTheme.colorScheme.onSurface to text.info
        Tone.Success -> colors.success to text.success
        Tone.Warning -> colors.warning to text.warning
        Tone.Danger -> colors.danger to text.danger
    }
    Box(
        Modifier
            // Grows with the text inside it.
            .size(with(LocalDensity.current) { 20.sp.toDp() })
            .border(BorderStroke(1.5.dp, color), CircleShape)
            .clearAndSetSemantics { contentDescription = word },
        contentAlignment = Alignment.Center,
    ) {
        Text(
            tone.symbol,
            color = color,
            fontWeight = FontWeight.Bold,
            style = MaterialTheme.typography.labelSmall,
        )
    }
}

@Composable
private fun InterfaceScope.Metric(node: ViewNode) {
    val missing = "value" in node.unavailable
    Column(
        Modifier.semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(
            show(node, "label"),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            style = MaterialTheme.typography.bodyMedium,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            toneOf(node)?.let { ToneMark(it) }
            Text(
                show(node, "value"),
                Modifier.weight(1f, fill = false).alignByBaseline(),
                color = if (missing) MaterialTheme.colorScheme.onSurfaceVariant else Color.Unspecified,
                fontWeight = if (missing) null else FontWeight.SemiBold,
                style = MaterialTheme.typography.run { if (missing) bodyLarge else headlineSmall },
            )
            val unit = show(node, "unit")
            if (!missing && unit.isNotEmpty()) {
                Text(
                    unit,
                    Modifier.alignByBaseline(),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.bodyLarge,
                )
            }
        }
    }
}

/**
 * A bar is approximate, so its amount needs few decimals. Rounds down, because
 * 99.96 of 100 is not complete.
 */
internal fun shorten(value: Double, max: Double): Double =
    if (max < 10 || abs(value) > 1e12) value else floor(value * 10 + 1e-6) / 10

@Composable
private fun InterfaceScope.Progress(node: ViewNode) {
    val value = (node.props["value"] as? Number)?.toDouble()
    val max = (node.props["max"] as? Number)?.toDouble()
    val usable = value != null && max != null && max > 0
    val amount = when {
        usable -> text.progress(format(shorten(value, max)), format(max))
        value == null -> show(node, "value")
        else -> show(node, "max")
    }
    val label = show(node, "label")
    Column(
        Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            toneOf(node)?.let { ToneMark(it) }
            Text(label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
            // Read out once, as the state of the bar.
            Text(amount, Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.bodyLarge)
        }
        if (usable) {
            LinearProgressIndicator(
                progress = { (value / max).coerceIn(0.0, 1.0).toFloat() },
                modifier = Modifier.fillMaxWidth().semantics { stateDescription = amount },
            )
        }
    }
}

@Composable
private fun InterfaceScope.StatusBadge(node: ViewNode) {
    Surface(
        Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
        shape = CircleShape,
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
    ) {
        Row(
            Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            toneOf(node)?.let { ToneMark(it) }
            Text(show(node, "text"), style = MaterialTheme.typography.labelLarge)
        }
    }
}

@Composable
private fun InterfaceScope.Warning(node: ViewNode) {
    Surface(
        Modifier.fillMaxWidth().semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Assertive },
        shape = MaterialTheme.shapes.medium,
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
    ) {
        Row(
            Modifier.padding(16.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ToneMark(Tone.Warning)
            Text(show(node, "text"), style = MaterialTheme.typography.bodyLarge)
        }
    }
}

@Composable
private fun InterfaceScope.Unsupported(node: ViewNode) {
    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
        Box(Modifier.width(3.dp).fillMaxHeight().background(MaterialTheme.colorScheme.outlineVariant))
        Column(Modifier.padding(start = 16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            val original = show(node, "text")
            if (original.isNotEmpty()) Text(original, style = MaterialTheme.typography.bodyLarge)
            Text(
                text.unsupported(show(node, "component")),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
    // Outside the bar, whose height needs measurements that rows cannot give.
    if (node.children.isNotEmpty()) Stack(Modifier.padding(start = 19.dp)) { Children(node.children) }
}
