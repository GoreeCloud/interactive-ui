package com.goreecloud.interactiveui

import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID
import java.util.concurrent.CopyOnWriteArraySet

/**
 * Runs InteractiveUI interfaces. Everything happens on this device.
 *
 * ```
 * val iui = InteractiveUi()
 * val ui = iui.open()
 * ui.push(sourceText)
 * ui.end()
 * ui.snapshot().view // components to draw
 * ```
 */
public class InteractiveUi : AutoCloseable {
    private val bridge = Bridge()

    public val version: String
    public val protocol: String
    public val components: List<ComponentInfo>

    init {
        val about = bridge.call("about") as JSONObject
        version = about.getString("version")
        protocol = about.getString("protocol")
        components = about.getJSONArray("components").objects().map { component ->
            ComponentInfo(
                name = component.getString("name"),
                role = component.getString("role"),
                props = component.getJSONArray("props").objects().map {
                    PropInfo(
                        name = it.getString("name"),
                        accepts = it.getString("accepts"),
                        required = it.getBoolean("required"),
                        positional = it.getBoolean("positional"),
                    )
                },
                binds = component.getBoolean("binds"),
                action = component.getBoolean("action"),
                children = component.getBoolean("children"),
            )
        }
    }

    /** Start an interface whose source will arrive with [Interface.push]. */
    public fun open(options: OpenOptions = OpenOptions()): Interface = Interface(bridge, options, null)

    /**
     * Open canonical JSON.
     * @throws InteractiveUiException if it is not valid.
     */
    public fun restore(document: String, options: OpenOptions = OpenOptions()): Interface =
        Interface(bridge, options, document)

    /**
     * Instructions that teach a language model to write interfaces, for its
     * system message. Name the [components] you can draw, or null for all
     * standard ones, and the [actions] you will really grant. Without actions,
     * the model is told that there are none.
     */
    public fun guide(components: List<String>? = null, actions: List<ActionDefinition> = emptyList()): String =
        bridge.call("guide", "components" to components, "actions" to actions.map { it.wire() }) as String

    /** Separate a model's reply into text and interfaces while it arrives. */
    public fun readReply(revision: Long = 1, components: List<String>? = null): Reply =
        Reply(bridge, revision, components)

    public fun createBroker(): Broker = Broker(bridge)

    /** Release everything opened through this object. */
    override fun close() {
        bridge.close()
    }
}

public data class OpenOptions(
    /**
     * Identity of this instance. Must never be reused, because the broker uses
     * it to recognize repeated requests.
     */
    val id: String = UUID.randomUUID().toString(),
    /** Changes whenever the host replaces the interface shown to the user. */
    val revision: Long = 1,
    /** Stop at the first problem instead of substituting readable text. */
    val strict: Boolean = false,
    /** Component names the host can draw, or null for all standard ones. */
    val components: List<String>? = null,
)

/**
 * One interface, from its first streamed character to its last event.
 *
 * Methods may be called from any thread. Listeners are called on the thread
 * that made the change.
 */
public class Interface internal constructor(
    private val bridge: Bridge,
    options: OpenOptions,
    document: String?,
) : AutoCloseable {
    public val id: String = options.id
    public val revision: Long = options.revision

    private val lock = Any()
    private val listeners = CopyOnWriteArraySet<() -> Unit>()
    private val handle: Long
    private var state: JSONObject
    private var picture: Snapshot? = null
    private var closed = false

    init {
        val opened = bridge.call(
            "open",
            "id" to id,
            "revision" to revision,
            "strict" to options.strict,
            "components" to options.components,
            "document" to document,
        ) as JSONObject
        handle = opened.getLong("handle")
        state = opened.getJSONObject("state")
    }

    public val status: Status get() = snapshot().status

    /** Add source text. A rejected document is reported by [status]. */
    public fun push(text: String): Status = advance("push", text)

    /** Say that no more text will come. Only then does input become possible. */
    public fun end(): Status = advance("end", null)

    private fun advance(op: String, text: String?): Status {
        synchronized(lock) {
            state = bridge.call(op, "handle" to handle, "text" to text) as JSONObject
            picture = null
        }
        notifyListeners()
        return status
    }

    /** The same object until something changes, then a new one. */
    public fun snapshot(): Snapshot = synchronized(lock) {
        picture ?: Snapshot(
            status = when (state.getString("status")) {
                "ready" -> Status.Ready
                "failed" -> Status.Failed
                else -> Status.Loading
            },
            name = state.getString("name"),
            version = state.getString("version"),
            view = (bridge.call("view", "handle" to handle) as JSONArray).objects().map { it.node() },
            warnings = state.getJSONArray("warnings").objects().map { it.diagnostic() },
            error = state.optJSONObject("error")?.diagnostic(),
        ).also { picture = it }
    }

    /** Be told after each change. Close the result to stop. */
    public fun subscribe(listener: () -> Unit): AutoCloseable {
        // Wrapped, so that the same function can be registered twice.
        val entry = { listener() }
        listeners.add(entry)
        return AutoCloseable { listeners.remove(entry) }
    }

    /**
     * Enter a value, as the user did.
     * @throws InteractiveUiException if it is not acceptable.
     */
    public fun input(node: String, value: Any): Outcome = dispatch("input", node, value)

    /**
     * Press a button, as the user did.
     * @throws InteractiveUiException if it cannot be pressed.
     */
    public fun press(node: String): Outcome = dispatch("press", node, null)

    private fun dispatch(op: String, node: String, value: Any?): Outcome {
        val outcome = synchronized(lock) {
            val reply = bridge.call(op, "handle" to handle, "node" to node, "value" to value) as JSONObject
            Outcome(
                changed = reply.getJSONArray("changed").strings(),
                requests = reply.getJSONArray("requests").objects().map { it.request() },
            ).also { if (it.changed.isNotEmpty()) picture = null }
        }
        if (outcome.changed.isNotEmpty()) notifyListeners()
        return outcome
    }

    /**
     * What the user changed, as text to store next to [document] or the source.
     * It holds what the user wrote, but no identity, grant or request.
     * @throws InteractiveUiException while the interface is not [Status.Ready].
     */
    public fun saveInput(): String = bridge.call("saveInput", "handle" to handle) as String

    /**
     * Put saved input back; everything it does not mention returns to its
     * start. Grants are not restored: decide again what this instance may do.
     * @return the state variables whose value changed.
     * @throws InteractiveUiException if it does not fit. Nothing has changed then.
     */
    public fun restoreInput(saved: String): List<String> {
        val changed = synchronized(lock) {
            (bridge.call("restoreInput", "handle" to handle, "saved" to saved) as JSONArray).strings()
                .also { if (it.isNotEmpty()) picture = null }
        }
        if (changed.isNotEmpty()) notifyListeners()
        return changed
    }

    /** Plain-text form of the current view. */
    public fun text(): String = bridge.call("text", "handle" to handle) as String

    /** Canonical JSON of a complete interface, without the user's input. */
    public fun document(): String = bridge.call("document", "handle" to handle) as String

    /** Release memory. The last snapshot stays readable. */
    override fun close() {
        synchronized(lock) {
            if (closed) return
            snapshot()
            closed = true
            listeners.clear()
            bridge.call("close", "handle" to handle)
        }
    }

    private fun notifyListeners() = listeners.forEach { it() }
}
