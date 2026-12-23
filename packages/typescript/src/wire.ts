import type { ActionDefinition } from "./types.js";

/** An action in the form the core reads. */
export function wire(action: ActionDefinition): Record<string, unknown> {
  const params = Object.entries(action.params ?? {}).map(([name, p]) => ({ name, ...p }));
  return { ...action, params };
}
