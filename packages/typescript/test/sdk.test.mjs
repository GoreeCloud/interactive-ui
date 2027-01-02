import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ActionHost, InteractiveUIError, load, UnknownOutcomeError } from "../dist/index.js";

const bytes = readFileSync(new URL("../dist/interactive-ui.wasm", import.meta.url));
const iui = await load(bytes);

const SOURCE = `interface A version "1" {
  state { n: integer = 1 }
  view { Slider("N", id: "n", bind: n, min: 0, max: 9) Button("Go", id: "go", action: go) }
  action go { request("svc.run", count: n) }
}`;

function open(options) {
  const ui = iui.open(options);
  ui.push(SOURCE);
  ui.end();
  return ui;
}

function broker(effect = "write") {
  const broker = iui.createBroker();
  broker.register({
    name: "svc.run",
    description: "Run the service",
    effect,
    params: { count: { type: "integer" } },
  });
  return broker;
}

const refused = (code) => (error) => error instanceof InteractiveUIError && error.code === code;

test("snapshots change only when the interface does", () => {
  const ui = open();
  let changes = 0;
  const stop = ui.subscribe(() => changes++);
  const first = ui.snapshot();
  assert.equal(ui.snapshot(), first);
  assert.deepEqual(ui.input("n", 1).changed, []);
  assert.equal(ui.snapshot(), first);
  ui.input("n", 5);
  assert.notEqual(ui.snapshot(), first);
  assert.equal(first.view[0].value, 1);
  assert.equal(ui.snapshot().view[0].value, 5);
  assert.throws(() => ui.input("n", 50), refused("invalid-value"));
  assert.throws(() => ui.input("n", NaN), refused("invalid-command"));
  assert.equal(changes, 1);
  stop();
  ui.input("n", 6);
  assert.equal(changes, 1);
});

test("saved input moves to a new instance without its permissions", () => {
  const gate = broker();
  const ui = open();
  gate.grant({ instance: ui.id, action: "svc.run", expiresAt: 1_000 });
  ui.input("n", 7);
  const [document, saved] = [ui.document(), ui.saveInput()];
  ui.close();

  const again = iui.restore(document);
  let changes = 0;
  again.subscribe(() => changes++);
  assert.deepEqual(again.restoreInput(saved), ["n"]);
  assert.equal(again.snapshot().view[0].value, 7);
  assert.deepEqual(again.restoreInput(saved), []);
  assert.equal(changes, 1);
  const [request] = again.press("go").requests;
  assert.equal(request.instance, again.id);
  assert.notEqual(request.instance, ui.id);
  assert.throws(() => gate.submit(request, request.revision, 1), refused("not-granted"));
  assert.throws(() => iui.open().saveInput(), refused("incomplete"));
});

test("a stream shows components early and accepts input only at the end", async () => {
  const ui = iui.open();
  const seen = [];
  async function* chunks() {
    for (let i = 0; i < SOURCE.length; i += 7) {
      yield SOURCE.slice(i, i + 7);
      seen.push(ui.snapshot().view.length);
      assert.throws(() => ui.press("go"), refused("incomplete"));
    }
  }
  assert.equal(await ui.consume(chunks()), "ready");
  assert.ok(seen.includes(1) && seen.includes(2));
  assert.equal(ui.press("go").requests.length, 1);
});

test("text outside the basic plane survives any split", () => {
  const ui = iui.open();
  const source = `interface A version "1" { view { Text("😀 مرحبا") } }`;
  for (const character of source) ui.push(character);
  ui.end();
  assert.equal(ui.text(), "😀 مرحبا\n");
});

test("closing releases the interface and keeps the last picture", () => {
  const ui = open();
  ui.close();
  ui.close();
  assert.equal(ui.snapshot().view.length, 2);
  assert.throws(() => ui.press("go"), refused("invalid-command"));
});

test("instances are independent and get different identities", () => {
  const [a, b] = [open(), open()];
  assert.notEqual(a.id, b.id);
  a.input("n", 9);
  assert.equal(b.snapshot().view[0].value, 1);
});

test("an approved request runs once with its receipt", async () => {
  const ui = open();
  const gate = broker();
  const runs = [];
  const host = new ActionHost({
    broker: gate,
    confirm: async (preview) => {
      assert.equal(preview.description, "Run the service");
      assert.deepEqual(preview.params, { count: 1 });
      return true;
    },
    execute: async (permit) => {
      runs.push(permit.idempotencyKey);
      return "done";
    },
  });
  const [request] = ui.press("go").requests;
  const denied = await host.handle(request, () => 1);
  assert.deepEqual([denied.outcome, denied.code], ["denied", "not-granted"]);

  gate.grant({ instance: ui.id, action: "svc.run", expiresAt: Date.now() + 60_000 });
  const first = await host.handle(request, () => 1);
  assert.equal(first.receipt.result, "succeeded");
  assert.equal(first.receipt.value, "done");
  const second = await host.handle(request, () => 1);
  assert.deepEqual(second, first);
  assert.deepEqual(runs, [`${ui.id}:1`]);
});

