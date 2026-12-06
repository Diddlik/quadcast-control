import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type Rgb = [number, number, number];
type DeviceState = { upper: Rgb; lower: Rgb; connected: boolean };

const toHex = (c: Rgb) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
const toRgb = (hex: string): Rgb => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;

window.addEventListener("DOMContentLoaded", async () => {
  const section = document.createElement("section");
  section.innerHTML = `
    <p id="device-status"></p>
    <label>Oben <input type="color" id="color-upper" /></label>
    <label>Unten <input type="color" id="color-lower" /></label>`;
  document.body.append(section);

  const status = section.querySelector<HTMLElement>("#device-status")!;
  const upper = section.querySelector<HTMLInputElement>("#color-upper")!;
  const lower = section.querySelector<HTMLInputElement>("#color-lower")!;
  const showConnected = (connected: boolean) => {
    status.textContent = connected ? "Mikrofon verbunden" : "Kein Mikrofon gefunden";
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
