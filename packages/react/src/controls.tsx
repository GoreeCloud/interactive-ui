import type { ViewNode } from "@goreecloud/interactive-ui";
import { useState, type ReactElement, type ReactNode } from "react";
import { format, show, useRender } from "./context.js";
import { classes } from "./theme.js";

interface Props {
  readonly node: ViewNode;
}

function numeric(value: unknown): number | undefined {
  return typeof value === "number" ? value : undefined;
}

function stepOf(node: ViewNode): number | "any" {
  const step = numeric(node.props["step"]);
  if (step !== undefined && step > 0) {
    return step;
  }
  return node.valueType === "integer" ? 1 : "any";
}

function Field(props: {
  readonly node: ViewNode;
  readonly id: string;
  readonly error: string | null;
  readonly aside?: ReactNode;
  readonly children: ReactNode;
}): ReactElement {
  const context = useRender();
  const { node, id, error } = props;
  const unit = show(node, "unit", context);
  return (
    <div className={classes("iui-field", context.theme.field)}>
      <label htmlFor={id} className="iui-label">
        <span>
          {show(node, "label", context)}
          {unit !== "" && <span className="iui-unit"> ({unit})</span>}
        </span>
        {props.aside}
      </label>
      {props.children}
      <span id={`${id}-error`} role="alert" className={classes("iui-error", context.theme.fieldError)}>
        {error}
      </span>
    </div>
  );
}

function describe(id: string, error: string | null) {
  return error === null ? {} : { "aria-invalid": true, "aria-describedby": `${id}-error` };
}

export function TextInput({ node }: Props): ReactElement {
  const context = useRender();
  const [error, setError] = useState<string | null>(null);
  const id = `${context.prefix}-${node.id}`;
  return (
    <Field node={node} id={id} error={error}>
      <input
        id={id}
        type="text"
        className={classes("iui-input", context.theme.input)}
        value={format(node.value, context)}
        placeholder={show(node, "placeholder", context)}
        maxLength={numeric(node.props["maxLength"])}
        disabled={!node.enabled}
        autoComplete="off"
        onChange={(e) => setError(context.input(node, e.currentTarget.value))}
        {...describe(id, error)}
      />
    </Field>
  );
}

export function NumberInput({ node }: Props): ReactElement {
  const context = useRender();
  // What is being typed, while it differs from the accepted value: "", "-"
  // and "1." are steps on the way to a number and must not be overwritten.
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const id = `${context.prefix}-${node.id}`;
  const change = (text: string, incomplete: boolean) => {
    setDraft(text);
    if (text === "" || incomplete) {
      setError(context.messages.notANumber);
      return;
    }
    setError(context.input(node, Number(text)));
  };
  return (
    <Field node={node} id={id} error={error}>
      <input
        id={id}
        type="number"
        inputMode={node.valueType === "integer" ? "numeric" : "decimal"}
        className={classes("iui-input", context.theme.input)}
        value={draft ?? String(node.value ?? "")}
        min={numeric(node.props["min"])}
        max={numeric(node.props["max"])}
        step={stepOf(node)}
        disabled={!node.enabled}
        onChange={(e) => change(e.currentTarget.value, e.currentTarget.validity.badInput)}
        onBlur={() => {
          // Leaving the field shows the value that is actually in use.
          setDraft(null);
          setError(null);
        }}
        {...describe(id, error)}
      />
    </Field>
  );
}

export function Slider({ node }: Props): ReactElement {
  const context = useRender();
  const [error, setError] = useState<string | null>(null);
  const id = `${context.prefix}-${node.id}`;
  const unit = show(node, "unit", context);
  const value = format(node.value, context);
  return (
    <Field
      node={{ ...node, props: { ...node.props, unit: "" } }}
      id={id}
      error={error}
      aside={
        // Hidden from screen readers, which hear it from the slider itself.
        <span aria-hidden="true" className={classes("iui-value", context.theme.rangeValue)}>
          {value}
          {unit !== "" && ` ${unit}`}
        </span>
      }
    >
      <input
        id={id}
        type="range"
        className={classes("iui-range", context.theme.range)}
        value={numeric(node.value) ?? 0}
        min={numeric(node.props["min"])}
        max={numeric(node.props["max"])}
        step={stepOf(node)}
        disabled={!node.enabled}
        aria-valuetext={unit === "" ? undefined : `${value} ${unit}`}
        onChange={(e) => setError(context.input(node, e.currentTarget.valueAsNumber))}
        {...describe(id, error)}
      />
    </Field>
  );
}

export function Switch({ node }: Props): ReactElement {
  const context = useRender();
  return (
    <label className={classes("iui-switch", context.theme.switch)}>
      <input
        type="checkbox"
        role="switch"
        checked={node.value === true}
        disabled={!node.enabled}
        onChange={(e) => context.input(node, e.currentTarget.checked)}
      />
      <span>{show(node, "label", context)}</span>
    </label>
  );
}

export function Select({ node }: Props): ReactElement {
  const context = useRender();
  const [error, setError] = useState<string | null>(null);
  const id = `${context.prefix}-${node.id}`;
  const given = node.props["options"];
  const options = Array.isArray(given) ? given : [];
  // Options are chosen by position, so that numbers stay numbers. The current
  // value may not be offered; it is then shown but cannot be chosen again.
  const current = options.indexOf(node.value);
  return (
    <Field node={node} id={id} error={error}>
      <select
        id={id}
        className={classes("iui-input", context.theme.select)}
        value={current}
        disabled={!node.enabled}
        onChange={(e) => setError(context.input(node, options[Number(e.currentTarget.value)]))}
        {...describe(id, error)}
      >
        {current < 0 && (
          <option value={-1} disabled>
            {format(node.value, context)}
          </option>
        )}
        {options.map((option, i) => (
          <option key={i} value={i}>
            {format(option, context)}
          </option>
        ))}
      </select>
    </Field>
  );
}

export function Button({ node }: Props): ReactElement {
  const context = useRender();
  const [error, setError] = useState<string | null>(null);
  const { theme } = context;
  const tone = node.props["tone"];
  return (
    <div className="iui-button">
      <button
        type="button"
        className={classes(
          theme.button,
          tone === "neutral" && theme.buttonNeutral,
          tone === "danger" && theme.buttonDanger,
        )}
        data-tone={tone}
        disabled={!node.enabled}
        onClick={() => setError(context.press(node))}
      >
        {show(node, "label", context)}
      </button>
      <span role="alert" className={classes("iui-error", theme.fieldError)}>
        {error}
      </span>
    </div>
  );
}
