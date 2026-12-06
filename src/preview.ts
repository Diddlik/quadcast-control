export type Rgb = [number, number, number];
export type Effect = "Solid" | "Breathing" | "Cycle" | "Confetti" | "Sun" | "Twilight";
export type Colors = { same: Rgb[] } | { perZone: [Rgb[], Rgb[]] };

/** Colors of the effects that ignore the preset's colors (see effect.rs). */
const effectColors: Partial<Record<Effect, Rgb[]>> = {
  Cycle: [[255, 0, 0], [255, 255, 0], [0, 255, 0], [0, 255, 255], [0, 0, 255], [255, 0, 255], [255, 0, 0]],
  Confetti: [[255, 179, 179], [179, 255, 204], [179, 204, 255], [255, 240, 179], [230, 179, 255]],
  Sun: [[255, 96, 0], [255, 176, 0], [255, 96, 0]],
  Twilight: [[193, 198, 93], [234, 142, 61], [170, 70, 67], [100, 85, 254], [243, 121, 241], [250, 182, 178], [222, 137, 19]],
};

/** CSS backgrounds (upper, lower) that sketch how a preset lights the two zones. */
export function zonePreview(preset: { effect: Effect; brightness: number; colors: Colors }): [string, string] {
  const css = (c: Rgb) => `rgb(${c.map((v) => Math.round((v * preset.brightness) / 100)).join(", ")})`;
  const fixed = effectColors[preset.effect];
  if (fixed) {
    const gradient = `linear-gradient(90deg, ${fixed.map(css).join(", ")})`;
    return [gradient, gradient];
  }
  const zones = "same" in preset.colors ? [preset.colors.same, preset.colors.same] : preset.colors.perZone;
  return zones.map((list) => css(list[0])) as [string, string];
}
