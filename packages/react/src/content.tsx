import type { Value, ViewNode } from "@goreecloud/interactive-ui";
import { createElement, type ReactElement, type ReactNode } from "react";
import { format, show, useRender, type RenderContext } from "./context.js";
import { classes } from "./theme.js";

interface Props {
  readonly node: ViewNode;
  readonly children?: ReactNode;
}

type Tone = "info" | "success" | "warning" | "danger";
const SYMBOLS: Record<Tone, string> = { info: "i", success: "✓", warning: "!", danger: "✕" };
/** GoreeCloud UI's names for the same meanings. */
const KINDS: Record<Tone, string> = {
  info: "info",
  success: "positive",
  warning: "warning",
  danger: "negative",
};

function toneOf(node: ViewNode): Tone | null {
  const tone = node.props["tone"];
  return typeof tone === "string" && tone in SYMBOLS ? (tone as Tone) : null;
}

/** A shape and a spoken word, so that color is never the only signal. */
function ToneMark({ tone }: { readonly tone: Tone }): ReactElement {
  const { messages } = useRender();
  return (
    <span className="iui-tone" data-tone={tone}>
      <span aria-hidden="true">{SYMBOLS[tone]}</span>
      <span className="iui-hidden">{messages.tones[tone]}: </span>
    </span>
  );
}

export function Text({ node }: Props): ReactElement {
  return <p className="iui-text">{show(node, "text", useRender())}</p>;
}

export function Heading({ node }: Props): ReactElement {
  const context = useRender();
  return createElement(
    `h${context.headingLevels.get(node.id) ?? 2}`,
    { className: classes("iui-heading", context.theme.heading) },
    show(node, "text", context),
  );
}

export function Row({ children }: Props): ReactElement {
  return <div className="iui-row">{children}</div>;
}

export function Column({ children }: Props): ReactElement {
  return <div className="iui-column">{children}</div>;
}

export function Section({ node, children }: Props): ReactElement {
  const context = useRender();
  const id = `${context.prefix}-${node.id}-title`;
  return (
    <section aria-labelledby={id} className="iui-section">
      {createElement(
        `h${context.headingLevels.get(node.id) ?? 2}`,
        { id, className: classes("iui-heading", context.theme.sectionTitle) },
        show(node, "title", context),
      )}
      {children}
    </section>
  );
}

export function Metric({ node }: Props): ReactElement {
  const context = useRender();
  const tone = toneOf(node);
  const unit = node.unavailable?.["value"] === undefined ? show(node, "unit", context) : "";
  return (
    <div className={classes("iui-metric", context.theme.metric)} role="group">
      <span>{show(node, "label", context)}</span>
      <strong>
        {tone && <ToneMark tone={tone} />}
        {node.unavailable?.["value"] === undefined ? (
          show(node, "value", context)
        ) : (
          <span className="iui-unavailable">{show(node, "value", context)}</span>
        )}
        {unit !== "" && <span className="iui-unit"> {unit}</span>}
      </strong>
    </div>
  );
}

/**
 * A bar is approximate, so its amount needs few decimals. Rounds down, because
 * 99.96 of 100 is not complete.
 */
function shorten(value: number, max: number): number {
  return max < 10 || Math.abs(value) > 1e12 ? value : Math.floor(value * 10 + 1e-6) / 10;
}

export function Progress({ node }: Props): ReactElement {
  const context = useRender();
  const { value, max } = node.props;
  const label = show(node, "label", context);
  const usable = typeof value === "number" && typeof max === "number" && max > 0;
  const amount = usable
    ? context.messages.progress(format(shorten(value, max), context), format(max, context))
    : show(node, typeof value === "number" ? "max" : "value", context);
  const tone = toneOf(node);
  return (
    <div className="iui-progress">
      <div className="iui-label">
        <span>
          {tone && <ToneMark tone={tone} />}
          {label}
        </span>
        <span className="iui-value">{amount}</span>
      </div>
      {usable && (
        <progress
          className={context.theme.progress}
          value={Math.min(max, Math.max(0, value))}
          max={max}
          aria-label={label === "" ? amount : label}
          aria-valuetext={amount}
        />
      )}
    </div>
  );
}

export function Status({ node }: Props): ReactElement {
  const context = useRender();
  const tone = toneOf(node);
  return (
    <p role="status" className="iui-status">
      <span className={classes("iui-status-text", context.theme.status)} data-tone={tone ?? "neutral"}>
        {tone && <ToneMark tone={tone} />}
        {show(node, "text", context)}
      </span>
    </p>
  );
}

export function Warning({ node }: Props): ReactElement {
  const context = useRender();
  return (
    <div role="alert" className={classes("iui-warning", context.theme.alert)} data-kind={KINDS.warning}>
      <ToneMark tone="warning" />
      <span>{show(node, "text", context)}</span>
    </div>
  );
}

function rowsOf(value: Value | undefined): readonly (readonly Value[])[] {
  return Array.isArray(value) ? value.map((row) => (Array.isArray(row) ? row : [row])) : [];
}

