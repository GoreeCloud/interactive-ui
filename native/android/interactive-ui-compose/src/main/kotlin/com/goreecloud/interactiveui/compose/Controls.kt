package com.goreecloud.interactiveui.compose

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenu
import androidx.compose.material3.ExposedDropdownMenuAnchorType
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.goreecloud.interactiveui.ValueType
import com.goreecloud.interactiveui.ViewNode
import kotlin.math.abs
import kotlin.math.roundToLong

private fun ViewNode.number(name: String): Double? = (props[name] as? Number)?.toDouble()

@Composable
private fun ErrorText(error: String?) {
    if (error != null) {
        Text(
            error,
            Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            color = MaterialTheme.colorScheme.error,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

@Composable
private fun InterfaceScope.Field(
    node: ViewNode,
    shown: String,
    error: String?,
    keyboard: KeyboardType,
    modifier: Modifier = Modifier,
    onChange: (String) -> Unit,
) {
    val unit = show(node, "unit")
    val placeholder = show(node, "placeholder")
    OutlinedTextField(
        value = shown,
        onValueChange = onChange,
        modifier = modifier.fillMaxWidth().semantics { if (error != null) error(error) },
        enabled = node.enabled,
        singleLine = true,
        isError = error != null,
        label = { Text(show(node, "label")) },
        placeholder = if (placeholder.isEmpty()) null else ({ Text(placeholder) }),
        suffix = if (unit.isEmpty()) null else ({ Text(unit) }),
        supportingText = if (error == null) null else ({ Text(error) }),
        keyboardOptions = KeyboardOptions(keyboardType = keyboard),
    )
}

@Composable
internal fun InterfaceScope.TextInput(node: ViewNode) {
    val accepted = node.value as? String ?: ""
    var draft by remember { mutableStateOf(accepted) }
    var error by remember { mutableStateOf<String?>(null) }
    // An action can change the text, for example by clearing it.
    var last by remember { mutableStateOf(accepted) }
    if (accepted != last) {
        last = accepted
        draft = accepted
        error = null
    }
    Field(node, draft, error, KeyboardType.Text) { typed ->
        draft = typed
        error = input(node, typed)
        if (error == null) last = typed
    }
}

@Composable
internal fun InterfaceScope.NumberInput(node: ViewNode) {
    // What is being typed, while it differs from the accepted value: "", "-"
    // and "1." are steps on the way to a number and must not be overwritten.
    var draft by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val whole = node.valueType == ValueType.Integer
    // Numeric keyboards often have no minus sign.
    val signed = (node.number("min") ?: -1.0) < 0
    val keyboard = when {
        signed -> KeyboardType.Text
        whole -> KeyboardType.Number
        else -> KeyboardType.Decimal
    }
    val accepted = node.value?.toString()?.removeSuffix(".0").orEmpty()
    Field(
        node,
        draft ?: accepted,
        error,
        keyboard,
        Modifier.onFocusChanged {
            // Leaving the field shows the value that is actually in use.
            if (!it.isFocused) {
                draft = null
                error = null
            }
        },
    ) { typed ->
        draft = typed
        val number = parseNumber(typed, whole)
        error = if (number == null) text.notANumber else input(node, number)
    }
}

/** Accepts a decimal comma, because many keyboards offer only that. */
internal fun parseNumber(text: String, whole: Boolean): Any? {
    val plain = text.trim().let { if ('.' in it) it else it.replace(',', '.') }
    if (!plain.matches(Regex("[-+]?([0-9]+\\.?[0-9]*|\\.[0-9]+)"))) return null
    return (if (whole) plain.toLongOrNull() else null) ?: plain.toDoubleOrNull()
}

/** The nearest value a slider with this range and step can take. */
internal fun snap(position: Double, min: Double, max: Double, step: Double?): Double {
    if (step == null || step <= 0) return position.coerceIn(min, max)
    val snapped = min + ((position - min) / step).roundToLong() * step
    // Removes noise such as 0.30000000000000004.
    val tidy = (snapped * 1e9).let { if (abs(it) < 9e15) it.roundToLong() / 1e9 else snapped }
    return if (tidy > max) (tidy - step).coerceAtLeast(min) else tidy.coerceAtLeast(min)
}

// The newer Slider keeps its own position. Here the core decides the value.
@Suppress("DEPRECATION")
@Composable
internal fun InterfaceScope.SliderInput(node: ViewNode) {
    var error by remember { mutableStateOf<String?>(null) }
    val whole = node.valueType == ValueType.Integer
    val min = node.number("min")
    val max = node.number("max")
    val step = node.number("step") ?: if (whole) 1.0 else null
    val label = show(node, "label")
    val unit = show(node, "unit")
    val value = (node.value as? Number)?.toDouble() ?: 0.0
    val shown = format(node.value) + if (unit.isEmpty()) "" else " $unit"
    val usable = min != null && max != null && min < max
    Column(Modifier.fillMaxWidth()) {
        // The slider itself carries the label and value for screen readers.
        Row(Modifier.clearAndSetSemantics {}, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
            Text(shown, fontWeight = FontWeight.SemiBold, style = MaterialTheme.typography.bodyLarge)
        }
        if (usable) {
            Slider(
                value = value.toFloat().coerceIn(min.toFloat(), max.toFloat()),
                onValueChange = { position ->
                    val next = snap(position.toDouble(), min, max, step)
                    if (next != value) error = input(node, if (whole) next.roundToLong() else next)
                },
                modifier = Modifier.semantics {
                    contentDescription = label
                    stateDescription = shown
                },
                enabled = node.enabled,
                valueRange = min.toFloat()..max.toFloat(),
            )
        } else {
            val reason = node.unavailable["min"] ?: node.unavailable["max"]
            if (reason != null) Text(text.unavailable(reason), style = MaterialTheme.typography.bodyMedium)
        }
        ErrorText(error)
    }
}

@Composable
internal fun InterfaceScope.SwitchInput(node: ViewNode) {
    val on = node.value == true
    Row(
        Modifier
            .toggleable(value = on, enabled = node.enabled, role = Role.Switch) { input(node, it) }
            .defaultMinSize(minHeight = 48.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Switch(checked = on, onCheckedChange = null, enabled = node.enabled)
        Text(show(node, "label"), style = MaterialTheme.typography.bodyLarge)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun InterfaceScope.Select(node: ViewNode) {
    var open by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val options = (node.props["options"] as? List<*>).orEmpty().filterNotNull()
    ExposedDropdownMenuBox(expanded = open, onExpandedChange = { open = it && node.enabled }) {
        OutlinedTextField(
            value = format(node.value),
            onValueChange = {},
            modifier = Modifier
                .fillMaxWidth()
                .menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable, node.enabled),
            enabled = node.enabled,
            readOnly = true,
            singleLine = true,
            isError = error != null,
            label = { Text(show(node, "label")) },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(open) },
            supportingText = error?.let { { Text(it) } },
        )
        ExposedDropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            options.forEach { option ->
                DropdownMenuItem(
                    text = { Text(format(option)) },
                    onClick = {
                        open = false
                        error = input(node, option)
                    },
                )
            }
        }
    }
}

@Composable
internal fun InterfaceScope.ActionButton(node: ViewNode) {
    var error by remember { mutableStateOf<String?>(null) }
    val focus = LocalFocusManager.current
    val input = LocalInputModeManager.current
    val press = {
        // Puts the keyboard away, which would cover what happens next. Someone
        // using a real keyboard keeps their place.
        if (input.inputMode == InputMode.Touch) focus.clearFocus()
        error = press(node)
    }
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        when (node.props["tone"]) {
            "neutral" -> OutlinedButton(press, enabled = node.enabled) { Text(show(node, "label")) }
            "danger" -> Button(
                press,
                enabled = node.enabled,
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.error,
                    contentColor = MaterialTheme.colorScheme.onError,
                ),
            ) { Text(show(node, "label")) }
            else -> Button(press, enabled = node.enabled) { Text(show(node, "label")) }
        }
        ErrorText(error)
    }
}
