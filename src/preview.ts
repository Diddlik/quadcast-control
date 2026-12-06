export type Rgb = [number, number, number];
export type Effect = "Solid" | "Breathing" | "Cycle" | "Rainbow";
export type Colors = { same: Rgb[] } | { perZone: [Rgb[], Rgb[]] };

/** CSS backgrounds (upper, lower) that sketch how a preset lights the two zones. */
export function zonePreview(preset: { effect: Effect; brightness: number; colors: Colors }): [string, string] {
  const dim = (v: number) => Math.round((v * preset.brightness) / 100);
  if (preset.effect === "Rainbow") {
    const hues = [0, 60, 120, 180, 240, 300, 360].map((h) => `hsl(${h} 100% ${dim(50)}%)`);
    const rainbow = `linear-gradient(90deg, ${hues.join(", ")})`;
    return [rainbow, rainbow];
  }
  const zones = "same" in preset.colors ? [preset.colors.same, preset.colors.same] : preset.colors.perZone;
  const css = (c: Rgb) => `rgb(${c.map(dim).join(", ")})`;
  return zones.map((list) =>
    preset.effect === "Cycle" && list.length > 1 ? `linear-gradient(90deg, ${list.map(css).join(", ")})` : css(list[0]),
  ) as [string, string];
}
