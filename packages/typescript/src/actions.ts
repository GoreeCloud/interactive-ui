import { InteractiveUIError, type Bridge } from "./bridge.js";
import type {
  ActionDefinition,
  ActionRequest,
  Decision,
  Grant,
  Permit,
  Preview,
  Receipt,
  Value,
} from "./types.js";

export type ExecutionResult =
  | { readonly result: "succeeded"; readonly value: Value }
  | { readonly result: "failed" | "unknown"; readonly reason: string };

/** Nesting is limited because commands to the runtime are. */
function isValue(value: unknown, depth = 0): value is Value {
  switch (typeof value) {
    case "boolean":
    case "string":
      return true;
    case "number":
      return Number.isInteger(value) ? Number.isSafeInteger(value) : Number.isFinite(value);
    default:
      return Array.isArray(value) && depth < 4 && value.every((v) => isValue(v, depth + 1));
  }
}

type RequestId = { readonly instance: string; readonly sequence: number };

/** Decides which requests may take effect. Denies by default. */
export class Broker {
  readonly #bridge: Bridge;
  readonly #handle: number;

  /** @internal Use `InteractiveUI.createBroker`. */
  constructor(bridge: Bridge) {
    this.#bridge = bridge;
    this.#handle = bridge.call({ op: "broker.open" });
  }

  #call<T>(op: string, members: object = {}): T {
    return this.#bridge.call({ ...members, op: `broker.${op}`, handle: this.#handle });
  }

  register(action: ActionDefinition): void {
    const params = Object.entries(action.params ?? {}).map(([name, p]) => ({ name, ...p }));
    this.#call("register", { ...action, params });
  }

  /** Replaces any grant for the same instance and action. */
  grant(grant: Grant): void {
    this.#call("grant", grant);
  }

  revoke(instance: string, action: string): void {
    this.#call("revoke", { instance, action });
  }

  /** Drop everything known about an instance that will not be used again. */
  forget(instance: string): void {
    this.#call("forget", { instance });
  }

  /** `revision` is the revision of the interface being shown now. */
  submit(request: ActionRequest, revision: number, now = Date.now()): Decision {
    return this.#call("submit", { request, revision, now });
  }

  /** Record approval given in the host's own UI. Checks everything again. */
  confirm({ instance, sequence }: RequestId, revision: number, now = Date.now()): Permit {
    return this.#call("confirm", { instance, sequence, revision, now });
  }

  decline({ instance, sequence }: RequestId): void {
    this.#call("decline", { instance, sequence });
  }

  complete(
    { instance, sequence }: RequestId,
    result: ExecutionResult,
    now = Date.now(),
  ): Receipt {
    return this.#call("complete", { ...result, instance, sequence, now });
  }

  close(): void {
    this.#call("close");
  }
}

/**
 * Throw this from an executor when the effect may have happened, for example
 * after losing the connection. The request is then never repeated.
 */
export class UnknownOutcomeError extends Error {
  override readonly name = "UnknownOutcomeError";
}

export interface ActionHostOptions {
  readonly broker: Broker;
  /** Ask in host UI, outside the area the interface draws in. */
  readonly confirm: (preview: Preview) => Promise<boolean>;
  /** Carry out a permitted request. A returned value goes in the receipt. */
  readonly execute: (permit: Permit) => Promise<Value | void>;
}

/** What became of a request. */
export type ActionResult =
  | { readonly outcome: "finished"; readonly receipt: Receipt }
  | { readonly outcome: "declined" }
  | { readonly outcome: "denied"; readonly code: string; readonly message: string };

/** Takes requests through permission, confirmation and execution. */
export class ActionHost {
  readonly #options: ActionHostOptions;

  constructor(options: ActionHostOptions) {
    this.#options = options;
  }

  /**
   * `currentRevision` is asked again after confirmation, because the
   * interface can be replaced while the user decides.
   */
  async handle(request: ActionRequest, currentRevision: () => number): Promise<ActionResult> {
    const { broker, confirm, execute } = this.#options;
    let permit: Permit;
    try {
      const decision = broker.submit(request, currentRevision());
      if (decision.decision === "finished") {
        return { outcome: "finished", receipt: decision };
      }
      if (decision.decision === "confirm") {
        if (!(await confirm(decision))) {
          broker.decline(decision);
          return { outcome: "declined" };
        }
        permit = broker.confirm(decision, currentRevision());
      } else {
        permit = decision;
      }
    } catch (error) {
      if (error instanceof InteractiveUIError) {
        return { outcome: "denied", code: error.code, message: error.message };
      }
      throw error;
    }
    let result: ExecutionResult;
    try {
      const value: unknown = await execute(permit);
      // The effect happened, so a value that cannot be recorded is left out
      // and must not turn the result into a failure.
      result = { result: "succeeded", value: isValue(value) ? value : true };
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      result = { result: error instanceof UnknownOutcomeError ? "unknown" : "failed", reason };
    }
    return { outcome: "finished", receipt: broker.complete(permit, result) };
  }
}
