import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n";

window.addEventListener("DOMContentLoaded", async () => {
  const status = document.querySelector<HTMLElement>("#mute-status")!;
  // null: the device has not reported yet (it only reports on a tap).
  const show = (muted: boolean | null) => {
    status.hidden = muted === false;
    status.classList.toggle("muted", muted === true);
    status.dataset.i18n = muted === null ? "muted_unknown" : "muted";
    status.textContent = t(status.dataset.i18n);
  };
  await listen<boolean | null>("mute-changed", (e) => show(e.payload));
  show(await invoke<boolean | null>("get_muted"));
});
