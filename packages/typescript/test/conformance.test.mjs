// The WebAssembly build must reproduce the shared fixtures exactly.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { load } from "../dist/index.js";

const root = new URL("../../../conformance/", import.meta.url);
const read = (path) => readFileSync(new URL(path, root), "utf8");
const list = (kind) =>
  readdirSync(new URL(kind, root))
    .filter((f) => f.endsWith(".iui"))
    .map((f) => f.slice(0, -4));
const iui = await load(readFileSync(new URL("../dist/interactive-ui.wasm", import.meta.url)));

for (const name of list("valid/")) {
  test(`valid/${name}`, () => {
    const source = read(`valid/${name}.iui`);
    const whole = iui.open({ strict: true });
    whole.push(source);
    assert.equal(whole.end(), "ready");
    assert.equal(whole.document(), read(`valid/${name}.json`));
    assert.equal(whole.text(), read(`valid/${name}.txt`));

    const streamed = iui.open({ strict: true });
    for (const character of source) {
      streamed.push(character);
    }
    streamed.end();
    assert.deepEqual(streamed.snapshot(), whole.snapshot());

    const restored = iui.restore(whole.document());
    assert.deepEqual(restored.snapshot().view, whole.snapshot().view);
  });
}

for (const name of list("invalid/")) {
  test(`invalid/${name}`, () => {
    const source = read(`invalid/${name}.iui`);
    const ui = iui.open({ strict: true });
    ui.push(source);
    assert.equal(ui.end(), "failed");
    const { code, line, column } = ui.snapshot().error;
    assert.equal(`// expect: ${code} ${line}:${column}`, source.split("\n")[0]);
  });
}

const summary = (reply) =>
  reply.parts().map((part) => {
    if (part.kind === "text") {
      return { text: part.text };
    }
    const { name, status, warnings, error } = part.ui.snapshot();
    return { interface: { name, status, warnings, error, text: part.ui.text() } };
  });
const replies = readdirSync(new URL("replies/", root)).filter((f) => f.endsWith(".md"));
assert.ok(replies.length >= 10);
for (const file of replies) {
  test(`replies/${file}`, () => {
    const expected = JSON.parse(read(`replies/${file.replace(".md", ".json")}`));
    const source = read(`replies/${file}`);
    for (const size of [1, 7, source.length]) {
      const reply = iui.readReply();
      for (let i = 0; i < source.length; i += size) {
        reply.push(source.slice(i, i + size));
      }
      reply.end();
      assert.deepEqual(summary(reply), expected);
    }
  });
}

const savedInput = JSON.parse(read("saved-input.json"));
assert.ok(savedInput.length > 20);
for (const { name, interface: file, saved, restored, refused } of savedInput) {
  test(`saved input: ${name}`, () => {
    const ui = iui.open({ strict: true });
    ui.push(read(`valid/${file}.iui`));
    ui.end();
    const before = ui.snapshot();
    if (refused) {
      assert.throws(() => ui.restoreInput(saved), { code: refused });
      assert.equal(ui.snapshot(), before);
    } else {
      assert.deepEqual(ui.restoreInput(saved), restored);
      assert.deepEqual(JSON.parse(ui.saveInput()), JSON.parse(saved));
    }
  });
}