test("declined, revoked, replaced and expired requests never run", async () => {
  const cases = {
    declined: { confirm: async () => false, expected: "declined" },
    revoked: { during: (gate, ui) => gate.revoke(ui.id, "svc.run"), expected: "not-granted" },
    replaced: { revision: () => 2, expected: "stale-revision" },
    expired: { expiresAt: 1, expected: "expired" },
  };
  for (const [name, c] of Object.entries(cases)) {
    const ui = open();
    const gate = broker("destructive");
    gate.grant({ instance: ui.id, action: "svc.run", expiresAt: c.expiresAt ?? Date.now() + 60_000 });
    const host = new ActionHost({
      broker: gate,
      confirm:
        c.confirm ??
        (async () => {
          c.during?.(gate, ui);
          return true;
        }),
      execute: async () => assert.fail(`${name} ran`),
    });
    const [request] = ui.press("go").requests;
    const result = await host.handle(request, c.revision ?? (() => 1));
    assert.equal(result.code ?? result.outcome, c.expected, name);
  }
});

test("failures and unknown outcomes are told apart", async () => {
  for (const [error, expected] of [
    [new Error("refused"), "failed"],
    [new UnknownOutcomeError("timed out"), "unknown"],
  ]) {
    const ui = open();
    const gate = broker("read");
    gate.grant({ instance: ui.id, action: "svc.run", expiresAt: Date.now() + 60_000 });
    let runs = 0;
    const host = new ActionHost({
      broker: gate,
      confirm: async () => assert.fail("reads are not confirmed"),
      execute: async () => {
        runs++;
        throw error;
      },
    });
    const [request] = ui.press("go").requests;
    for (let i = 0; i < 2; i++) {
      const { receipt } = await host.handle(request, () => 1);
      assert.deepEqual([receipt.result, receipt.reason], [expected, error.message]);
    }
    assert.equal(runs, 1);
  }
});

test("an unusable return value does not hide a success", async () => {
  for (const value of [undefined, null, { id: 1 }, NaN, 2 ** 60]) {
    const ui = open();
    const gate = broker("read");
    gate.grant({ instance: ui.id, action: "svc.run", expiresAt: Date.now() + 60_000 });
    const host = new ActionHost({
      broker: gate,
      confirm: async () => false,
      execute: async () => value,
    });
    const { receipt } = await host.handle(ui.press("go").requests[0], () => 1);
    assert.deepEqual([receipt.result, receipt.value], ["succeeded", true]);
  }
});

test("loading reports a missing file", async () => {
  await assert.rejects(load(new Response("", { status: 404 })), /404/);
  assert.ok((await load(new Response(bytes))).components.length >= 20);
});

test("a reply shows text at once and keeps its interfaces", async () => {
  const reply = iui.readReply();
  let told = 0;
  reply.subscribe(() => told++);
  const [first, second] = "\u{1f600}";
  reply.push(`Try ${"\u{1f600}"[0]}`);
  assert.deepEqual(reply.parts(), [{ kind: "text", text: "Try " }]);
  assert.equal(second, undefined);
  assert.ok(first);
  reply.push(`${"\u{1f600}"[1]}\n\`\`\`iui\ninterface A version "1" { state { n: integer = 1 } view { `);
  assert.deepEqual(reply.parts()[0], { kind: "text", text: "Try \u{1f600}\n" });
  const { ui } = reply.parts()[1];
  assert.equal(ui.status, "loading");
  const before = told;
  reply.push('Slider("N", id: "n", bind: n, min: 0, max: 9) } }\n');
  assert.equal(told, before, "the interface reports its own changes");
  reply.push("```\nDone");
  assert.equal(ui.status, "ready");
  ui.input("n", 5);
  reply.end();
  assert.deepEqual(reply.parts()[2], { kind: "text", text: "Done" });
  reply.close();
  reply.push("ignored");
  assert.equal(reply.parts().length, 3);
  assert.equal(ui.snapshot().view[0].value, 5);

  const streamed = iui.readReply();
  await streamed.consume(
    (async function* () {
      yield "a\ud800b";
    })(),
  );
  assert.deepEqual(streamed.parts(), [{ kind: "text", text: "a\ufffdb" }]);
});

test("the guide follows the host", () => {
  const action = {
    name: "svc.run",
    description: "Run it",
    effect: "write",
    params: { count: { type: "integer" } },
  };
  const guide = iui.guide({ components: ["Text", "Button"], actions: [action] });
  assert.match(guide, /`request\("svc.run", count: integer\)`: Run it/);
  assert.ok(guide.includes("- `Text(text)`") && !guide.includes("- `Slider("));
  assert.ok(iui.guide().includes("- `Slider(") && iui.guide().includes("None are available"));
  assert.throws(() => iui.guide({ components: ["Nope"] }), { code: "invalid-command" });
});
