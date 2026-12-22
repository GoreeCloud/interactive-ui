import {
  InteractiveUIError,
  type ActionRequest,
  type Interface,
  type Outcome,
  type ViewNode,
} from "@goreecloud/interactive-ui";
import {
  useId,
  useMemo,
  useSyncExternalStore,
  type ComponentType,
  type ReactElement,
  type ReactNode,
} from "react";
import * as content from "./content.js";
import { Context, type RenderContext } from "./context.js";
import * as controls from "./controls.js";
import { headingLevels } from "./headings.js";
import { english, type Messages } from "./messages.js";
import { classes, plain, type Theme } from "./theme.js";

/** Draws one component. Use `useRender` for the theme and user events. */
export type NodeComponent = ComponentType<{
  readonly node: ViewNode;
  readonly children?: ReactNode;
}>;

const STANDARD: Readonly<Record<string, NodeComponent>> = {
  Text: content.Text,
  Heading: content.Heading,
  Row: content.Row,
  Column: content.Column,
  Section: content.Section,
  Metric: content.Metric,
  Progress: content.Progress,
  Status: content.Status,
  Warning: content.Warning,
  Table: content.Table,
  Chart: content.Chart,
  When: content.Group,
  Else: content.Group,
  Unsupported: content.Unsupported,
  TextInput: controls.TextInput,
  NumberInput: controls.NumberInput,
  Slider: controls.Slider,
  Switch: controls.Switch,
  Select: controls.Select,
  Button: controls.Button,
};

export interface InteractiveViewProps {
  readonly ui: Interface;
  /** Receives external actions. Without it they are ignored. */
  readonly onRequest?: (request: ActionRequest) => void;
  readonly theme?: Theme;
  /** Replaces or adds how components are drawn. */
  readonly components?: Readonly<Record<string, NodeComponent>>;
  readonly messages?: Messages;
  /** Level of the interface's main heading within the page. Default 2. */
  readonly headingLevel?: number;
  /** Language for numbers. Default: the browser's. */
  readonly locale?: string;
}

/** Draws an interface and passes on what the user does. */
export function InteractiveView(props: InteractiveViewProps): ReactElement {
  const { ui, onRequest, components, locale, theme = plain, messages = english, headingLevel = 2 } = props;
  const snapshot = useSyncExternalStore(ui.subscribe, ui.snapshot, ui.snapshot);
  const prefix = useId();

  const context = useMemo<RenderContext>(() => {
    const send = (event: () => Outcome): string | null => {
      let outcome: Outcome;
      try {
        outcome = event();
      } catch (error) {
        if (error instanceof InteractiveUIError) {
          return messages.refused(error.message);
        }
        throw error;
      }
      for (const request of outcome.requests) {
        onRequest?.(request);
      }
      return null;
    };
    return {
      theme,
      messages,
      headingLevels: headingLevels(snapshot.view, headingLevel),
      prefix,
      number: new Intl.NumberFormat(locale, { maximumFractionDigits: 6 }),
      input: (node, value) => send(() => ui.input(node.id, value)),
      press: (node) => send(() => ui.press(node.id)),
    };
  }, [ui, onRequest, theme, messages, snapshot.view, headingLevel, prefix, locale]);

  const draw = (nodes: readonly ViewNode[]): ReactNode =>
    nodes.map((node) => {
      const own = components && Object.hasOwn(components, node.component) && components[node.component];
      const standard = Object.hasOwn(STANDARD, node.component) && STANDARD[node.component];
      const Component = own || standard || content.Group;
      return (
        <Component key={node.id} node={node}>
          {node.children && draw(node.children)}
        </Component>
      );
    });

  return (
    <Context.Provider value={context}>
      <div
        className={classes("iui", theme.root)}
        aria-busy={snapshot.status === "loading"}
        data-status={snapshot.status}
      >
        {draw(snapshot.view)}
        {snapshot.status === "loading" && <p className="iui-text iui-unit">{messages.loading}</p>}
        {snapshot.status === "failed" && (
          <p role="alert" className="iui-text iui-failed">
            {messages.failed}
          </p>
        )}
      </div>
    </Context.Provider>
  );
}
