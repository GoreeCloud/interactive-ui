package com.goreecloud.interactiveui.compose

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.CollectionInfo
import androidx.compose.ui.semantics.CollectionItemInfo
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.collectionInfo
import androidx.compose.ui.semantics.collectionItemInfo
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.goreecloud.interactiveui.ViewNode
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/** Rows and points drawn before the user asks for more. */
private const val PAGE = 100

/** Shows the first [PAGE] of [total] things, and more on request. */
@Composable
private fun InterfaceScope.Paged(total: Int, content: @Composable (shown: Int) -> Unit) {
    var limit by remember { mutableIntStateOf(PAGE) }
    val shown = min(limit, total)
    content(shown)
    if (shown < total) {
        TextButton(onClick = { limit += PAGE }) { Text(text.showMore(total - shown)) }
    }
}

@Composable
private fun InterfaceScope.Figure(node: ViewNode, content: @Composable () -> Unit) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(show(node, "label"), fontWeight = FontWeight.SemiBold, style = MaterialTheme.typography.titleSmall)
        content()
    }
}

@Composable
internal fun InterfaceScope.Table(node: ViewNode) {
    Figure(node) {
        val reason = node.unavailable["rows"] ?: node.unavailable["columns"]
        if (reason != null) {
            Text(text.unavailable(reason), style = MaterialTheme.typography.bodyLarge)
        } else {
            val rows = (node.props["rows"] as? List<*>).orEmpty().map { it as? List<*> ?: listOf(it) }
            DataTable((node.props["columns"] as? List<*>).orEmpty(), rows)
        }
    }
}

@Composable
private fun InterfaceScope.DataTable(columns: List<Any?>, rows: List<List<Any?>>) {
    val width = max(columns.size, rows.maxOfOrNull { it.size } ?: 0)
    if (width == 0) return
    val shape = MaterialTheme.shapes.medium
    val scroll = rememberScrollState()
    Paged(rows.size) { shown ->
        Box(
            Modifier
                .fillMaxWidth()
                .clip(shape)
                .border(1.dp, MaterialTheme.colorScheme.outlineVariant, shape)
                .shadeHiddenSides(scroll, MaterialTheme.colorScheme.onSurface),
            // Otherwise a small table would stop before the end of its frame.
            propagateMinConstraints = true,
        ) {
            Grid(
                width,
                Modifier
                    .horizontalScroll(scroll)
                    .semantics { collectionInfo = CollectionInfo(shown + 1, width) },
            ) {
                for (column in 0 until width) {
                    Cell(columns.getOrNull(column), 0, column, header = true, rows.firstOrNull()?.getOrNull(column))
                }
                for (row in 0 until shown) {
                    for (column in 0 until width) Cell(rows[row].getOrNull(column), row + 1, column)
                }
            }
        }
    }
}

/** Shows that a table continues, which a cut between two columns would hide. */
@Composable
private fun Modifier.shadeHiddenSides(scroll: ScrollState, color: Color): Modifier {
    val leftToRight = LocalLayoutDirection.current == LayoutDirection.Ltr
    return drawWithContent {
        drawContent()
        val width = 24.dp.toPx()
        val shade = color.copy(alpha = 0.24f)
        if (if (leftToRight) scroll.canScrollBackward else scroll.canScrollForward) {
            drawRect(Brush.horizontalGradient(listOf(shade, Color.Transparent), 0f, width), size = Size(width, size.height))
        }
        if (if (leftToRight) scroll.canScrollForward else scroll.canScrollBackward) {
            val start = size.width - width
            drawRect(
                Brush.horizontalGradient(listOf(Color.Transparent, shade), start, size.width),
                Offset(start, 0f),
                Size(width, size.height),
            )
        }
    }
}

