import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

window.addEventListener("DOMContentLoaded", async () => {
  const status = document.createElement("p");
  status.id = "mute-status";
  status.dataset.i18n = "muted";
  document.querySelector("main")!.prepend(status);
  const show = (muted: boolean) => (status.hidden = !muted);
  show(await invoke<boolean>("get_muted"));
  listen<boolean>("mute-changed", (e) => show(e.payload));
});
