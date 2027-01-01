# InteractiveUI for TypeScript

Internal document revision: rev.3. External document version: 0.3.0. Last edited: 2027-01-01T23:28:54+00:00.

Runs InteractiveUI interfaces in browsers and Node. Not published yet; build it from this repository.

```ts
import { readFile } from "node:fs/promises";
import { load } from "@goreecloud/interactive-ui";

// In a browser: await load(fetch("/interactive-ui.wasm"))
const iui = await load(await readFile("interactive-ui.wasm"));

const ui = iui.open();
for await (const text of modelOutput) ui.push(text); // or: await ui.consume(modelOutput)
ui.end();

ui.snapshot().view;      // components to draw
ui.input("$1", 40);      // what the user entered
ui.press("reset");       // what the user pressed
ui.document();           // canonical JSON to store; reopen with iui.restore(json)
ui.saveInput();          // what the user changed; put back with ui.restoreInput(saved)
ui.close();
```

A rejected interface does not throw. `ui.status` becomes `failed`, `snapshot().error` says why, and what was accepted before still shows. Refused input throws an `InteractiveUIError` with a stable `code`.

Keep saved input next to the document or source it came from. It holds what the user wrote, but no permissions: a restored interface is a new instance, so grant again what it may do. `restoreInput` throws and changes nothing if the text does not fit.

## With an AI model

`guide` gives the instructions for the model, and `readReply` separates its answer into text and interfaces while it arrives:

```ts
const system = iui.guide({ actions: [restart] }); // leave actions out if you allow none
const reply = iui.readReply();
reply.subscribe(() => draw(reply.parts()));       // text as Markdown, `ui` with your renderer
await reply.consume(askModel({ system, question }));
```

Any model and provider will do. This package never contacts one.

## Actions outside the interface

`input` and `press` return `requests`. A request does nothing until you handle it:

```ts
import { ActionHost } from "@goreecloud/interactive-ui";

const broker = iui.createBroker();
broker.register({
  name: "service.restart",
  description: "Restart a service", // shown when confirming
  effect: "write",
  params: { service: { type: "string" } },
});
broker.grant({ instance: ui.id, action: "service.restart", expiresAt: Date.now() + 600_000 });

const host = new ActionHost({
  broker,
  confirm: (preview) => askInMyOwnDialog(preview),
  execute: async (permit) => restart(permit.params, permit.idempotencyKey),
});
for (const request of ui.press("restart").requests) {
  await host.handle(request, () => ui.revision);
}
```

Throw `UnknownOutcomeError` from `execute` if the effect may have happened. The service itself must still check who is asking.
