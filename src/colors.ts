import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n";
import { zonePreview, type Colors, type Effect, type Rgb } from "./preview";

type Preset = { effect: Effect; speed: number; brightness: number; colors: Colors };
type DeviceState = { preset: Preset; connected: boolean };

const toHex = (c: Rgb) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
const toRgb = (hex: string): Rgb => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;

window.addEventListener("DOMContentLoaded", async () => {
  const $ = <T extends HTMLElement>(id: string) => document.querySelector<T>("#" + id)!;
  const status = $("device-status");
  const noMic = $("no-mic-banner");
  const effect = $<HTMLSelectElement>("effect");
  const speed = $<HTMLInputElement>("speed");
  const brightness = $<HTMLInputElement>("brightness");
  const perZone = $<HTMLInputElement>("per-zone");
  const zones = $("zones");
  const showConnected = (connected: boolean) => {
    status.dataset.i18n = connected ? "device_connected" : "device_not_found";
    status.textContent = t(status.dataset.i18n);
    status.classList.toggle("ok", connected);
    noMic.hidden = connected;
  };

  // Listen before asking, so a change between the two is not lost.
  await listen<boolean>("device-connected", (e) => showConnected(e.payload));
  const state = await invoke<DeviceState>("get_device_state");
  showConnected(state.connected);

  // Both lists are kept so switching "pro Zone" off and on again does not lose colors.
  let upper: Rgb[] = [];
  let lower: Rgb[] = [];

  const current = (): Preset => ({
    effect: effect.value as Effect,
    speed: +speed.value,
    brightness: +brightness.value,
    colors: perZone.checked ? { perZone: [upper, lower] } : { same: upper },
  });
  const showPreview = () => {
    const [u, l] = zonePreview(current());
    $("preview-upper").style.background = u;
    $("preview-lower").style.background = l;
  };
  const send = () => {
    showPreview();
    invoke("set_preset", { preset: current() });
  };

  // One color input per zone; only Solid and Breathing use it, the other effects bring their own colors.
  const colorRow = (labelKey: string, list: Rgb[]) => {
    const row = document.createElement("div");
    row.className = "row";
    const label = document.createElement("span");
    label.className = "field-label";
    label.dataset.i18n = labelKey;
    label.textContent = t(labelKey);
    const swatches = document.createElement("div");
    swatches.className = "swatches";
    row.append(label, swatches);
    const input = document.createElement("input");
    input.type = "color";
    if (!list.length) list.push([255, 255, 255]);
    input.value = toHex(list[0]);
    input.addEventListener("input", () => {
      list[0] = toRgb(input.value);
      send();
    });
    swatches.append(input);
    return row;
  };

  const render = () => {
    $("colors").hidden = !["Solid", "Breathing"].includes(effect.value);
    zones.replaceChildren(
      ...(perZone.checked ? [colorRow("zone_upper", upper), colorRow("zone_lower", lower)] : [colorRow("colors_label", upper)]),
    );
    showPreview();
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
