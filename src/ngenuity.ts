import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

window.addEventListener("DOMContentLoaded", async () => {
  const banner = document.querySelector<HTMLElement>("#ngenuity-banner")!;
  const show = (running: boolean) => (banner.hidden = !running);
  await listen<boolean>("ngenuity-running", (e) => show(e.payload));
  show(await invoke<boolean>("ngenuity_running"));
});
