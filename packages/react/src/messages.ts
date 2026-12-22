/** Text the renderer adds. Replace it to translate. */
export interface Messages {
  readonly loading: string;
  readonly failed: string;
  readonly unavailable: (reason: string) => string;
  readonly unsupported: (component: string) => string;
  readonly refused: (reason: string) => string;
  readonly notANumber: string;
  readonly progress: (value: string, max: string) => string;
  readonly showData: string;
  readonly label: string;
  readonly value: string;
  readonly yes: string;
  readonly no: string;
  readonly tones: Readonly<Record<"info" | "success" | "warning" | "danger", string>>;
}

export const english: Messages = {
  loading: "Loading…",
  failed: "This part could not be loaded completely. It is shown for reading only.",
  unavailable: (reason) => `Not available: ${reason}`,
  unsupported: (component) => `${component} is not available here.`,
  refused: (reason) => `Not accepted: ${reason.replace(/^invalid value: /, "")}`,
  notANumber: "Enter a number",
  progress: (value, max) => `${value} of ${max}`,
  showData: "Show data",
  label: "Label",
  value: "Value",
  yes: "Yes",
  no: "No",
  tones: { info: "Information", success: "Success", warning: "Warning", danger: "Problem" },
};
