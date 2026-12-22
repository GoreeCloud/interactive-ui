import type { ViewNode } from "@goreecloud/interactive-ui";

/**
 * Choose heading levels that fit the page. Authors, and models especially,
 * often start at level 2 or jump from 1 to 3, which leaves people who
 * navigate by headings looking for something that is not there. `first` is the
 * level of the topmost heading; no heading is more than one below the last.
 */
export function headingLevels(
  view: readonly ViewNode[],
  first: number,
): ReadonlyMap<string, number> {
  const levels = new Map<string, number>();
  let previous = first - 1;
  const place = (node: ViewNode, wanted: number, base: number): number => {
    const level = Math.min(6, Math.max(base, Math.min(wanted, previous + 1)));
    levels.set(node.id, level);
    previous = level;
    return level;
  };
  const walk = (nodes: readonly ViewNode[], base: number): void => {
    for (const node of nodes) {
      let inner = base;
      if (node.component === "Heading") {
        const given = node.props["level"];
        place(node, base + (typeof given === "number" ? Math.max(1, given) : 1) - 1, base);
      } else if (node.component === "Section") {
        inner = Math.min(6, place(node, base + 1, base) + 1);
      }
      walk(node.children ?? [], inner);
    }
  };
  walk(view, Math.min(6, Math.max(1, first)));
  return levels;
}