/** [sample] decides the alignment of a header: numbers line up at the end. */
@Composable
private fun InterfaceScope.Cell(
    value: Any?,
    row: Int,
    column: Int,
    header: Boolean = false,
    sample: Any? = value,
) {
    val background = if (header) MaterialTheme.colorScheme.surfaceContainerHigh else MaterialTheme.colorScheme.surface
    Column(
        Modifier.background(background).semantics(mergeDescendants = true) {
            collectionItemInfo = CollectionItemInfo(row, 1, column, 1)
            if (header) heading()
        },
        horizontalAlignment = if (sample is Number) Alignment.End else Alignment.Start,
    ) {
        if (!header) HorizontalDivider()
        Text(
            format(value),
            Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
            fontWeight = if (header) FontWeight.SemiBold else null,
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}

/** A table whose columns are as wide as their widest cell, within reason. */
@Composable
private fun Grid(columns: Int, modifier: Modifier, content: @Composable () -> Unit) {
    Layout(content, modifier) { cells, constraints ->
        val limit = 280.dp.roundToPx()
        val widths = IntArray(columns)
        cells.forEachIndexed { i, cell ->
            val wanted = cell.maxIntrinsicWidth(Constraints.Infinity).coerceAtMost(limit)
            widths[i % columns] = max(widths[i % columns], wanted)
        }
        // Fill the available width when the table is narrower than the screen.
        val spare = constraints.minWidth - widths.sum()
        if (spare > 0) for (i in widths.indices) widths[i] += spare / columns + if (i < spare % columns) 1 else 0
        val lines = cells.chunked(columns).map { line ->
            val height = line.withIndex().maxOf { (i, cell) -> cell.minIntrinsicHeight(widths[i]) }
            line.mapIndexed { i, cell -> cell.measure(Constraints.fixed(widths[i], height)) }
        }
        layout(widths.sum(), lines.sumOf { it.first().height }) {
            var y = 0
            for (line in lines) {
                var x = 0
                for (cell in line) {
                    cell.placeRelative(x, y)
                    x += cell.width
                }
                y += line.first().height
            }
        }
    }
}

private class Point(val label: String, val value: Double)

@Composable
internal fun InterfaceScope.Chart(node: ViewNode) {
    Figure(node) {
        val labels = node.props["labels"] as? List<*>
        val values = node.props["values"] as? List<*>
        val numbers = values?.map { (it as? Number)?.toDouble() }
        if (labels == null || numbers == null || null in numbers) {
            val reason = node.unavailable["values"] ?: node.unavailable["labels"]
            Text(
                if (reason != null) text.unavailable(reason) else format(values),
                style = MaterialTheme.typography.bodyLarge,
            )
            return@Figure
        }
        val points = numbers.mapIndexed { i, value -> Point(format(labels.getOrNull(i)), value!!) }
        val unit = show(node, "unit").let { if (it.isEmpty()) "" else " $it" }
        when {
            points.isEmpty() -> Unit
            node.props["kind"] == "line" -> Line(points, unit)
            else -> Bars(points, unit)
        }
    }
}

/** Bars below real text, so they stay readable at any width. */
@Composable
private fun InterfaceScope.Bars(points: List<Point>, unit: String) {
    val low = min(0.0, points.minOf { it.value })
    val span = (max(0.0, points.maxOf { it.value }) - low).takeIf { it > 0 } ?: 1.0
    val color = MaterialTheme.colorScheme.primary
    Paged(points.size) { shown ->
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            for (point in points.take(shown)) {
                Column(
                    Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(point.label, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                        Text(format(point.value) + unit, style = MaterialTheme.typography.bodyMedium)
                    }
                    Canvas(Modifier.fillMaxWidth().height(12.dp).clip(RoundedCornerShape(4.dp))) {
                        val from = ((min(0.0, point.value) - low) / span * size.width).toFloat()
                        val length = (abs(point.value) / span * size.width).toFloat().coerceAtLeast(1f)
                        drawRect(
                            color,
                            Offset(from, 0f),
                            Size(length, size.height),
                            alpha = if (point.value < 0) 0.6f else 1f,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun InterfaceScope.Line(points: List<Point>, unit: String) {
    val low = points.minOf { it.value }
    val high = points.maxOf { it.value }
    val span = (high - low).takeIf { it > 0 } ?: 1.0
    val color = MaterialTheme.colorScheme.primary
    var showData by remember { mutableStateOf(false) }

    // The picture is for the eye. "Show data" gives everyone the values.
    Column(Modifier.clearAndSetSemantics {}, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        AxisText(format(high) + unit)
        Canvas(Modifier.fillMaxWidth().height(160.dp)) {
            val stroke = 2.5.dp.toPx()
            fun y(value: Double) =
                (size.height - stroke - (value - low) / span * (size.height - 2 * stroke)).toFloat()
            val path = Path()
            points.forEachIndexed { i, point ->
                val x = if (points.size > 1) size.width * i / (points.size - 1) else 0f
                if (i == 0) path.moveTo(x, y(point.value)) else path.lineTo(x, y(point.value))
            }
            if (points.size == 1) path.lineTo(size.width, y(low))
            drawPath(path, color, style = Stroke(stroke, cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
        if (high > low) AxisText(format(low) + unit)
        HorizontalDivider()
        Row {
            Box(Modifier.weight(1f)) { AxisText(points.first().label) }
            if (points.size > 1) AxisText(points.last().label)
        }
    }
    TextButton(onClick = { showData = !showData }) { Text(if (showData) text.hideData else text.showData) }
    if (showData) DataTable(listOf(text.label, text.value), points.map { listOf(it.label, it.value) })
}

@Composable
private fun AxisText(value: String) {
    Text(value, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
}
