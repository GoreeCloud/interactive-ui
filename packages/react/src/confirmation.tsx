import type { Preview } from "@goreecloud/interactive-ui";
import { useCallback, useEffect, useId, useMemo, useRef, useState, type ReactElement } from "react";
import { Context, format, type RenderContext } from "./context.js";
import { english } from "./messages.js";
import { classes, plain, type Theme } from "./theme.js";

export interface ConfirmationText {
  readonly write: string;
  readonly destructive: string;
  /** Introduces the values, which the interface chose. */
  readonly details: string;
  readonly confirm: string;
  readonly cancel: string;
}

const ENGLISH: ConfirmationText = {
  write: "This will make a change outside this interface.",
  destructive: "This cannot be undone.",
  details: "Requested details",
  confirm: "Confirm",
  cancel: "Cancel",
};

interface Waiting {
  readonly preview: Preview;
  readonly answer: (approved: boolean) => void;
}

/**
 * A confirmation dialog owned by the host. Render `dialog` near the root of
 * the app, never inside an interface, and pass `confirm` to an `ActionHost`.
 * Requests that arrive together are asked one after another.
 */
export function useConfirmation(
  options: { readonly theme?: Theme; readonly text?: ConfirmationText } = {},
): { readonly confirm: (preview: Preview) => Promise<boolean>; readonly dialog: ReactElement | null } {
  const { theme = plain, text = ENGLISH } = options;
  const [queue, setQueue] = useState<readonly Waiting[]>([]);
  const waiting = useRef(queue);
  waiting.current = queue;

  const confirm = useCallback(
    (preview: Preview) =>
      new Promise<boolean>((answer) => setQueue((q) => [...q, { preview, answer }])),
    [],
  );
  // Nobody can answer once the host is gone, and silence is not approval.
  useEffect(() => () => waiting.current.forEach((w) => w.answer(false)), []);

  const first = queue[0];
  const dialog = first ? (
    <Dialog
      key={`${first.preview.instance}:${first.preview.sequence}`}
      preview={first.preview}
      theme={theme}
      text={text}
      onAnswer={(approved) => {
        setQueue((q) => q.filter((w) => w !== first));
        first.answer(approved);
      }}
    />
  ) : null;
  return { confirm, dialog };
}

function Dialog(props: {
  readonly preview: Preview;
  readonly theme: Theme;
  readonly text: ConfirmationText;
  readonly onAnswer: (approved: boolean) => void;
}): ReactElement {
  const { preview, theme, text } = props;
  const element = useRef<HTMLDialogElement>(null);
  const id = useId();
  const context = useMemo<RenderContext>(
    () => ({
      theme,
      messages: english,
      headingLevels: new Map(),
      prefix: id,
      number: new Intl.NumberFormat(),
      input: () => null,
      press: () => null,
    }),
    [theme, id],
  );
  useEffect(() => element.current?.showModal(), []);
  const params = Object.entries(preview.params);
  const destructive = preview.effect === "destructive";
  return (
    <Context.Provider value={context}>
      <dialog
        ref={element}
        className={classes("iui-dialog", theme.dialog)}
        aria-labelledby={`${id}-title`}
        aria-describedby={`${id}-effect`}
        onCancel={(e) => {
          e.preventDefault();
          props.onAnswer(false);
        }}
      >
        <h2 id={`${id}-title`} className={classes("iui-heading", theme.heading)}>
          {preview.description}
        </h2>
        <p id={`${id}-effect`} className="iui-text">
          {destructive ? text.destructive : text.write}
        </p>
        {params.length > 0 && (
          <>
            <h3 className={classes("iui-heading", theme.sectionTitle)}>{text.details}</h3>
            <dl className="iui-params">
              {params.map(([name, value]) => (
                <div key={name}>
                  <dt>{name}</dt>
                  <dd>{format(value, context)}</dd>
                </div>
              ))}
            </dl>
          </>
        )}
        <div className={classes("iui-actions", theme.dialogActions)}>
          {/* First, so that it has focus and Enter does not approve. */}
          <button type="button" className={classes(theme.button, theme.buttonNeutral)} onClick={() => props.onAnswer(false)}>
            {text.cancel}
          </button>
          <button
            type="button"
            className={classes(theme.button, destructive && theme.buttonDanger)}
            onClick={() => props.onAnswer(true)}
          >
            {text.confirm}
          </button>
        </div>
      </dialog>
    </Context.Provider>
  );
}
