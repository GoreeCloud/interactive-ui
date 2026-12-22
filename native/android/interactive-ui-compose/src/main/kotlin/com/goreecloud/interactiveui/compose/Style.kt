package com.goreecloud.interactiveui.compose

import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

/**
 * Colors Material 3 has no role for. Everything else comes from the host's
 * [MaterialTheme], such as GoreeCloud UI's `GoreeCloudExpressiveTheme`.
 */
@Immutable
public data class InterfaceColors(
    val success: Color,
    val warning: Color,
    val danger: Color,
) {
    public companion object {
        /** Success and warning marks in the text color; only danger has a role. */
        @Composable
        public fun fromMaterial(): InterfaceColors = InterfaceColors(
            success = MaterialTheme.colorScheme.onSurface,
            warning = MaterialTheme.colorScheme.onSurface,
            danger = MaterialTheme.colorScheme.error,
        )
    }
}

/** Text the renderer adds. Replace it to translate. */
@Immutable
public data class InterfaceText(
    val loading: String = "Loading…",
    val failed: String = "This part could not be loaded completely. It is shown for reading only.",
    val unavailable: (reason: String) -> String = { "Not available: $it" },
    val unsupported: (component: String) -> String = { "$it is not available here." },
    val refused: (reason: String) -> String = { "Not accepted: ${it.removePrefix("invalid value: ")}" },
    val notANumber: String = "Enter a number",
    val progress: (value: String, max: String) -> String = { value, max -> "$value of $max" },
    val showData: String = "Show data",
    val hideData: String = "Hide data",
    val showMore: (remaining: Int) -> String = { "Show more ($it left)" },
    val label: String = "Label",
    val value: String = "Value",
    val yes: String = "Yes",
    val no: String = "No",
    val info: String = "Information",
    val success: String = "Success",
    val warning: String = "Warning",
    val danger: String = "Problem",
    val confirmWrite: String = "This will make a change outside this interface.",
    val confirmDestructive: String = "This cannot be undone.",
    val confirmDetails: String = "Requested details",
    val confirm: String = "Confirm",
    val cancel: String = "Cancel",
)