function DataTable(props: {
  readonly label: string;
  readonly columns: readonly Value[];
  readonly rows: readonly (readonly Value[])[];
}): ReactElement {
  const context = useRender();
  return (
    // Focusable because a wide table scrolls sideways on a small screen.
    <div
      className={classes("iui-table", context.theme.tableWrap)}
      role="region"
      aria-label={props.label}
      tabIndex={0}
    >
      <table className={context.theme.table}>
        <thead>
          <tr>
            {props.columns.map((column, i) => (
              <th key={i} scope="col" data-numeric={typeof props.rows[0]?.[i] === "number"}>
                {format(column, context)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {props.rows.map((row, i) => (
            <tr key={i}>
              {row.map((cell, j) => (
                <td key={j} data-numeric={typeof cell === "number"}>
                  {format(cell, context)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function Table({ node }: Props): ReactElement {
  const context = useRender();
  const label = show(node, "label", context);
  const reason = node.unavailable?.["rows"] ?? node.unavailable?.["columns"];
  const { columns } = node.props;
  return (
    <figure className="iui-figure">
      <figcaption>{label}</figcaption>
      {reason === undefined ? (
        <DataTable
          label={label}
          columns={Array.isArray(columns) ? columns : []}
          rows={rowsOf(node.props["rows"])}
        />
      ) : (
        <p className="iui-text">{context.messages.unavailable(reason)}</p>
      )}
    </figure>
  );
}

interface Point {
  readonly label: string;
  readonly value: number;
}

function pointsOf(node: ViewNode, context: RenderContext): readonly Point[] | null {
  const { labels, values } = node.props;
  if (!Array.isArray(labels) || !Array.isArray(values)) {
    return null;
  }
  const points: Point[] = [];
  for (const [i, value] of values.entries()) {
    if (typeof value !== "number") {
      return null;
    }
    points.push({ label: format(labels[i], context), value });
  }
  return points;
}

/** Bars are drawn beside real text, so they stay readable at any width. */
function Bars({ points, unit }: { readonly points: readonly Point[]; readonly unit: string }): ReactElement {
  const context = useRender();
  const low = Math.min(0, ...points.map((p) => p.value));
  const high = Math.max(0, ...points.map((p) => p.value));
  const span = high - low || 1;
  return (
    <dl className="iui-bars">
      {points.map((point, i) => (
        <div key={i}>
          <dt>{point.label}</dt>
          <dd>
            <span className="iui-bar-track" aria-hidden="true">
              <span
                className="iui-bar"
                data-negative={point.value < 0}
                style={{
                  insetInlineStart: `${((Math.min(0, point.value) - low) / span) * 100}%`,
                  inlineSize: `${(Math.abs(point.value) / span) * 100}%`,
                }}
              />
            </span>
            <span className="iui-value">
              {format(point.value, context)}
              {unit !== "" && ` ${unit}`}
            </span>
          </dd>
        </div>
      ))}
    </dl>
  );
}

function Line({ points, unit }: { readonly points: readonly Point[]; readonly unit: string }): ReactElement {
  const context = useRender();
  const values = points.map((p) => p.value);
  const low = Math.min(...values);
  const high = Math.max(...values);
  const span = high - low || 1;
  const x = (i: number) => (points.length > 1 ? (i / (points.length - 1)) * 100 : 50);
  const y = (value: number) => 96 - ((value - low) / span) * 92;
  const path = points.map((p, i) => `${i === 0 ? "M" : "L"}${x(i)} ${y(p.value)}`).join("");
  const amount = (value: number) => format(value, context) + (unit === "" ? "" : ` ${unit}`);
  return (
    <>
      <div className="iui-line" aria-hidden="true">
        <div className="iui-line-scale">
          <span>{amount(high)}</span>
          <span>{low === high ? "" : amount(low)}</span>
        </div>
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" focusable="false">
          <path d={points.length > 1 ? path : `M0 ${y(low)}L100 ${y(low)}`} />
        </svg>
        <div className="iui-line-labels">
          <span>{points[0]?.label}</span>
          <span>{points.length > 1 ? points.at(-1)?.label : ""}</span>
        </div>
      </div>
      <details className="iui-data">
        <summary>{context.messages.showData}</summary>
        <DataTable
          label={context.messages.showData}
          columns={[context.messages.label, context.messages.value]}
          rows={points.map((p) => [p.label, p.value])}
        />
      </details>
    </>
  );
}

export function Chart({ node }: Props): ReactElement {
  const context = useRender();
  const points = pointsOf(node, context);
  const unit = show(node, "unit", context);
  let body: ReactNode;
  if (points === null) {
    const reason = node.unavailable?.["values"] ?? node.unavailable?.["labels"];
    body = (
      <p className="iui-text">
        {reason === undefined ? format(node.props["values"], context) : context.messages.unavailable(reason)}
      </p>
    );
  } else if (points.length > 0) {
    body = node.props["kind"] === "line" ? <Line points={points} unit={unit} /> : <Bars points={points} unit={unit} />;
  }
  return (
    <figure className="iui-figure">
      <figcaption>{show(node, "label", context)}</figcaption>
      {body}
    </figure>
  );
}

export function Group({ children }: Props): ReactElement {
  return <>{children}</>;
}

export function Unsupported({ node, children }: Props): ReactElement {
  const context = useRender();
  const text = show(node, "text", context);
  return (
    <div role="note" className="iui-note">
      {text !== "" && <p className="iui-text">{text}</p>}
      <p className="iui-text iui-unit">{context.messages.unsupported(show(node, "component", context))}</p>
      {children}
    </div>
  );
}
