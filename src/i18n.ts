let strings: Record<string, string> = {};

/** Translated text for a key from the active locale. */
export const t = (key: string) => strings[key] ?? "";

/** Switches the locale and re-fills every element marked with `data-i18n`. */
export function applyStrings(next: Record<string, string>) {
  strings = next;
  document.querySelectorAll<HTMLElement>("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n!);
  });
}
