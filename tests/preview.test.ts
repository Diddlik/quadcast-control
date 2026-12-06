import { test } from "node:test";
import assert from "node:assert/strict";
import { zonePreview } from "../src/preview.ts";

test("solid preset with shared colors shows its first color in both zones at full brightness", () => {
  const preview = zonePreview({ effect: "Solid", brightness: 100, colors: { same: [[255, 0, 0], [0, 255, 0]] } });
  assert.deepEqual(preview, ["rgb(255, 0, 0)", "rgb(255, 0, 0)"]);
});

test("per-zone colors show each zone's own first color, dimmed by brightness", () => {
  const preview = zonePreview({
    effect: "Breathing",
    brightness: 50,
    colors: { perZone: [[[200, 100, 0]], [[0, 0, 255]]] },
  });
  assert.deepEqual(preview, ["rgb(100, 50, 0)", "rgb(0, 0, 128)"]);
});

test("cycle shows all colors of the list as a gradient", () => {
  const preview = zonePreview({ effect: "Cycle", brightness: 100, colors: { same: [[255, 0, 0], [0, 0, 255]] } });
  const gradient = "linear-gradient(90deg, rgb(255, 0, 0), rgb(0, 0, 255))";
  assert.deepEqual(preview, [gradient, gradient]);
});

test("cycle with a single color shows that color plainly", () => {
  const preview = zonePreview({ effect: "Cycle", brightness: 100, colors: { same: [[0, 255, 0]] } });
  assert.deepEqual(preview, ["rgb(0, 255, 0)", "rgb(0, 255, 0)"]);
});

test("rainbow ignores the colors and shows all hues, dimmed by brightness", () => {
  const [upper, lower] = zonePreview({ effect: "Rainbow", brightness: 40, colors: { same: [[0, 0, 0]] } });
  assert.equal(upper, lower);
  assert.match(upper, /^linear-gradient\(90deg, hsl\(0 100% 20%\), .*hsl\(360 100% 20%\)\)$/);
});
