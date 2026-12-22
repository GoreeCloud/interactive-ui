import {
  ActionHost,
  load,
  type ActionRequest,
  type ActionResult,
  type InteractiveUI,
  type Interface,
} from "@goreecloud/interactive-ui";
import { goreecloudUi, InteractiveView, plain, useConfirmation } from "@goreecloud/interactive-ui-react";
import { useCallback, useEffect, useMemo, useState, type ReactElement } from "react";
import { createRoot } from "react-dom/client";

const SAMPLES = {
  "memory-calculator": "Memory calculator",
  "what-if": "Savings plan",
  trend: "Balance over time",
  "external-action": "Service controls",
  unsupported: "Flawed interface",
  language: "Language test",
  "text-only": "Text only",
};
type Sample = keyof typeof SAMPLES;

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Deliver text the way a model would, a few characters at a time. */
async function* trickle(source: string): AsyncGenerator<string> {
  for (let i = 0; i < source.length; i += 6) {
    yield source.slice(i, i + 6);
    await pause(12);
  }
}

function describe({ action }: ActionRequest, result: ActionResult): string {
  switch (result.outcome) {
    case "finished":
      return `${action}: ${result.receipt.result} (simulated)`;
    case "declined":
      return `${action}: you declined`;
    case "denied":
      return `${action}: denied, ${result.message}`;
  }
}

function App({ iui }: { readonly iui: InteractiveUI }): ReactElement {
  const [sample, setSample] = useState<Sample>("memory-calculator");
  const [styled, setStyled] = useState(true);
  const [allowed, setAllowed] = useState(true);
  const [source, setSource] = useState("");
  const [run, setRun] = useState({ streamed: false, count: 0 });
  const [ui, setUi] = useState<Interface | null>(null);
  const [log, setLog] = useState<readonly string[]>([]);
  const theme = styled ? goreecloudUi : plain;
  const { confirm, dialog } = useConfirmation({ theme: goreecloudUi });

  const broker = useMemo(() => {
    const broker = iui.createBroker();
    broker.register({
      name: "service.restart",
      description: "Restart a service",
      effect: "write",
      params: {
        service: { type: "string" },
        reason: { type: "string" },
        attempt: { type: "integer" },
      },
    });
    return broker;
  }, [iui]);

  // This example has no services, so the effect is simulated.
  const host = useMemo(
    () => new ActionHost({ broker, confirm, execute: () => pause(50).then(() => true) }),
    [broker, confirm],
  );

  useEffect(() => {
    let current = true;
    const next = iui.open();
    void (async () => {
      const text = await (await fetch(`samples/${sample}.iui`)).text();
      if (!current) return;
      setSource(text);
      setLog([]);
      setUi(next);
      if (run.streamed) {
        await next.consume(trickle(text));
      } else {
        next.push(text);
        next.end();
      }
    })();
    return () => {
      current = false;
      next.close();
      broker.forget(next.id);
    };
  }, [iui, broker, sample, run]);

  useEffect(() => {
    if (!ui) return;
    if (allowed) {
      broker.grant({ instance: ui.id, action: "service.restart", expiresAt: Date.now() + 3_600_000 });
    } else {
      broker.revoke(ui.id, "service.restart");
    }
  }, [broker, ui, allowed]);

  const onRequest = useCallback(
    async (request: ActionRequest) => {
      if (!ui) return;
      const result = await host.handle(request, () => ui.revision);
      setLog((entries) => [...entries, describe(request, result)]);
    },
    [host, ui],
  );

  return (
    <div className="app">
      <header>
        <h1>InteractiveUI example</h1>
        <p>An ordinary app that shows interfaces without AI, an account or a server. Everything is calculated in this page.</p>
      </header>
      <section className="app-controls" aria-label="Example settings">
        <div className="gc-field">
          <label htmlFor="sample">Interface</label>
          <select
            id="sample"
            className="gc-select"
            value={sample}
            onChange={(e) => setSample(e.currentTarget.value as Sample)}
          >
            {Object.entries(SAMPLES).map(([value, name]) => (
              <option key={value} value={value}>
                {name}
              </option>
            ))}
          </select>
        </div>
        <button
          type="button"
          className="gc-button gc-button--outline"
          onClick={() => setRun(({ count }) => ({ streamed: true, count: count + 1 }))}
        >
          Stream it
        </button>
        <label className="gc-switch">
          <input type="checkbox" role="switch" checked={styled} onChange={(e) => setStyled(e.currentTarget.checked)} />
          <span>GoreeCloud UI</span>
        </label>
        <label className="gc-switch">
          <input type="checkbox" role="switch" checked={allowed} onChange={(e) => setAllowed(e.currentTarget.checked)} />
          <span>Allow restarts</span>
        </label>
      </section>
      <main>{ui && <InteractiveView key={ui.id} ui={ui} theme={theme} onRequest={onRequest} />}</main>
      <section className="app-log" aria-label="Activity">
        <ul aria-label="Actions" aria-live="polite">
          {log.length === 0 ? <li>No actions requested yet.</li> : log.map((entry, i) => <li key={i}>{entry}</li>)}
        </ul>
        <details className="app-source">
          <summary>Source</summary>
          <pre tabIndex={0}>{source}</pre>
        </details>
      </section>
      {dialog}
    </div>
  );
}

const root = document.getElementById("app");
if (root) {
  const iui = await load(fetch("interactive-ui.wasm"));
  createRoot(root).render(<App iui={iui} />);
}
