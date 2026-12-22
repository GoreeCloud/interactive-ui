package com.goreecloud.interactiveui.compose

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.goreecloud.interactiveui.ActionRequest
import com.goreecloud.interactiveui.InteractiveUiException
import com.goreecloud.interactiveui.Interface
import com.goreecloud.interactiveui.Outcome
import com.goreecloud.interactiveui.Snapshot
import com.goreecloud.interactiveui.Status
import com.goreecloud.interactiveui.ViewNode
import java.text.NumberFormat

/** Draws one component. Use the [InterfaceScope] for input and values. */
public typealias NodeContent = @Composable InterfaceScope.(node: ViewNode) -> Unit

/** What a component needs besides its own node. */
@Stable
public class InterfaceScope internal constructor(
    private val ui: Interface,
    private val onRequest: (ActionRequest) -> Unit,
    public val colors: InterfaceColors,
    public val text: InterfaceText,
    private val numbers: NumberFormat,
    private val components: Map<String, NodeContent>,
) {
    /** Pass on a value the user entered. Returns why it was refused, if it was. */
    public fun input(node: ViewNode, value: Any): String? = send { ui.input(node.id, value) }

    /** Pass on that the user pressed a button. Returns why it was refused. */
    public fun press(node: ViewNode): String? = send { ui.press(node.id) }

    private fun send(event: () -> Outcome): String? {
        val outcome = try {
            event()
        } catch (e: InteractiveUiException) {
            return text.refused(e.message.orEmpty())
        }
        outcome.requests.forEach(onRequest)
        return null
    }

    /** Display a value the way the user's language expects. */
    public fun format(value: Any?): String = when (value) {
        null -> ""
        is Boolean -> if (value) text.yes else text.no
        is Number -> numbers.format(value)
        is List<*> -> value.joinToString { format(it) }
        else -> value.toString()
    }

    /** A property as text, or the reason it has none. */
    public fun show(node: ViewNode, name: String): String =
        node.unavailable[name]?.let(text.unavailable) ?: format(node.props[name])

    /** Draw components one below the other. */
    @Composable
    public fun Children(nodes: List<ViewNode>) {
        nodes.forEachIndexed { i, node -> Child(node, first = i == 0) }
    }

    @Composable
    internal fun Child(node: ViewNode, first: Boolean) {
        // The id keeps what is being typed with its own input.
        key(node.id) {
            val own = components[node.component]
            if (own != null) own(node) else Standard(node, first)
        }
    }
}

/**
 * Draws an interface and passes on what the user does.
 *
 * Put it inside the host's theme. It takes its full width and its own height,
 * so the host decides about scrolling.
 *
 * @param onRequest receives actions outside the interface. Pass them to an
 *   `ActionHost`. Without it they are ignored.
 * @param components replaces or adds how components are drawn.
 */
@Composable
public fun InterfaceView(
    ui: Interface,
    modifier: Modifier = Modifier,
    onRequest: (ActionRequest) -> Unit = {},
    colors: InterfaceColors = InterfaceColors.fromMaterial(),
    text: InterfaceText = remember { InterfaceText() },
    components: Map<String, NodeContent> = emptyMap(),
) {
    val snapshot = rememberSnapshot(ui)
    val currentOnRequest by rememberUpdatedState(onRequest)
    val locale = LocalConfiguration.current.locales[0]
    val scope = remember(ui, colors, text, components, locale) {
        val numbers = NumberFormat.getInstance(locale).apply { maximumFractionDigits = 6 }
        InterfaceScope(ui, { currentOnRequest(it) }, colors, text, numbers, components)
    }
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        scope.Children(snapshot.view)
        when (snapshot.status) {
            Status.Loading -> Note(text.loading)
            Status.Failed -> Note(text.failed, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            Status.Ready -> Unit
        }
    }
}

@Composable
private fun Note(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        modifier,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        style = MaterialTheme.typography.bodyMedium,
    )
}

@Composable
private fun rememberSnapshot(ui: Interface): Snapshot {
    var snapshot by remember(ui) { mutableStateOf(ui.snapshot()) }
    DisposableEffect(ui) {
        // Compose state may be written from any thread, so may the interface.
        val subscription = ui.subscribe { snapshot = ui.snapshot() }
        snapshot = ui.snapshot()
        onDispose { subscription.close() }
    }
    return snapshot
}
