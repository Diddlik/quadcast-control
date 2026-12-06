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

test("cycle ignores the colors and shows all hues, dimmed by brightness", () => {
  const [upper, lower] = zonePreview({ effect: "Cycle", brightness: 40, colors: { same: [[0, 0, 0]] } });
  assert.equal(upper, lower);
  assert.match(upper, /^linear-gradient\(90deg, rgb\(102, 0, 0\), rgb\(102, 102, 0\), .*rgb\(102, 0, 0\)\)$/);
});

test("sun shows orange to yellow in both zones", () => {
  const [upper, lower] = zonePreview({ effect: "Sun", brightness: 100, colors: { same: [] } });
  assert.equal(upper, lower);
  assert.equal(upper, "linear-gradient(90deg, rgb(255, 96, 0), rgb(255, 176, 0), rgb(255, 96, 0))");
});

test("confetti and twilight show a mix of their random colors", () => {
  for (const effect of ["Confetti", "Twilight"] as const) {
    const [upper, lower] = zonePreview({ effect, brightness: 100, colors: { same: [] } });
    assert.equal(upper, lower);
    assert.match(upper, /^linear-gradient\(90deg, (rgb\(\d+, \d+, \d+\)(, )?){4,}\)$/);
  }
  const twilight = zonePreview({ effect: "Twilight", brightness: 100, colors: { same: [] } })[0];
  assert.ok(twilight.includes("rgb(100, 85, 254)"), twilight);
});
