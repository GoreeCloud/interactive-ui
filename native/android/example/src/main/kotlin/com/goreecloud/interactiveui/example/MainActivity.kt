package com.goreecloud.interactiveui.example

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.goreecloud.interactiveui.ActionDefinition
import com.goreecloud.interactiveui.ActionHost
import com.goreecloud.interactiveui.ActionResult
import com.goreecloud.interactiveui.Effect
import com.goreecloud.interactiveui.Execution
import com.goreecloud.interactiveui.Grant
import com.goreecloud.interactiveui.InteractiveUi
import com.goreecloud.interactiveui.ParamDefinition
import com.goreecloud.interactiveui.ValueType
import com.goreecloud.interactiveui.compose.ConfirmationDialog
import com.goreecloud.interactiveui.compose.InterfaceColors
import com.goreecloud.interactiveui.compose.InterfaceView
import com.goreecloud.interactiveui.compose.rememberConfirmation
import com.goreecloud.ui.material3.GoreeCloudExpressiveTheme
import com.goreecloud.ui.material3.GoreeCloudTheme
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { ExampleApp() }
    }
}

private val SAMPLES = mapOf(
    "memory-calculator" to "Memory calculator",
    "what-if" to "Savings plan",
    "trend" to "Balance over time",
    "external-action" to "Service controls",
    "unsupported" to "Flawed interface",
)

/** The only sample that asks for something outside itself. */
private const val WITH_ACTIONS = "external-action"

/** An ordinary app that shows interfaces without AI, an account or a server. */
@Composable
fun ExampleApp(initial: String = "memory-calculator", dark: Boolean = isSystemInDarkTheme()) {
    GoreeCloudExpressiveTheme(customAccent = Color(0xFF4338B0), darkTheme = dark) {
        val iui = remember { InteractiveUi() }
        DisposableEffect(iui) { onDispose { iui.close() } }
        var sample by remember { mutableStateOf(initial) }
        var streams by remember { mutableIntStateOf(0) }
        var allowed by remember { mutableStateOf(true) }
        Surface(Modifier.fillMaxSize()) {
            Column(
                Modifier
                    .safeDrawingPadding()
                    .verticalScroll(rememberScrollState())
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Column(Modifier.widthIn(max = 720.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                    Text(
                        "InteractiveUI example",
                        Modifier.semantics { heading() },
                        style = MaterialTheme.typography.headlineMedium,
                    )
                    FlowRow(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        for ((id, name) in SAMPLES) {
                            FilterChip(
                                selected = id == sample,
                                onClick = {
                                    sample = id
                                    streams = 0
                                },
                                label = { Text(name) },
                            )
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        TextButton(onClick = { streams++ }) { Text("Stream it") }
                        if (sample == WITH_ACTIONS) {
                            TextButton(onClick = { allowed = !allowed }) {
                                Text(if (allowed) "Forbid restarts" else "Allow restarts")
                            }
                        }
                    }
                    HorizontalDivider()
                    key(sample, streams) { Sample(iui, sample, stream = streams > 0, allowed) }
                }
            }
        }
    }
}

@Composable
private fun Sample(iui: InteractiveUi, name: String, stream: Boolean, allowed: Boolean) {
    val assets = LocalContext.current.assets
    val source = remember { assets.open("$name.iui").use { it.readBytes().decodeToString() } }
    val ui = remember {
        iui.open().apply {
            if (!stream) {
                push(source)
                end()
            }
        }
    }
    LaunchedEffect(ui) {
        if (stream) {
            // Deliver text the way a model would, a few characters at a time.
            for (piece in source.chunked(6)) {
                ui.push(piece)
                delay(12)
            }
            ui.end()
        }
    }

    val confirmation = rememberConfirmation()
    val log = remember { mutableStateListOf<String>() }
    val broker = remember {
        iui.createBroker().apply {
            register(
                ActionDefinition(
                    "service.restart",
                    "Restart a service",
                    Effect.Write,
                    mapOf(
                        "service" to ParamDefinition(ValueType.String),
                        "reason" to ParamDefinition(ValueType.String),
                        "attempt" to ParamDefinition(ValueType.Integer),
                    ),
                ),
            )
        }
    }
    // This example has no services, so the effect is simulated.
    val host = remember { ActionHost(broker, confirmation::confirm) { delay(50) } }
    LaunchedEffect(allowed) {
        if (allowed) {
            broker.grant(Grant(ui.id, "service.restart", System.currentTimeMillis() + 3_600_000))
        } else {
            broker.revoke(ui.id, "service.restart")
        }
    }
    val tasks = rememberCoroutineScope()

    InterfaceView(
        ui,
        onRequest = { request ->
            tasks.launch {
                log += when (val result = host.handle(request) { ui.revision }) {
                    is ActionResult.Denied -> "${request.action}: denied, ${result.message}"
                    ActionResult.Declined -> "${request.action}: you declined"
                    is ActionResult.Finished -> when (result.receipt.result) {
                        is Execution.Succeeded -> "${request.action}: succeeded (simulated)"
                        is Execution.Failed -> "${request.action}: failed"
                        is Execution.Unknown -> "${request.action}: outcome unknown"
                    }
                }
            }
        },
        colors = GoreeCloudTheme.colors.run { InterfaceColors(positive, warning, negative) },
    )
    if (name == WITH_ACTIONS) {
        HorizontalDivider()
        Column(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }) {
            if (log.isEmpty()) Text("No actions requested yet.", style = MaterialTheme.typography.bodyMedium)
            for (entry in log) Text(entry, style = MaterialTheme.typography.bodyMedium)
        }
    }
    ConfirmationDialog(confirmation)
}
