import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n";
import { askName, hideError, onMenuItem, showError } from "./ui";

export type Profiles = { list: { name: string; preset: string }[]; active: string };

window.addEventListener("DOMContentLoaded", async () => {
  const $ = <T extends HTMLElement>(id: string) => document.querySelector<T>("#" + id)!;
  const select = $<HTMLSelectElement>("profile");

  const deleteList = $("profile-delete-list");

  // The select always shows the active profile; picking another one switches.
  // The menu offers to delete each other profile, since the active one cannot be deleted.
  const render = (profiles: Profiles) => {
    select.replaceChildren(...profiles.list.map((p) => new Option(p.name, p.name)));
    select.value = profiles.active;
    deleteList.replaceChildren(
      ...profiles.list
        .filter((p) => p.name !== profiles.active)
        .map((p) => {
          const button = document.createElement("button");
          button.className = "danger";
          const label = document.createElement("span");
          label.dataset.i18n = "profile_delete";
          label.textContent = t("profile_delete");
          button.append(label, `: ${p.name}`);
          onMenuItem(button, () => run("delete_profile", { name: p.name }));
          return button;
        }),
    );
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
  select.addEventListener("change", () => run("switch_profile", { name: select.value }));

  await listen<Profiles>("profiles-changed", (e) => render(e.payload));
  // Switching (here or in the tray) changes the light; colors.ts shows it.
  await listen("profile-applied", (e) => window.dispatchEvent(new CustomEvent("preset-applied", { detail: e.payload })));
  render(await invoke<Profiles>("get_profiles"));
});
