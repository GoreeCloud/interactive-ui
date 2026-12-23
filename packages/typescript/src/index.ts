/**
 * Run InteractiveUI interfaces in browsers and Node.
 *
 * ```ts
 * const iui = await load(fetch("/interactive-ui.wasm"));
 * const ui = iui.open();
 * ui.push(sourceText);
 * ui.end();
 * ui.snapshot().view; // components to draw
 * ```
 */
import { Broker } from "./actions.js";
import { Bridge } from "./bridge.js";
import { Interface, type OpenOptions } from "./interface.js";
import { Reply } from "./reply.js";
import { wire } from "./wire.js";
import type { ActionDefinition } from "./types.js";

export * from "./actions.js";
export { InteractiveUIError } from "./bridge.js";
export { Interface, type OpenOptions } from "./interface.js";
export { Reply, type ReplyPart } from "./reply.js";
export type * from "./types.js";

/** What a component accepts, for guiding a model or checking a renderer. */
export interface ComponentInfo {
  readonly name: string;
  readonly role: string;
  readonly props: readonly {
    readonly name: string;
    readonly accepts: string;
    readonly required: boolean;
    readonly positional: boolean;
  }[];
  readonly binds: boolean;
  readonly action: boolean;
  readonly children: boolean;
}

export interface GuideOptions {
  /** As in `OpenOptions`. All standard components by default. */
  readonly components?: readonly string[];
  readonly actions?: readonly ActionDefinition[];
}

/** A loaded copy of the runtime. */
export class InteractiveUI {
  readonly version: string;
  readonly protocol: string;
  readonly components: readonly ComponentInfo[];
  readonly #bridge: Bridge;

  /** @internal Use `load`. */
  constructor(bridge: Bridge) {
    this.#bridge = bridge;
    const about = bridge.call<{ version: string; protocol: string; components: ComponentInfo[] }>({
      op: "about",
    });
    this.version = about.version;
    this.protocol = about.protocol;
    this.components = about.components;
  }

  /** Start an interface whose source will arrive with `push`. */
  open(options: OpenOptions = {}): Interface {
    return new Interface(this.#bridge, options);
  }

  /** Open canonical JSON. Throws `InteractiveUIError` if it is not valid. */
  restore(document: string, options: OpenOptions = {}): Interface {
    return new Interface(this.#bridge, options, document);
  }

  /**
   * Instructions that teach a language model to write interfaces, for its
   * system message. Name the components you can draw and the actions you will
   * really grant. Without actions, the model is told that there are none.
   */
  guide(options: GuideOptions = {}): string {
    return this.#bridge.call({
      op: "guide",
      components: options.components,
      actions: options.actions?.map(wire),
    });
  }

  /** Separate a model's reply into text and interfaces while it arrives. */
  readReply(options: Omit<OpenOptions, "id"> = {}): Reply {
    return new Reply(this.#bridge, options);
  }

  createBroker(): Broker {
    return new Broker(this.#bridge);
  }
}

/**
 * Load the runtime from `interactive-ui.wasm`. Give a response from the host's
 * own server, the bytes, or a compiled module. Nothing else is fetched.
 */
export async function load(
  source: Response | Promise<Response> | BufferSource | WebAssembly.Module,
): Promise<InteractiveUI> {
  const given = await source;
  let module: WebAssembly.Module;
  if (given instanceof WebAssembly.Module) {
    module = given;
  } else if (typeof Response !== "undefined" && given instanceof Response) {
    if (!given.ok) {
      throw new Error(`Loading InteractiveUI failed with status ${given.status}`);
    }
    // Not the streaming form, which fails when a server sends another type.
    module = await WebAssembly.compile(await given.arrayBuffer());
  } else {
    module = await WebAssembly.compile(given as BufferSource);
  }
  return new InteractiveUI(new Bridge(await WebAssembly.instantiate(module, {})));
}
