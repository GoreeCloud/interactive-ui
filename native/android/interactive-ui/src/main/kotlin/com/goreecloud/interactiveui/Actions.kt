package com.goreecloud.interactiveui

import kotlin.coroutines.cancellation.CancellationException
import org.json.JSONObject

/** Decides which requests may take effect. Denies by default. */
public class Broker internal constructor(private val bridge: Bridge) : AutoCloseable {
    private val handle = (bridge.call("broker.open") as Number).toLong()

    private fun call(op: String, vararg members: Pair<String, Any?>): Any? =
        bridge.call("broker.$op", "handle" to handle, *members)

    public fun register(action: ActionDefinition) {
        call(
            "register",
            "name" to action.name,
            "description" to action.description,
            "effect" to action.effect.wire,
            "params" to action.params.map { (name, param) ->
                mapOf("name" to name, "type" to param.type.wire, "optional" to param.optional)
            },
            "withoutConfirmation" to action.withoutConfirmation,
        )
    }

    /** Replaces any grant for the same instance and action. */
    public fun grant(grant: Grant) {
        call(
            "grant",
            "instance" to grant.instance,
            "action" to grant.action,
            "expiresAt" to grant.expiresAt,
            "uses" to grant.uses,
        )
    }

    public fun revoke(instance: String, action: String) {
        call("revoke", "instance" to instance, "action" to action)
    }

    /** Drop everything known about an instance that will not be used again. */
    public fun forget(instance: String) {
        call("forget", "instance" to instance)
    }

    /**
     * Consider a request. [revision] is the revision of the interface being
     * shown now.
     * @throws InteractiveUiException if it is denied.
     */
    public fun submit(
        request: ActionRequest,
        revision: Long,
        now: Long = System.currentTimeMillis(),
    ): Decision {
        val json = mapOf(
            "action" to request.action,
            "params" to request.params,
            "instance" to request.instance,
            "revision" to request.revision,
            "node" to request.node,
            "sequence" to request.sequence,
        )
        return (call("submit", "request" to json, "revision" to revision, "now" to now) as JSONObject).decision()
    }

    /**
     * Record approval given in the host's own UI. Checks everything again.
     * @throws InteractiveUiException if permission no longer applies.
     */
    public fun confirm(
        preview: Preview,
        revision: Long,
        now: Long = System.currentTimeMillis(),
    ): Permit = (
        call(
            "confirm",
            "instance" to preview.instance,
            "sequence" to preview.sequence,
            "revision" to revision,
            "now" to now,
        ) as JSONObject
        ).decision() as Permit

    public fun decline(preview: Preview) {
        call("decline", "instance" to preview.instance, "sequence" to preview.sequence)
    }

    /** Record how a permitted request ended. */
    public fun complete(
        permit: Permit,
        result: Execution,
        now: Long = System.currentTimeMillis(),
    ): Receipt {
        val (name, detail) = when (result) {
            is Execution.Succeeded -> "succeeded" to ("value" to result.value)
            is Execution.Failed -> "failed" to ("reason" to result.reason)
            is Execution.Unknown -> "unknown" to ("reason" to result.reason)
        }
        return (
            call(
                "complete",
                "instance" to permit.instance,
                "sequence" to permit.sequence,
                "now" to now,
                "result" to name,
                detail,
            ) as JSONObject
            ).decision() as Receipt
    }

    override fun close() {
        call("close")
    }
}

/**
 * Throw this from an executor when the effect may have happened, for example
 * after losing the connection. The request is then never repeated.
 */
public class UnknownOutcomeException(message: String) : Exception(message)

/** What became of a request. */
public sealed interface ActionResult {
    public data class Finished(val receipt: Receipt) : ActionResult

    public data object Declined : ActionResult

    public data class Denied(val code: String, val message: String) : ActionResult
}

/** Takes requests through permission, confirmation and execution. */
public class ActionHost(
    private val broker: Broker,
    /** Ask in host UI, outside the area the interface draws in. */
    private val confirm: suspend (Preview) -> Boolean,
    /** Carry out a permitted request. A returned value goes in the receipt. */
    private val execute: suspend (Permit) -> Any?,
) {
    /**
     * [currentRevision] is asked again after confirmation, because the
     * interface can be replaced while the user decides.
     *
     * If the coroutine is cancelled while asking, the request is declined. If
     * it is cancelled while executing, the outcome is recorded as unknown.
     */
    public suspend fun handle(request: ActionRequest, currentRevision: () -> Long): ActionResult {
        val permit = try {
            when (val decision = broker.submit(request, currentRevision())) {
                is Receipt -> return ActionResult.Finished(decision)
                is Permit -> decision
                is Preview -> {
                    if (!approved(decision)) return ActionResult.Declined
                    broker.confirm(decision, currentRevision())
                }
            }
        } catch (e: InteractiveUiException) {
            return ActionResult.Denied(e.code, e.message.orEmpty())
        }
        val result = try {
            // The effect happened, so a value that cannot be recorded is left
            // out and must not turn the result into a failure.
            Execution.Succeeded(execute(permit)?.takeIf(::isRecordable) ?: true)
        } catch (e: CancellationException) {
            broker.complete(permit, Execution.Unknown("stopped before it was known to finish"))
            throw e
        } catch (e: UnknownOutcomeException) {
            Execution.Unknown(e.message.orEmpty())
        } catch (e: Exception) {
            Execution.Failed(e.message ?: e::class.simpleName.orEmpty())
        }
        return ActionResult.Finished(broker.complete(permit, result))
    }

    private suspend fun approved(preview: Preview): Boolean {
        var approved = false
        try {
            approved = confirm(preview)
        } finally {
            if (!approved) broker.decline(preview)
        }
        return approved
    }
}

private const val MAX_SAFE_INTEGER = 9_007_199_254_740_991L

/** Nesting is limited because commands to the core are. */
private fun isRecordable(value: Any, depth: Int = 0): Boolean = when (value) {
    is Boolean, is String, is Int -> true
    is Long -> value in -MAX_SAFE_INTEGER..MAX_SAFE_INTEGER
    is Double -> value.isFinite()
    is List<*> -> depth < 4 && value.all { it != null && isRecordable(it, depth + 1) }
    else -> false
}
