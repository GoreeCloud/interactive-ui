/** Why an operation was refused, with a stable `code`. */
export class InteractiveUIError extends Error {
  override readonly name = "InteractiveUIError";
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.code = code;
  }
}

interface Exports {
  readonly memory: WebAssembly.Memory;
  iui_open(): number;
  iui_input(length: number): number;
  iui_call(handle: number): number;
  iui_output(): number;
}

/** Sends JSON commands to the WebAssembly module. */
export class Bridge {
  readonly #exports: Exports;
  readonly #handle: number;
  readonly #encoder = new TextEncoder();
  readonly #decoder = new TextDecoder("utf-8", { fatal: true });
  #broken = false;

  constructor(instance: WebAssembly.Instance) {
    this.#exports = instance.exports as unknown as Exports;
    this.#handle = this.#exports.iui_open();
  }

  call<T>(command: { readonly op: string } & Record<string, unknown>): T {
    if (this.#broken) {
      throw new InteractiveUIError("stopped", "InteractiveUI stopped after an internal error");
    }
    const bytes = this.#encoder.encode(JSON.stringify(command));
    let reply: { ok: T } | { error: { code: string; message: string } };
    try {
      const { memory } = this.#exports;
      const input = this.#exports.iui_input(bytes.length);
      new Uint8Array(memory.buffer, input, bytes.length).set(bytes);
      const length = this.#exports.iui_call(this.#handle);
      // The buffer is looked up again because the call may have grown it.
      const output = new Uint8Array(memory.buffer, this.#exports.iui_output(), length);
      reply = JSON.parse(this.#decoder.decode(output)) as typeof reply;
    } catch (cause) {
      // A trap leaves the module in an unknown state, so it is not used again.
      this.#broken = true;
      throw new InteractiveUIError("stopped", `InteractiveUI stopped: ${String(cause)}`);
    }
    if ("error" in reply) {
      throw new InteractiveUIError(reply.error.code, reply.error.message);
    }
    return reply.ok;
  }
}
