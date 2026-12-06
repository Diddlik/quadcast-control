import { t } from "./i18n";

const errorBanner = () => document.querySelector<HTMLElement>("#error-banner")!;

/** Shows a failed command's error ({ kind, detail }) in the error banner, translated with the key prefix. */
export function showError(prefix: string, e: unknown) {
  const err = e as { kind: string; detail?: unknown };
  errorBanner().textContent = t(prefix + err.kind) + (err.detail ? ` (${err.detail})` : "");
  errorBanner().hidden = false;
}

export const hideError = () => (errorBanner().hidden = true);

/** Asks for a name in the name dialog; resolves to the trimmed name, or null when cancelled. */
export function askName(titleKey: string, initial: string): Promise<string | null> {
  const dialog = document.querySelector<HTMLDialogElement>("#name-dialog")!;
  const input = dialog.querySelector<HTMLInputElement>("#name-dialog-input")!;
  dialog.querySelector("#name-dialog-title")!.textContent = t(titleKey);
  input.value = initial;
  dialog.returnValue = "";
  dialog.showModal();
  input.select();
  return new Promise((resolve) =>
    dialog.addEventListener("close", () => resolve(dialog.returnValue === "ok" ? input.value.trim() : null), {
      once: true,
    }),
  );
}

/** Runs a menu item's action and closes the menu it sits in. */
export function onMenuItem(button: HTMLElement, action: () => void) {
  button.addEventListener("click", () => {
    button.closest<HTMLElement>("[popover]")?.hidePopover();
    action();
  });
}
