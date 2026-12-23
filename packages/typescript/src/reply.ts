import type { Bridge } from "./bridge.js";
import { Interface, type OpenOptions } from "./interface.js";

/** A piece of a model's reply, in order. */
export type ReplyPart =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "interface"; readonly ui: Interface };

type Piece =
  | { readonly text: string }
  | { readonly start: true }
  | { readonly source: string }
  | { readonly end: true };

/**
 * A model's reply, separated into text and interfaces while it arrives.
 *
 * Draw `parts()` in order: text as Markdown, interfaces with your renderer.
 * Interfaces stand in code blocks marked `iui`, as `guide` tells the model.
 */
export class Reply {
  readonly #bridge: Bridge;
  readonly #options: Omit<OpenOptions, "id">;
  readonly #handle: number;
  readonly #listeners = new Set<() => void>();
  #parts: readonly ReplyPart[] = [];
  #half = "";
  #closed = false;

  /** @internal Use `InteractiveUI.readReply`. */
  constructor(bridge: Bridge, options: Omit<OpenOptions, "id">) {
    this.#bridge = bridge;
    this.#options = options;
    this.#handle = bridge.call({ op: "reply.open" });
  }

  /** The same list until a part is added or text grows. */
  parts = (): readonly ReplyPart[] => this.#parts;

  /** Be told when `parts` changes. Interfaces report their own changes. */
  subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  /** Add text as it arrives. */
  push(text: string): void {
    // A character outside the basic range can be split between two pieces.
    const all = this.#half + text;
    const last = all.charCodeAt(all.length - 1);
    const split = last >= 0xd800 && last <= 0xdbff;
    this.#half = split ? all.slice(-1) : "";
    this.#take({ op: "reply.push", text: (split ? all.slice(0, -1) : all).replace(/\p{Surrogate}/gu, "\ufffd") });
  }

  /** Say that the reply is complete. */
  end(): void {
    this.#take({ op: "reply.end" });
  }

  /** Read a stream to its end. */
  async consume(source: AsyncIterable<string>): Promise<void> {
    for await (const text of source) {
      if (this.#closed) {
        return;
      }
      this.push(text);
    }
    this.end();
  }

  /** Release every interface of this reply. What was shown stays readable. */
  close(): void {
    if (!this.#closed) {
      this.#closed = true;
      this.#listeners.clear();
      for (const part of this.#parts) {
        if (part.kind === "interface") {
          part.ui.close();
        }
      }
      this.#bridge.call({ op: "reply.close", handle: this.#handle });
    }
  }

  #take(command: { op: string; text?: string }): void {
    if (this.#closed) {
      return;
    }
    const parts = [...this.#parts];
    const waiting: (() => void)[] = [];
    for (const piece of this.#bridge.call<Piece[]>({ ...command, handle: this.#handle })) {
      const last = parts.at(-1);
      if ("text" in piece) {
        if (last?.kind === "text") {
          parts[parts.length - 1] = { kind: "text", text: last.text + piece.text };
        } else {
          parts.push({ kind: "text", text: piece.text });
        }
      } else if ("start" in piece) {
        parts.push({ kind: "interface", ui: new Interface(this.#bridge, this.#options) });
      } else if (last?.kind === "interface") {
        const { ui } = last;
        waiting.push("source" in piece ? () => ui.push(piece.source) : () => ui.end());
      }
    }
    const changed = parts.length !== this.#parts.length || parts.at(-1) !== this.#parts.at(-1);
    this.#parts = parts;
    // Listeners of an interface can then already find it in `parts`.
    for (const step of waiting) {
      step();
    }
    if (changed) {
      for (const listener of [...this.#listeners]) {
        listener();
      }
    }
  }
}
