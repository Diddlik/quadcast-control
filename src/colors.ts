import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n";

type Rgb = [number, number, number];
type DeviceState = { upper: Rgb; lower: Rgb; connected: boolean };

const toHex = (c: Rgb) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
const toRgb = (hex: string): Rgb => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;

window.addEventListener("DOMContentLoaded", async () => {
  const section = document.createElement("section");
  section.innerHTML = `
    <p id="device-status"></p>
    <label><span data-i18n="zone_upper"></span> <input type="color" id="color-upper" /></label>
    <label><span data-i18n="zone_lower"></span> <input type="color" id="color-lower" /></label>`;
  document.body.append(section);

  const status = section.querySelector<HTMLElement>("#device-status")!;
  const upper = section.querySelector<HTMLInputElement>("#color-upper")!;
  const lower = section.querySelector<HTMLInputElement>("#color-lower")!;
  const showConnected = (connected: boolean) => {
    status.dataset.i18n = connected ? "device_connected" : "device_not_found";
    status.textContent = t(status.dataset.i18n);
  };

  const state = await invoke<DeviceState>("get_device_state");
  upper.value = toHex(state.upper);
  lower.value = toHex(state.lower);
  showConnected(state.connected);
  listen<boolean>("device-connected", (e) => showConnected(e.payload));

  const send = () => invoke("set_colors", { upper: toRgb(upper.value), lower: toRgb(lower.value) });
  upper.addEventListener("input", send);
  lower.addEventListener("input", send);
});
