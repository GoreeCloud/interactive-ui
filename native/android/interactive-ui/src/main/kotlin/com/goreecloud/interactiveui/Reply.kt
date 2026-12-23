package com.goreecloud.interactiveui

import java.util.concurrent.CopyOnWriteArraySet
import org.json.JSONArray

/** A piece of a model's reply, in order. */
public sealed interface ReplyPart {
    /** Ordinary text, usually Markdown. */
    public data class Text(val text: String) : ReplyPart

    public data class Interactive(val ui: Interface) : ReplyPart
}

/**
 * A model's reply, separated into text and interfaces while it arrives.
 *
 * Draw [parts] in order: text as Markdown, interfaces with your renderer.
 * Interfaces stand in code blocks marked `iui`, as [InteractiveUi.guide] tells
 * the model. Methods may be called from any thread. Listeners are called on
 * the thread that made the change.
 */
public class Reply internal constructor(
    private val bridge: Bridge,
    private val revision: Long,
    private val components: List<String>?,
) : AutoCloseable {
    private val lock = Any()
    private val listeners = CopyOnWriteArraySet<() -> Unit>()
    private val handle = (bridge.call("reply.open") as Number).toLong()
    private var half = ""
    private var closed = false

    /** The same list until a part is added or text grows. */
    @Volatile
    public var parts: List<ReplyPart> = emptyList()
        private set

    /** Be told when [parts] changes. Interfaces report their own changes. */
    public fun subscribe(listener: () -> Unit): AutoCloseable {
        val entry = { listener() }
        listeners.add(entry)
        return AutoCloseable { listeners.remove(entry) }
    }

    /** Add text as it arrives. */
    public fun push(text: String): Unit = take("push", text)

    /** Say that the reply is complete. */
    public fun end(): Unit = take("end", null)

    private fun take(op: String, text: String?) {
        val changed = synchronized(lock) {
            if (closed) return
            // A character outside the basic range can be split between two pieces.
            val whole = text?.let {
                val all = half + it
                half = all.takeLast(1).takeIf { c -> c.isNotEmpty() && c[0].isHighSurrogate() }.orEmpty()
                all.dropLast(half.length)
            }
            val pieces = bridge.call("reply.$op", "handle" to handle, "text" to whole) as JSONArray
            val next = parts.toMutableList()
            val waiting = mutableListOf<() -> Unit>()
            for (piece in pieces.objects()) {
                val last = next.lastOrNull()
                when {
                    piece.has("text") -> {
                        val added = piece.getString("text")
                        if (last is ReplyPart.Text) {
                            next[next.lastIndex] = ReplyPart.Text(last.text + added)
                        } else {
                            next += ReplyPart.Text(added)
                        }
                    }
                    piece.has("start") -> next += ReplyPart.Interactive(
                        Interface(bridge, OpenOptions(revision = revision, components = components), null),
                    )
                    last is ReplyPart.Interactive -> {
                        val source = piece.optString("source")
                        waiting += if (piece.has("source")) ({ last.ui.push(source) }) else ({ last.ui.end() })
                    }
                }
            }
            val changed = next.size != parts.size || next.lastOrNull() !== parts.lastOrNull()
            parts = next
            // Listeners of an interface can then already find it in the list.
            waiting.forEach { it() }
            changed
        }
        if (changed) listeners.forEach { it() }
    }

    /** Release every interface of this reply. What was shown stays readable. */
    override fun close() {
        synchronized(lock) {
            if (closed) return
            closed = true
            listeners.clear()
            for (part in parts) if (part is ReplyPart.Interactive) part.ui.close()
            bridge.call("reply.close", "handle" to handle)
        }
    }
}
