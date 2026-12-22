import assert from "node:assert/strict";
import { test } from "node:test";
import { headingLevels } from "../dist/headings.js";

const heading = (id, level) => ({ id, component: "Heading", props: level ? { level } : {} });
const section = (id, ...children) => ({ id, component: "Section", props: {}, children });
const levels = (view, first = 2) => Object.fromEntries(headingLevels(view, first));

test("levels follow the author when they are in order", () => {
  assert.deepEqual(levels([heading("a"), heading("b", 2), heading("c", 3), heading("d", 2)]), {
    a: 2,
    b: 3,
    c: 4,
    d: 3,
  });
});

test("no level is skipped", () => {
  assert.deepEqual(levels([heading("a", 3), heading("b", 6), heading("c", 1)]), { a: 2, b: 3, c: 2 });
});

test("sections nest", () => {
  const view = [heading("a"), section("s", heading("t"), section("u", heading("v"))), section("w")];
  assert.deepEqual(levels(view), { a: 2, s: 3, t: 4, u: 5, v: 6, w: 3 });
  assert.deepEqual(levels([section("s", heading("t"))]), { s: 2, t: 3 });
});

test("levels stay between 1 and 6", () => {
  assert.deepEqual(levels([heading("a", -5), heading("b", 99)], 1), { a: 1, b: 2 });
  assert.deepEqual(levels([heading("a"), heading("b", 2)], 6), { a: 6, b: 6 });
});
