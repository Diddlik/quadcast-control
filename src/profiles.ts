import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n";

export type Profiles = { list: { name: string; preset: string }[]; active: string };
type ProfileError = { kind: string; detail?: unknown };

window.addEventListener("DOMContentLoaded", async () => {
  const section = document.createElement("section");
  section.innerHTML = `
    <h2 data-i18n="profiles_title"></h2>
    <label><span data-i18n="profile_label"></span> <select id="profile"></select></label>
    <label><span data-i18n="profile_name_label"></span> <input id="profile-name" /></label>
    <p>
      <button id="profile-create" data-i18n="profile_create"></button>
      <button id="profile-rename" data-i18n="profile_rename"></button>
      <button id="profile-delete" data-i18n="profile_delete"></button>
    </p>
    <p id="profile-error" hidden></p>`;
  document.querySelector("main")!.prepend(section);

  const $ = <T extends HTMLElement>(id: string) => section.querySelector<T>("#" + id)!;
  const select = $<HTMLSelectElement>("profile");
  const nameInput = $<HTMLInputElement>("profile-name");
  const error = $("profile-error");

  // The select always shows the active profile; picking another one switches.
  const render = (profiles: Profiles) => {
    select.replaceChildren(...profiles.list.map((p) => new Option(p.name, p.name)));
    select.value = profiles.active;
  };
  const run = async (command: string, args: Record<string, unknown>) => {
    try {
      render(await invoke<Profiles>(command, args));
      error.hidden = true;
    } catch (e) {
      const err = e as ProfileError;
      error.textContent = t("profile_error_" + err.kind) + (err.detail ? ` (${err.detail})` : "");
      error.hidden = false;
    }
  };
  const name = () => nameInput.value.trim();

  $("profile-create").addEventListener("click", () => run("create_profile", { name: name() }));
  $("profile-rename").addEventListener("click", () => run("rename_profile", { old: select.value, new: name() }));
  $("profile-delete").addEventListener("click", () => run("delete_profile", { name: select.value }));
  select.addEventListener("change", () => run("switch_profile", { name: select.value }));

  listen<Profiles>("profiles-changed", (e) => render(e.payload));
  // Switching (here or in the tray) changes the light; colors.ts shows it.
  listen("profile-applied", (e) => window.dispatchEvent(new CustomEvent("preset-applied", { detail: e.payload })));
  render(await invoke<Profiles>("get_profiles"));
});
