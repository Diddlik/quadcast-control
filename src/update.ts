import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n";

interface Available {
  version: string;
  /** Installed programs update themselves; the portable exe only links to the release. */
  installable: boolean;
}

/** Update hint among the banners, hidden until an update is found. */
window.addEventListener("DOMContentLoaded", async () => {
  const hint = document.createElement("p");
  hint.id = "update-hint";
  hint.className = "banner info";
  hint.hidden = true;
  const text = document.createElement("span");
  text.dataset.i18n = "update_available";
  const version = document.createElement("span");
  const button = document.createElement("button");
  const error = document.createElement("span");
  hint.append(text, " ", version, " ", button, " ", error);
  document.querySelector(".banners")!.prepend(hint);

  button.addEventListener("click", () => {
    error.textContent = "";
    invoke("run_update");
  });
  const show = (u: Available | null) => {
    if (!u) return;
    version.textContent = u.version;
    button.dataset.i18n = u.installable ? "update_install" : "update_open_release";
    button.textContent = t(button.dataset.i18n);
    hint.hidden = false;
  };
  await listen<Available>("update-available", (e) => show(e.payload));
  await listen<string>("update-error", (e) => (error.textContent = `${t("update_error")} ${e.payload}`));
  show(await invoke<Available | null>("get_update"));
});
