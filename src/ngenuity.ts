import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

window.addEventListener("DOMContentLoaded", async () => {
  const hint = document.createElement("p");
  hint.id = "ngenuity-hint";
  hint.textContent = "NGENUITY läuft. Solange es offen ist, sendet QuadCast Control keine Farben.";
  document.body.append(hint);
  const show = (running: boolean) => (hint.hidden = !running);
  show(await invoke<boolean>("ngenuity_running"));
  listen<boolean>("ngenuity-running", (e) => show(e.payload));
});
