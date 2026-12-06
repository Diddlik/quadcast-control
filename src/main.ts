import { invoke } from "@tauri-apps/api/core";

type Lang = "de" | "en";

interface Ui {
  /** The user's choice; null follows the system language. */
  language: Lang | null;
  lang: Lang;
  strings: Record<string, string>;
}

function render(ui: Ui) {
  document.documentElement.lang = ui.lang;
  document.querySelectorAll<HTMLElement>("[data-i18n]").forEach((el) => {
    el.textContent = ui.strings[el.dataset.i18n!] ?? "";
  });
  document.querySelector<HTMLSelectElement>("#language")!.value = ui.language ?? "";
}

window.addEventListener("DOMContentLoaded", async () => {
  render(await invoke<Ui>("get_ui"));
  document.querySelector<HTMLSelectElement>("#language")!.addEventListener("change", async (e) => {
    const value = (e.target as HTMLSelectElement).value;
    render(await invoke<Ui>("set_language", { language: value || null }));
  });
});
