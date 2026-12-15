import { describe, expect, it } from "vitest";
import { clampToEdges, placeMenu } from "./Controls";

const viewport = { width: 480, height: 600 };
// A 160px control near the right of a 480px window, as in Settings.
const button = (top: number) => ({
  top,
  bottom: top + 32,
  left: 304,
  right: 464,
});

describe("placeMenu", () => {
  it("opens below, centred on the button, 8px inside the window", () => {
    const p = placeMenu(button(100), 200, viewport);
    // Centred would put the right edge at 516; it stops 8px from the edge.
    expect(p).toEqual({
      top: 140,
      left: 480 - 8 - 264,
      width: 264,
      maxHeight: 452,
      above: false,
    });
  });

  it("centres exactly when there's room", () => {
    const p = placeMenu(
      { top: 100, bottom: 132, left: 160, right: 320 },
      200,
      viewport,
    );
    expect(p.left + p.width / 2).toBe(240);
  });

  it("opens above when there's more room there", () => {
    const p = placeMenu(button(480), 300, viewport);
    expect(p.above).toBe(true);
    expect(p.top).toBe(480 - 8 - 300);
    expect(p.maxHeight).toBe(480 - 16);
  });

  it("scrolls when neither side has room", () => {
    const p = placeMenu(button(280), 900, viewport);
    expect(p.top).toBe(320);
    expect(p.maxHeight).toBe(272);
  });

  it("never touches the window edges", () => {
    expect(clampToEdges(-20, 100, 480)).toBe(8);
    expect(clampToEdges(400, 100, 480)).toBe(372);
    expect(clampToEdges(100, 100, 480)).toBe(100);
  });
});
