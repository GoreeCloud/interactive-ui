/**
 * Class names from the host's design system for each part of an interface.
 * The renderer adds its own `iui-` classes for layout; appearance is the
 * host's.
 */
export interface Theme {
  readonly root?: string;
  readonly heading?: string;
  readonly sectionTitle?: string;
  readonly metric?: string;
  readonly status?: string;
  readonly alert?: string;
  readonly progress?: string;
  readonly field?: string;
  readonly fieldError?: string;
  readonly input?: string;
  readonly select?: string;
  readonly range?: string;
  readonly rangeValue?: string;
  readonly switch?: string;
  readonly button?: string;
  /** Added to `button` for a neutral tone. */
  readonly buttonNeutral?: string;
  /** Added to `button` for a danger tone. */
  readonly buttonDanger?: string;
  readonly tableWrap?: string;
  readonly table?: string;
  readonly dialog?: string;
  readonly dialogActions?: string;
}

/** Browser defaults plus the layout in `styles.css`. */
export const plain: Theme = {};

/**
 * GoreeCloud UI 1.1. The host loads `@goreecloud/ui/tokens.css` and
 * `@goreecloud/ui/components.css`, puts the class `gc-app` on an element
 * around its app, and chooses the theme and accent.
 */
export const goreecloudUi: Theme = {
  heading: "gc-section-title",
  sectionTitle: "gc-heading",
  metric: "gc-metric",
  status: "gc-badge",
  alert: "gc-alert",
  progress: "gc-progress",
  field: "gc-field",
  fieldError: "gc-field__error",
  input: "gc-input",
  select: "gc-select",
  range: "gc-range",
  rangeValue: "gc-range-value",
  switch: "gc-switch",
  button: "gc-button",
  buttonNeutral: "gc-button--outline",
  buttonDanger: "gc-button--danger",
  tableWrap: "gc-table-wrap",
  table: "gc-table",
  dialog: "gc-dialog",
  dialogActions: "gc-dialog__actions",
};

export function classes(...names: (string | false | undefined)[]): string {
  return names.filter(Boolean).join(" ");
}
