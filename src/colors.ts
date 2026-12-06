import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n";

type Rgb = [number, number, number];
type Effect = "Solid" | "Breathing" | "Cycle" | "Rainbow";
type Colors = { same: Rgb[] } | { perZone: [Rgb[], Rgb[]] };
type Preset = { effect: Effect; speed: number; brightness: number; colors: Colors };
type DeviceState = { preset: Preset; connected: boolean };

const toHex = (c: Rgb) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
const toRgb = (hex: string): Rgb => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;

window.addEventListener("DOMContentLoaded", async () => {
  const section = document.createElement("section");
  section.innerHTML = `
    <p id="device-status"></p>
    <label><span data-i18n="effect_label"></span> <select id="effect">
      <option>Solid</option><option>Breathing</option><option>Cycle</option><option>Rainbow</option>
    </select></label>
    <label><span data-i18n="speed_label"></span> <input type="range" id="speed" min="1" max="100" /></label>
    <label><span data-i18n="brightness_label"></span> <input type="range" id="brightness" min="0" max="100" /></label>
    <label><input type="checkbox" id="per-zone" /> <span data-i18n="colors_per_zone"></span></label>
    <div id="zones"></div>`;
  document.body.append(section);

  const $ = <T extends HTMLElement>(id: string) => section.querySelector<T>("#" + id)!;
  const status = $("device-status");
  const effect = $<HTMLSelectElement>("effect");
  const speed = $<HTMLInputElement>("speed");
  const brightness = $<HTMLInputElement>("brightness");
  const perZone = $<HTMLInputElement>("per-zone");
  const zones = $("zones");
  const showConnected = (connected: boolean) => {
    status.dataset.i18n = connected ? "device_connected" : "device_not_found";
    status.textContent = t(status.dataset.i18n);
  };

  const state = await invoke<DeviceState>("get_device_state");
  showConnected(state.connected);
  listen<boolean>("device-connected", (e) => showConnected(e.payload));

  // Both lists are kept so switching "pro Zone" off and on again does not lose colors.
  let upper: Rgb[] = [];
  let lower: Rgb[] = [];

  const send = () => {
    const preset: Preset = {
      effect: effect.value as Effect,
      speed: +speed.value,
      brightness: +brightness.value,
      colors: perZone.checked ? { perZone: [upper, lower] } : { same: upper },
    };
    invoke("set_preset", { preset });
  };

  // One row of color inputs; Cycle uses the whole list, Solid and Breathing the first color.
  const colorRow = (labelKey: string, list: Rgb[]) => {
    const row = document.createElement("p");
    const label = document.createElement("span");
    label.dataset.i18n = labelKey;
    label.textContent = t(labelKey);
    row.append(label, " ");
    list.forEach((c, i) => {
      const input = document.createElement("input");
      input.type = "color";
      input.value = toHex(c);
      input.addEventListener("input", () => {
        list[i] = toRgb(input.value);
        send();
      });
      row.append(input);
    });
    const button = (text: string, change: () => void) => {
      const b = document.createElement("button");
      b.textContent = text;
      b.addEventListener("click", () => {
        change();
        render();
        send();
      });
      row.append(b);
    };
    button("+", () => list.push(list[list.length - 1] ?? [255, 255, 255]));
    if (list.length > 1) button("−", () => list.pop());
    return row;
  };

  const render = () => {
    zones.hidden = effect.value === "Rainbow";
    zones.replaceChildren(
      ...(perZone.checked ? [colorRow("zone_upper", upper), colorRow("zone_lower", lower)] : [colorRow("colors_label", upper)]),
    );
  };

  const show = (preset: Preset) => {
    [upper, lower] = "same" in preset.colors ? [preset.colors.same, [...preset.colors.same]] : preset.colors.perZone;
    effect.value = preset.effect;
    speed.value = String(preset.speed);
    brightness.value = String(preset.brightness);
    perZone.checked = "perZone" in preset.colors;
    render();
  };
  show(state.preset);
  // Sent by presets.ts when the user picks a preset.
  window.addEventListener("preset-applied", (e) => show(structuredClone((e as CustomEvent<Preset>).detail)));

  for (const el of [effect, perZone]) el.addEventListener("input", () => (render(), send()));
  for (const el of [speed, brightness]) el.addEventListener("input", send);
});
