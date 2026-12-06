import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type Channel = "mic" | "headphone" | "monitoring";
type Level = { slider: number; db: number; muted: boolean };
type AudioState = Record<Channel, Level | null>;

// The mic switch is Mic aus; both switches are checked when the channel is off.
const rows: [Channel, string, string][] = [
  ["mic", "mic_volume", "mic_off"],
  ["headphone", "headphone_volume", "headphone_off"],
  ["monitoring", "monitoring_volume", "monitoring_off"],
];

window.addEventListener("DOMContentLoaded", async () => {
  const section = document.createElement("section");
  section.innerHTML = rows
    .map(
      ([ch, label, off]) => `
    <div class="audio-row">
      <span data-i18n="${label}"></span>
      <input type="range" min="0" max="100" id="${ch}-slider" />
      <output id="${ch}-db"></output>
      <label><input type="checkbox" id="${ch}-off" /> <span data-i18n="${off}"></span></label>
    </div>`,
    )
    .join("");
  document.querySelector("main")!.append(section);

  const el = <T extends HTMLElement>(id: string) => section.querySelector<T>("#" + id)!;
  const dragging = new Set<Channel>();

  const show = (state: AudioState) => {
    for (const [ch] of rows) {
      const level = state[ch];
      const slider = el<HTMLInputElement>(`${ch}-slider`);
      const off = el<HTMLInputElement>(`${ch}-off`);
      slider.disabled = off.disabled = !level;
      if (!level) {
        el(`${ch}-db`).textContent = "";
        continue;
      }
      if (!dragging.has(ch)) slider.value = String(level.slider);
      el(`${ch}-db`).textContent = `${level.db.toFixed(1)} dB`;
      off.checked = level.muted;
    }
  };

  for (const [ch] of rows) {
    const slider = el<HTMLInputElement>(`${ch}-slider`);
    slider.addEventListener("pointerdown", () => dragging.add(ch));
    slider.addEventListener("change", () => dragging.delete(ch));
    slider.addEventListener("input", () =>
      invoke("set_audio_slider", { channel: ch, slider: Number(slider.value) }),
    );
    const off = el<HTMLInputElement>(`${ch}-off`);
    off.addEventListener("change", () => invoke("set_audio_muted", { channel: ch, muted: off.checked }));
  }

  listen<AudioState>("audio-changed", (e) => show(e.payload));
  show(await invoke<AudioState>("get_audio_state"));
});
