import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

window.addEventListener("DOMContentLoaded", async () => {
  const status = document.querySelector<HTMLElement>("#mute-status")!;
  const show = (muted: boolean) => (status.hidden = !muted);
  show(await invoke<boolean>("get_muted"));
  listen<boolean>("mute-changed", (e) => show(e.payload));
});
