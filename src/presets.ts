import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n";
import type { Profiles } from "./profiles";

type NamedPreset = { name: string; preset: unknown };
type Library = { builtIn: NamedPreset[]; custom: NamedPreset[] };
type PresetError = { kind: string; detail?: unknown };

window.addEventListener("DOMContentLoaded", async () => {
  const section = document.createElement("section");
  section.innerHTML = `
    <h2 data-i18n="presets_title"></h2>
    <label><span data-i18n="preset_label"></span> <select id="preset"></select></label>
    <label><span data-i18n="preset_name_label"></span> <input id="preset-name" /></label>
    <p>
      <button id="preset-create" data-i18n="preset_create"></button>
      <button id="preset-duplicate" data-i18n="preset_duplicate"></button>
      <button id="preset-rename" data-i18n="preset_rename"></button>
      <button id="preset-delete" data-i18n="preset_delete"></button>
    </p>
    <p id="preset-error" hidden></p>`;
  document.querySelector("main")!.append(section);

  const $ = <T extends HTMLElement>(id: string) => section.querySelector<T>("#" + id)!;
  const select = $<HTMLSelectElement>("preset");
  const nameInput = $<HTMLInputElement>("preset-name");
  const error = $("preset-error");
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
  new MutationObserver(() => section.querySelectorAll("optgroup").forEach((g) => (g.label = t(g.dataset.i18n!))))
    .observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });

  const apply = () => {
    const preset = [...library.builtIn, ...library.custom].find((p) => p.name === select.value)?.preset;
    if (!preset) return;
    invoke("set_preset", { preset });
    invoke("set_profile_preset", { name: select.value });
    window.dispatchEvent(new CustomEvent("preset-applied", { detail: preset }));
  };

  const run = async (command: string, args: Record<string, unknown>, selected: string) => {
    try {
      library = await invoke<Library>(command, args);
      error.hidden = true;
      render(selected);
    } catch (e) {
      const err = e as PresetError;
      error.textContent = t("preset_error_" + err.kind) + (err.detail ? ` (${err.detail})` : "");
      error.hidden = false;
    }
  };
  const name = () => nameInput.value.trim();

  $("preset-create").addEventListener("click", async () => {
    const { preset } = await invoke<{ preset: unknown }>("get_device_state");
    run("create_preset", { name: name(), preset }, name());
  });
  $("preset-duplicate").addEventListener("click", () => run("duplicate_preset", { source: select.value, name: name() }, name()));
  $("preset-rename").addEventListener("click", () => run("rename_preset", { old: select.value, new: name() }, name()));
  $("preset-delete").addEventListener("click", () => run("delete_preset", { name: select.value }, library.builtIn[0].name));
  select.addEventListener("change", () => (render(select.value), apply()));

  // The select shows the active profile's preset.
  const activePreset = (p: Profiles) => p.list.find((x) => x.name === p.active)!.preset;
  listen<Profiles>("profiles-changed", (e) => render(activePreset(e.payload)));
  render(activePreset(await invoke<Profiles>("get_profiles")));
});
