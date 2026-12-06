import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n";

window.addEventListener("DOMContentLoaded", async () => {
  const hint = document.createElement("p");
  hint.id = "ngenuity-hint";
  hint.dataset.i18n = "ngenuity_running";
  hint.textContent = t("ngenuity_running");
  document.body.append(hint);
  const show = (running: boolean) => (hint.hidden = !running);
  show(await invoke<boolean>("ngenuity_running"));
  listen<boolean>("ngenuity-running", (e) => show(e.payload));
});
