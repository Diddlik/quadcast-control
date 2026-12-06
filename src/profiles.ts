import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { askName, hideError, onMenuItem, showError } from "./ui";

export type Profiles = { list: { name: string; preset: string }[]; active: string };

window.addEventListener("DOMContentLoaded", async () => {
  const $ = <T extends HTMLElement>(id: string) => document.querySelector<T>("#" + id)!;
  const select = $<HTMLSelectElement>("profile");

  // The select always shows the active profile; picking another one switches.
  const render = (profiles: Profiles) => {
    select.replaceChildren(...profiles.list.map((p) => new Option(p.name, p.name)));
    select.value = profiles.active;
  };
  const run = async (command: string, args: Record<string, unknown>) => {
    try {
      render(await invoke<Profiles>(command, args));
      hideError();
    } catch (e) {
      showError("profile_error_", e);
    }
  };

  onMenuItem($("profile-create"), async () => {
    const name = await askName("profile_create", "");
    if (name !== null) run("create_profile", { name });
  });
  onMenuItem($("profile-rename"), async () => {
    const name = await askName("profile_rename", select.value);
    if (name !== null) run("rename_profile", { old: select.value, new: name });
  });
  onMenuItem($("profile-delete"), () => run("delete_profile", { name: select.value }));
  select.addEventListener("change", () => run("switch_profile", { name: select.value }));

  listen<Profiles>("profiles-changed", (e) => render(e.payload));
  // Switching (here or in the tray) changes the light; colors.ts shows it.
  listen("profile-applied", (e) => window.dispatchEvent(new CustomEvent("preset-applied", { detail: e.payload })));
  render(await invoke<Profiles>("get_profiles"));
});
