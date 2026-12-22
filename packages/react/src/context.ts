import type { Value, ViewNode } from "@goreecloud/interactive-ui";
import { createContext, useContext } from "react";
import { english, type Messages } from "./messages.js";
import { plain, type Theme } from "./theme.js";

/** What a component needs besides its own node. */
export interface RenderContext {
  readonly theme: Theme;
  readonly messages: Messages;
  /** Level for each heading and section, by component id. */
  readonly headingLevels: ReadonlyMap<string, number>;
  /** Prefix that makes element ids unique on the page. */
  readonly prefix: string;
  readonly number: Intl.NumberFormat;
  /** Pass on what the user did. Returns why it was refused, if it was. */
  readonly input: (node: ViewNode, value: Value) => string | null;
  readonly press: (node: ViewNode) => string | null;
}

export const Context = createContext<RenderContext>({
  theme: plain,
  messages: english,
  headingLevels: new Map(),
  prefix: "iui",
  number: new Intl.NumberFormat(),
  input: () => null,
  press: () => null,
});

export function useRender(): RenderContext {
  return useContext(Context);
}

/** Display a value the way the page's language expects. */
export function format(value: Value | undefined, context: RenderContext): string {
  switch (typeof value) {
    case "number":
      return context.number.format(value);
    case "boolean":
      return value ? context.messages.yes : context.messages.no;
    case "string":
      return value;
    case "undefined":
      return "";
    default:
      return value.map((v) => format(v, context)).join(", ");
  }
}

/** A property as text, or the reason it has none. */
export function show(node: ViewNode, name: string, context: RenderContext): string {
  const reason = node.unavailable?.[name];
  return reason === undefined
    ? format(node.props[name], context)
    : context.messages.unavailable(reason);
}
