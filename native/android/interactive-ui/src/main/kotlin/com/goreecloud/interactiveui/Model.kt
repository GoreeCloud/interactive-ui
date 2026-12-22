package com.goreecloud.interactiveui

/** A problem found in an interface. Positions are 0 when there is no source text. */
public data class Diagnostic(
    val code: String,
    val message: String,
    val line: Int,
    val column: Int,
)

/** Type of the state that an input edits. */
public enum class ValueType { Boolean, Integer, Number, String, List }

/**
 * One component with every property calculated, ready to draw.
 *
 * Values are [Boolean], [Long], [Double], [String], or a [List] of these.
 */
public data class ViewNode(
    val id: String,
    val component: String,
    /** Accessibility role the component must expose. */
    val role: String,
    val props: Map<String, Any>,
    /** Properties without a value, with the reason to show instead. */
    val unavailable: Map<String, String>,
    /** Current value of an input. */
    val value: Any?,
    val valueType: ValueType?,
    /** Whether the user may operate this component now. */
    val enabled: Boolean,
    val children: List<ViewNode>,
)

public enum class Status {
    /** More text can arrive. Components show but refuse input. */
    Loading,

    /** Complete and interactive. */
    Ready,

    /** Input was rejected. What was accepted before still shows. */
    Failed,
}

/** An unchanging picture of an interface, replaced whenever it changes. */
public data class Snapshot(
    val status: Status,
    val name: String,
    val version: String,
    val view: List<ViewNode>,
    /** Components replaced by readable text, with the reasons. */
    val warnings: List<Diagnostic>,
    val error: Diagnostic?,
)

/** A request for something outside the interface. It carries no authority. */
public data class ActionRequest(
    val action: String,
    val params: Map<String, Any>,
    val instance: String,
    val revision: Long,
    val node: String,
    val sequence: Long,
)

/** The accepted result of one user event. */
public data class Outcome(
    /** State variables whose value changed. */
    val changed: List<String>,
    val requests: List<ActionRequest>,
)

public enum class Effect { Read, Write, Destructive }

public data class ParamDefinition(val type: ValueType, val optional: Boolean = false)

/** An action the host offers. The description is shown when confirming. */
public data class ActionDefinition(
    val name: String,
    val description: String,
    val effect: Effect,
    val params: Map<String, ParamDefinition> = emptyMap(),
    /** Let a write proceed without asking. Ignored for destructive actions. */
    val withoutConfirmation: Boolean = false,
)

/** Permission for one interface instance to use one action. */
public data class Grant(
    val instance: String,
    val action: String,
    /** Milliseconds since 1970. */
    val expiresAt: Long,
    /** Remaining uses, or null for no limit within the lifetime. */
    val uses: Int? = null,
)

/** The broker's answer to a request. */
public sealed interface Decision {
    public val instance: String
    public val sequence: Long
    public val action: String
}

/** What to show the user before a consequential action. */
public data class Preview(
    override val instance: String,
    override val sequence: Long,
    override val action: String,
    /** Host text. */
    val description: String,
    val effect: Effect,
    /** Chosen by the interface. Show these as data, not as instructions. */
    val params: Map<String, Any>,
) : Decision

/** One permitted execution. */
public data class Permit(
    override val instance: String,
    override val sequence: Long,
    override val action: String,
    val params: Map<String, Any>,
    /** Pass this to services that support idempotent requests. */
    val idempotencyKey: String,
) : Decision

/** How a permitted request ended. */
public sealed interface Execution {
    public data class Succeeded(val value: Any = true) : Execution

    public data class Failed(val reason: String) : Execution

    /** The effect may have happened. It is never repeated automatically. */
    public data class Unknown(val reason: String) : Execution
}

/** Record of a finished request. */
public data class Receipt(
    override val instance: String,
    override val sequence: Long,
    override val action: String,
    val result: Execution,
    val finishedAt: Long,
) : Decision

/** What a component accepts, for guiding a model or checking a renderer. */
public data class ComponentInfo(
    val name: String,
    val role: String,
    val props: List<PropInfo>,
    val binds: Boolean,
    val action: Boolean,
    val children: Boolean,
)

public data class PropInfo(
    val name: String,
    val accepts: String,
    val required: Boolean,
    val positional: Boolean,
)

/** Why an operation was refused, with a stable [code]. */
public class InteractiveUiException(public val code: String, message: String) : Exception(message)
