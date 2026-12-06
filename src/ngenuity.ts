import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

window.addEventListener("DOMContentLoaded", async () => {
  const banner = document.querySelector<HTMLElement>("#ngenuity-banner")!;
  const show = (running: boolean) => (banner.hidden = !running);
  show(await invoke<boolean>("ngenuity_running"));
  listen<boolean>("ngenuity-running", (e) => show(e.payload));
});
