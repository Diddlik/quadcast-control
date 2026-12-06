import { invoke } from "@tauri-apps/api/core";
import "./audio";
import "./colors";
import "./mute";
import "./ngenuity";
import "./presets";
import "./profiles";
import "./update";
import { applyStrings } from "./i18n";

type Lang = "de" | "en";

interface Ui {
  /** The user's choice; null follows the system language. */
  language: Lang | null;
  lang: Lang;
  strings: Record<string, string>;
}

function render(ui: Ui) {
  document.documentElement.lang = ui.lang;
  applyStrings(ui.strings);
  document.querySelector<HTMLSelectElement>("#language")!.value = ui.language ?? "";
}

window.addEventListener("DOMContentLoaded", async () => {
  render(await invoke<Ui>("get_ui"));
  document.querySelector<HTMLSelectElement>("#language")!.addEventListener("change", async (e) => {
    const value = (e.target as HTMLSelectElement).value;
    render(await invoke<Ui>("set_language", { language: value || null }));
  });
  const autostart = document.querySelector<HTMLInputElement>("#autostart")!;
  autostart.checked = await invoke<boolean>("get_autostart");
  autostart.addEventListener("change", async () => {
    autostart.checked = await invoke<boolean>("set_autostart", { enabled: autostart.checked });
  });
});
