package com.goreecloud.interactiveui.example

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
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
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import com.goreecloud.interactiveui.ActionDefinition
import com.goreecloud.interactiveui.ActionHost
import com.goreecloud.interactiveui.ActionResult
import com.goreecloud.interactiveui.Effect
import com.goreecloud.interactiveui.Execution
import com.goreecloud.interactiveui.Grant
import com.goreecloud.interactiveui.InteractiveUi
import com.goreecloud.interactiveui.InteractiveUiException
import com.goreecloud.interactiveui.Interface
import com.goreecloud.interactiveui.ParamDefinition
import com.goreecloud.interactiveui.Reply
import com.goreecloud.interactiveui.ReplyPart
import com.goreecloud.interactiveui.Status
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
    private val state: ExampleState by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { ExampleApp(state) }
    }
}

/**
 * What must outlive the screen. Android builds a new screen when the phone is
 * turned or changes to dark mode, and nobody should lose their input then. It
 * also ends apps in the background, so Android keeps a small copy in [kept].
 */
class ExampleState(kept: SavedStateHandle) : ViewModel() {
    constructor(initial: String) : this(SavedStateHandle(mapOf(KEPT to Bundle().apply { putString("sample", initial) })))

    private val earlier: Bundle? = kept[KEPT]

    internal val iui = InteractiveUi()

    /** Also kept, or a forbidden action would be allowed again by itself. */
    internal var allowed by mutableStateOf(earlier?.getBoolean("allowed", true) ?: true)
    internal var session by mutableStateOf(
        Session(iui, earlier?.getString("sample") ?: "memory-calculator", stream = false, earlier),
    )
        private set

    init {
        kept.setSavedStateProvider(KEPT) { session.keep().apply { putBoolean("allowed", allowed) } }
    }

    internal fun show(sample: String, stream: Boolean = false) {
        // Choosing what is already open must not clear it.
        if (sample == session.sample && !stream && !session.stream) return
        session = Session(iui, sample, stream)
    }

    public override fun onCleared() {
        iui.close()
    }

    private companion object {
        const val KEPT = "example"
    }
}

/** One interface on the screen, with what its host knows about it. */
internal class Session(iui: InteractiveUi, val sample: String, val stream: Boolean, earlier: Bundle? = null) {
    val ui = iui.open()

    /** Set for the sample that is a whole answer and not one interface. */
    val reply = if (sample == ANSWER) iui.readReply() else null
    val log = mutableStateListOf<String>().apply { addAll(earlier?.getStringArrayList("log").orEmpty()) }

    /** What was entered before, until there is an interface to put it in. */
    private var waiting: List<String>? = earlier?.getStringArrayList("input")

    private val interfaces: List<Interface>
        get() = reply?.parts?.filterIsInstance<ReplyPart.Interactive>()?.map { it.ui } ?: listOf(ui)

    /** What Android should keep. The sample itself is part of the app. */
    fun keep() = Bundle().apply {
        putString("sample", sample)
        putStringArrayList("log", ArrayList(log))
        putStringArrayList("input", ArrayList(waiting ?: interfaces.map(::entered)))
    }

    /** Empty when there is nothing to keep, because the place still counts. */
    private fun entered(ui: Interface): String = try {
        if (ui.status == Status.Ready) ui.saveInput() else ""
    } catch (_: InteractiveUiException) {
        // Too large. Losing it is better than a crash in the background.
        ""
    }

    private fun restore() {
        for ((ui, input) in interfaces.zip(waiting.orEmpty())) {
            if (input.isEmpty()) continue
            try {
                ui.restoreInput(input)
            } catch (_: InteractiveUiException) {
                // An update of the app changed this sample. It starts afresh.
            }
        }
        waiting = null
    }

    private var received = 0

    /** Take in the next [count] characters. Returns false when all are there. */
    fun receive(source: String, count: Int): Boolean {
        if (received == source.length) return false
        val piece = source.drop(received).take(count)
        reply?.push(piece) ?: ui.push(piece)
        received += piece.length
        if (received == source.length) {
            reply?.end() ?: ui.end()
            restore()
        }
        return true
    }

    val broker = iui.createBroker().apply {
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

private val SAMPLES = mapOf(
    "memory-calculator" to "Memory calculator",
    "what-if" to "Savings plan",
    "trend" to "Balance over time",
    "external-action" to "Service controls",
    "unsupported" to "Flawed interface",
    ANSWER to "Example answer",
)

/** What an AI could answer: text with an interface in it. Written in advance. */
private const val ANSWER = "loan"

/** The only sample that asks for something outside itself. */
private const val WITH_ACTIONS = "external-action"

/** An ordinary app that shows interfaces without AI, an account or a server. */
@Composable
fun ExampleApp(state: ExampleState, dark: Boolean = isSystemInDarkTheme()) {
    GoreeCloudExpressiveTheme(customAccent = Color(0xFF4338B0), darkTheme = dark) {
        val session = state.session
        val sample = session.sample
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
                                onClick = { state.show(id) },
                                label = { Text(name) },
                            )
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        TextButton(onClick = { state.show(sample, stream = true) }) { Text("Stream it") }
                        if (sample == WITH_ACTIONS) {
                            TextButton(onClick = { state.allowed = !state.allowed }) {
                                Text(if (state.allowed) "Forbid restarts" else "Allow restarts")
                            }
                        }
                    }
                    HorizontalDivider()
                    key(session) { Sample(session, state.allowed) }
                }
            }
        }
    }
}

@Composable
private fun Sample(session: Session, allowed: Boolean) {
    val ui = session.ui
    val broker = session.broker
    val log = session.log
    val assets = LocalContext.current.assets
    val source = remember {
        assets.open(session.sample + if (session.reply != null) ".md" else ".iui").use { it.readBytes().decodeToString() }.also {
            if (!session.stream) session.receive(it, it.length)
        }
    }
    LaunchedEffect(session) {
        // Deliver text the way a model would, a few characters at a time.
        while (session.receive(source, 6)) delay(12)
    }

    if (session.reply != null) {
        Answer(session.reply)
        return
    }

    val confirmation = rememberConfirmation()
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
    if (session.sample == WITH_ACTIONS) {
        HorizontalDivider()
        Column(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }) {
            if (log.isEmpty()) Text("No actions requested yet.", style = MaterialTheme.typography.bodyMedium)
            for (entry in log) Text(entry, style = MaterialTheme.typography.bodyMedium)
        }
    }
    ConfirmationDialog(confirmation)
}

@Composable
private fun Answer(reply: Reply) {
    val parts by produceState(reply.parts, reply) {
        val listening = reply.subscribe { value = reply.parts }
        value = reply.parts
        awaitDispose { listening.close() }
    }
    for ((i, part) in parts.withIndex()) {
        key(i) {
            when (part) {
                // A real app would draw Markdown here.
                is ReplyPart.Text -> Text(part.text.trim(), style = MaterialTheme.typography.bodyLarge)
                is ReplyPart.Interactive -> InterfaceView(part.ui)
            }
        }
    }
}
