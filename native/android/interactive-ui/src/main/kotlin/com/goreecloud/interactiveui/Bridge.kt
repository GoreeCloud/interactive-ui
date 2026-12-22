package com.goreecloud.interactiveui

import org.json.JSONArray
import org.json.JSONObject

internal object Native {
    init {
        System.loadLibrary("interactiveui")
    }

    @JvmStatic
    external fun open(): Int

    @JvmStatic
    external fun close(handle: Int)

    @JvmStatic
    external fun call(handle: Int, command: ByteArray): ByteArray?
}

/** Sends JSON commands to the core. Safe to use from several threads. */
internal class Bridge : AutoCloseable {
    private val handle = Native.open()

    fun call(op: String, vararg members: Pair<String, Any?>): Any? {
        val command = JSONObject().put("op", op)
        for ((key, value) in members) {
            if (value != null) command.put(key, encode(value))
        }
        val reply = Native.call(handle, command.toString().toByteArray())
            ?: throw InteractiveUiException("stopped", "InteractiveUI gave no reply")
        val json = JSONObject(String(reply))
        json.optJSONObject("error")?.let {
            throw InteractiveUiException(it.getString("code"), it.getString("message"))
        }
        return json.get("ok").takeUnless { it == JSONObject.NULL }
    }

    override fun close() = Native.close(handle)
}

/** Turn a plain value into its JSON form, refusing what the core has no type for. */
internal fun encode(value: Any): Any = when (value) {
    is Boolean, is Int, is Long, is String -> value
    is Double -> finite(value)
    is Float -> finite(value.toDouble())
    is List<*> -> JSONArray().also { array -> value.forEach { array.put(encode(it ?: invalid(it))) } }
    is Map<*, *> -> JSONObject().also { json ->
        value.forEach { (k, v) -> json.put(k as String, encode(v ?: invalid(v))) }
    }
    else -> invalid(value)
}

private fun finite(value: Double): Double = if (value.isFinite()) value else invalid(value)

private fun invalid(value: Any?): Nothing =
    throw InteractiveUiException("invalid-command", "${value?.let { it::class.simpleName }} is not a usable value")

internal fun JSONArray.objects(): List<JSONObject> = List(length()) { getJSONObject(it) }

internal fun JSONArray.strings(): List<String> = List(length()) { getString(it) }

/** Read a value the core sent. Integers and numbers stay different types. */
internal fun decode(json: Any): Any = when (json) {
    is Boolean, is String, is Long -> json
    is Int -> json.toLong()
    is JSONArray -> List(json.length()) { decode(json.get(it)) }
    is Number -> json.toDouble()
    else -> error("Unexpected value from the core")
}

internal fun JSONObject.values(): Map<String, Any> =
    keys().asSequence().toList().sorted().associateWith { decode(get(it)) }

internal fun JSONObject.diagnostic() =
    Diagnostic(getString("code"), getString("message"), getInt("line"), getInt("column"))

internal fun valueType(name: String): ValueType = ValueType.entries.first { it.wire == name }

internal val ValueType.wire: String get() = name.lowercase()

internal val Effect.wire: String get() = name.lowercase()

internal fun JSONObject.node(): ViewNode = ViewNode(
    id = getString("id"),
    component = getString("component"),
    role = getString("role"),
    props = getJSONObject("props").values(),
    unavailable = optJSONObject("unavailable")?.values().orEmpty().mapValues { it.value as String },
    value = opt("value")?.let(::decode),
    valueType = if (has("valueType")) valueType(getString("valueType")) else null,
    enabled = getBoolean("enabled"),
    children = optJSONArray("children")?.objects().orEmpty().map { it.node() },
)

internal fun JSONObject.request() = ActionRequest(
    action = getString("action"),
    params = getJSONObject("params").values(),
    instance = getString("instance"),
    revision = getLong("revision"),
    node = getString("node"),
    sequence = getLong("sequence"),
)

internal fun JSONObject.decision(): Decision {
    val instance = getString("instance")
    val sequence = getLong("sequence")
    val action = getString("action")
    return when (getString("decision")) {
        "confirm" -> Preview(
            instance,
            sequence,
            action,
            description = getString("description"),
            effect = getString("effect").let { name -> Effect.entries.first { it.wire == name } },
            params = getJSONObject("params").values(),
        )
        "permitted" -> Permit(
            instance,
            sequence,
            action,
            params = getJSONObject("params").values(),
            idempotencyKey = getString("idempotencyKey"),
        )
        else -> Receipt(
            instance,
            sequence,
            action,
            result = when (getString("result")) {
                "succeeded" -> Execution.Succeeded(decode(get("value")))
                "failed" -> Execution.Failed(getString("reason"))
                else -> Execution.Unknown(getString("reason"))
            },
            finishedAt = getLong("finishedAt"),
        )
    }
}
