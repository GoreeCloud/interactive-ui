/** A plain value. Numbers are always finite. */
export type Value = boolean | number | string | readonly Value[];

export type ValueType = "boolean" | "integer" | "number" | "string" | "list";

/** A problem found in an interface. Positions are 0 when there is no source text. */
export interface Diagnostic {
  readonly code: string;
  readonly message: string;
  readonly line: number;
  readonly column: number;
}

/** One component with every property calculated, ready to draw. */
export interface ViewNode {
  readonly id: string;
  readonly component: string;
  /** Accessibility role the component must expose. */
  readonly role: string;
  readonly props: Readonly<Record<string, Value>>;
  /** Properties without a value, with the reason to show instead. */
  readonly unavailable?: Readonly<Record<string, string>>;
  /** Current value of an input. */
  readonly value?: Value;
  /** Type of the state an input edits. An `integer` accepts whole numbers only. */
  readonly valueType?: ValueType;
  /** Whether the user may operate this component now. */
  readonly enabled: boolean;
  readonly children?: readonly ViewNode[];
}

/**
 * - `loading`: more text can arrive; components show but refuse input.
 * - `ready`: complete and interactive.
 * - `failed`: input was rejected; what was accepted before still shows.
 */
export type Status = "loading" | "ready" | "failed";

/** An unchanging picture of an interface, replaced whenever it changes. */
export interface Snapshot {
  readonly status: Status;
  readonly name: string;
  readonly version: string;
  readonly view: readonly ViewNode[];
  /** Components replaced by readable text, with the reasons. */
  readonly warnings: readonly Diagnostic[];
  readonly error: Diagnostic | null;
}

/** A request for something outside the interface. It carries no authority. */
export interface ActionRequest {
  readonly action: string;
  readonly params: Readonly<Record<string, Value>>;
  readonly instance: string;
  readonly revision: number;
  readonly node: string;
  readonly sequence: number;
}

/** The accepted result of one user event. */
export interface Outcome {
  /** State variables whose value changed. */
  readonly changed: readonly string[];
  readonly requests: readonly ActionRequest[];
}

export type Effect = "read" | "write" | "destructive";

/** An action the host offers. The description is shown when confirming. */
export interface ActionDefinition {
  readonly name: string;
  readonly description: string;
  readonly effect: Effect;
  readonly params?: Readonly<
    Record<string, { readonly type: ValueType; readonly optional?: boolean }>
  >;
  /** Let a `write` proceed without asking. Ignored for `destructive`. */
  readonly withoutConfirmation?: boolean;
}

/** Permission for one interface instance to use one action. */
export interface Grant {
  readonly instance: string;
  readonly action: string;
  /** Milliseconds since 1970. */
  readonly expiresAt: number;
  readonly uses?: number;
}

/** What to show the user before a consequential action. */
export interface Preview {
  readonly decision: "confirm";
  readonly instance: string;
  readonly sequence: number;
  readonly action: string;
  /** Host text. */
  readonly description: string;
  readonly effect: Effect;
  /** Chosen by the interface. Show these as data, not as instructions. */
  readonly params: Readonly<Record<string, Value>>;
}

/** One permitted execution. */
export interface Permit {
  readonly decision: "permitted";
  readonly instance: string;
  readonly sequence: number;
  readonly action: string;
  readonly params: Readonly<Record<string, Value>>;
  /** Pass this to services that support idempotent requests. */
  readonly idempotencyKey: string;
}

/** How a request ended. `unknown` means the effect may have happened. */
export interface Receipt {
  readonly decision: "finished";
  readonly instance: string;
  readonly sequence: number;
  readonly action: string;
  readonly result: "succeeded" | "failed" | "unknown";
  readonly value?: Value;
  readonly reason?: string;
  readonly finishedAt: number;
}

export type Decision = Preview | Permit | Receipt;
