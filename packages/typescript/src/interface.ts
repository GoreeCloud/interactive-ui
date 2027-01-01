import type { Bridge } from "./bridge.js";
import type { Diagnostic, Outcome, Snapshot, Status, Value, ViewNode } from "./types.js";

interface State {
  readonly status: Status;
  readonly name: string;
  readonly version: string;
  readonly warnings: readonly Diagnostic[];
  readonly error: Diagnostic | null;
}

export interface OpenOptions {
  /**
   * Identity of this instance. Must never be reused, because the broker uses
   * it to recognize repeated requests. A random one is chosen by default.
   */
  readonly id?: string;
  /** Changes whenever the host replaces the interface shown to the user. */
  readonly revision?: number;
  /** Stop at the first problem instead of substituting readable text. */
  readonly strict?: boolean;
  /** Component names the host can draw. All standard ones by default. */
  readonly components?: readonly string[];
}

/** One interface, from its first streamed character to its last event. */
export class Interface {
  readonly id: string;
  readonly revision: number;
  readonly #bridge: Bridge;
  readonly #handle: number;
  readonly #listeners = new Set<() => void>();
  #state: State;
  #snapshot: Snapshot | null = null;
  #closed = false;

  /** @internal Use `InteractiveUI.open` or `InteractiveUI.restore`. */
  constructor(bridge: Bridge, options: OpenOptions, document?: string) {
    this.#bridge = bridge;
    this.id = options.id ?? crypto.randomUUID();
    this.revision = options.revision ?? 1;
    const opened = bridge.call<{ handle: number; state: State }>({
      op: "open",
      id: this.id,
      revision: this.revision,
      strict: options.strict ?? false,
      components: options.components,
      document,
    });
    this.#handle = opened.handle;
    this.#state = opened.state;
  }

  get status(): Status {
    return this.#state.status;
  }

  /** Add source text. A rejected document is reported by `status`. */
  push(text: string): Status {
    return this.#advance({ op: "push", text });
  }

  /** Say that no more text will come. Only then does input become possible. */
  end(): Status {
    return this.#advance({ op: "end" });
  }

  /** Read a stream to its end. */
  async consume(source: AsyncIterable<string>): Promise<Status> {
    for await (const text of source) {
      if (this.#closed || this.push(text) === "failed") {
        return this.status;
      }
    }
    return this.#closed ? this.status : this.end();
  }

  #advance(command: { op: string; text?: string }): Status {
    this.#state = this.#bridge.call<State>({ ...command, handle: this.#handle });
    this.#changed();
    return this.#state.status;
  }

  /** The same object until something changes, then a new one. */
  snapshot = (): Snapshot => {
    this.#snapshot ??= {
      ...this.#state,
      view: this.#closed ? [] : this.#bridge.call<ViewNode[]>({ op: "view", handle: this.#handle }),
    };
    return this.#snapshot;
  };

  /** Be told after each change. Returns a function that stops this. */
  subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  /** Enter a value, as the user did. Throws if it is not acceptable. */
  input(node: string, value: Value): Outcome {
    return this.#dispatch({ op: "input", node, value });
  }

  /** Press a button, as the user did. */
  press(node: string): Outcome {
    return this.#dispatch({ op: "press", node });
  }

  #dispatch(event: { op: string; node: string; value?: Value }): Outcome {
    const outcome = this.#bridge.call<Outcome>({ ...event, handle: this.#handle });
    if (outcome.changed.length > 0) {
      this.#changed();
    }
    return outcome;
  }

  /**
   * What the user changed, as text to store next to `document()` or the source.
   * It holds what the user wrote, but no identity, grant or request. Throws
   * while the interface is not ready.
   */
  saveInput(): string {
    return this.#bridge.call({ op: "saveInput", handle: this.#handle });
  }

  /**
   * Put saved input back; everything it does not mention returns to its start.
   * Throws and changes nothing if it does not fit this interface. Grants are
   * not restored: decide again what this instance may do. Returns the names of
   * the state variables that changed.
   */
  restoreInput(saved: string): readonly string[] {
    const changed = this.#bridge.call<string[]>({ op: "restoreInput", handle: this.#handle, saved });
    if (changed.length > 0) {
      this.#changed();
    }
    return changed;
  }

  /** Plain-text form of the current view. */
  text(): string {
    return this.#bridge.call({ op: "text", handle: this.#handle });
  }

  /** Canonical JSON of a complete interface, without the user's input. */
  document(): string {
    return this.#bridge.call({ op: "document", handle: this.#handle });
  }

  /** Release memory. The last snapshot stays readable. */
  close(): void {
    if (!this.#closed) {
      this.snapshot();
      this.#closed = true;
      this.#listeners.clear();
      this.#bridge.call({ op: "close", handle: this.#handle });
    }
  }

  #changed(): void {
    this.#snapshot = null;
    for (const listener of [...this.#listeners]) {
      listener();
    }
  }
}
