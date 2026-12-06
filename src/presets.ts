import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n";
import type { Profiles } from "./profiles";
import { askName, hideError, onMenuItem, showError } from "./ui";

type NamedPreset = { name: string; preset: unknown };
type Library = { builtIn: NamedPreset[]; custom: NamedPreset[] };

window.addEventListener("DOMContentLoaded", async () => {
  const $ = <T extends HTMLElement>(id: string) => document.querySelector<T>("#" + id)!;
  const select = $<HTMLSelectElement>("preset");
  let library: Library = await invoke<Library>("get_presets");

  const isBuiltIn = () => library.builtIn.some((p) => p.name === select.value);
  const group = (key: string, presets: NamedPreset[]) => {
    const g = document.createElement("optgroup");
    g.dataset.i18n = key;
    g.label = t(key);
    for (const p of presets) g.append(new Option(p.name, p.name));
    return g;
  };
  const render = (selected: string) => {
    select.replaceChildren(group("presets_built_in", library.builtIn), group("presets_custom", library.custom));
    select.value = selected;
    $<HTMLButtonElement>("preset-rename").disabled = $<HTMLButtonElement>("preset-delete").disabled = isBuiltIn();
  };
  // Optgroup labels are attributes, so applyStrings cannot fill them.
  new MutationObserver(() => select.querySelectorAll("optgroup").forEach((g) => (g.label = t(g.dataset.i18n!))))
    .observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });

  const apply = () => {
    const preset = [...library.builtIn, ...library.custom].find((p) => p.name === select.value)?.preset;
    if (!preset) return;
    invoke("set_preset", { preset });
    invoke("set_profile_preset", { name: select.value });
    window.dispatchEvent(new CustomEvent("preset-applied", { detail: preset }));
  };

  // `pick`: the result's selected preset also becomes the active profile's preset.
  const run = async (command: string, args: Record<string, unknown>, selected: string, pick = false) => {
    try {
      library = await invoke<Library>(command, args);
      hideError();
      render(selected);
      if (pick) apply();
    } catch (e) {
      showError("preset_error_", e);
    }
  };
  // Menu items that need a name ask for it first.
  const named = (titleKey: string, initial: () => string, action: (name: string) => void) => async () => {
    const name = await askName(titleKey, initial());
    if (name !== null) action(name);
  };

  onMenuItem($("preset-create"), named("preset_create", () => "", async (name) => {
    const { preset } = await invoke<{ preset: unknown }>("get_device_state");
    run("create_preset", { name, preset }, name, true);
  }));
  onMenuItem($("preset-duplicate"), named("preset_duplicate", () => select.value, (name) =>
    run("duplicate_preset", { source: select.value, name }, name, true)));
  onMenuItem($("preset-rename"), named("preset_rename", () => select.value, (name) =>
    run("rename_preset", { old: select.value, new: name }, name)));
  onMenuItem($("preset-delete"), () => run("delete_preset", { name: select.value }, library.builtIn[0].name));
  select.addEventListener("change", () => (render(select.value), apply()));

  // The select shows the active profile's preset.
  const activePreset = (p: Profiles) => p.list.find((x) => x.name === p.active)!.preset;
  await listen<Profiles>("profiles-changed", (e) => render(activePreset(e.payload)));
  render(activePreset(await invoke<Profiles>("get_profiles")));
});
