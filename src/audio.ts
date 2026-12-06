import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "./i18n";

type Channel = "mic" | "headphone" | "monitoring";
type Level = { slider: number; db: number; muted: boolean };
type AudioState = Record<Channel, Level | null>;

// Each switch is on while its channel is active; off means muted (for the mic: Mic aus).
const rows: [Channel, string][] = [
  ["mic", "mic_volume"],
  ["monitoring", "monitoring_volume"],
  ["headphone", "headphone_volume"],
];

window.addEventListener("DOMContentLoaded", async () => {
  const section = document.querySelector<HTMLElement>("#audio")!;
  section.insertAdjacentHTML(
    "beforeend",
    rows
      .map(
        ([ch, label]) => `
    <div class="audio-row">
      <span class="field-label" data-i18n="${label}"></span>
      <output id="${ch}-db"></output>
      <input type="range" min="0" max="100" id="${ch}-slider" />
      <label class="switch-label"><input type="checkbox" class="switch" id="${ch}-on" /> <span id="${ch}-state"></span></label>
    </div>`,
      )
      .join(""),
  );

  const el = <T extends HTMLElement>(id: string) => section.querySelector<T>("#" + id)!;
  const dragging = new Set<Channel>();

  const showSwitch = (ch: Channel, on: boolean) => {
    el<HTMLInputElement>(`${ch}-on`).checked = on;
    const state = el(`${ch}-state`);
    state.dataset.i18n = on ? "audio_on" : "audio_off";
    state.textContent = t(state.dataset.i18n);
  };

  const show = (state: AudioState) => {
    for (const [ch] of rows) {
      const level = state[ch];
      const slider = el<HTMLInputElement>(`${ch}-slider`);
      slider.disabled = el<HTMLInputElement>(`${ch}-on`).disabled = !level;
      if (!level) {
        el(`${ch}-db`).textContent = "";
        continue;
      }
      if (!dragging.has(ch)) slider.value = String(level.slider);
      el(`${ch}-db`).textContent = `${level.db.toFixed(1)} dB`;
      showSwitch(ch, !level.muted);
    }
  };

  for (const [ch] of rows) {
    const slider = el<HTMLInputElement>(`${ch}-slider`);
    slider.addEventListener("pointerdown", () => dragging.add(ch));
    // A click on the thumb without moving fires no change, so every way a press ends clears it.
    for (const end of ["change", "pointerup", "pointercancel", "lostpointercapture"])
      slider.addEventListener(end, () => dragging.delete(ch));
    slider.addEventListener("input", () =>
      invoke("set_audio_slider", { channel: ch, slider: Number(slider.value) }),
    );
    const on = el<HTMLInputElement>(`${ch}-on`);
    on.addEventListener("change", () => {
      showSwitch(ch, on.checked);
      invoke("set_audio_muted", { channel: ch, muted: !on.checked });
    });
  }

  await listen<AudioState>("audio-changed", (e) => show(e.payload));
  show(await invoke<AudioState>("get_audio_state"));
});
