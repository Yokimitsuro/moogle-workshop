import { describe, expect, it } from "vitest";
import { canUseController, ControllerFocusGate } from "./controllerFocus";

describe("controller focus boundary", () => {
  it("requires a visible, focused app and respects native window focus", () => {
    expect(canUseController(true, true, true)).toBe(true);
    expect(canUseController(true, false, true)).toBe(false);
    expect(canUseController(false, true, true)).toBe(false);
    expect(canUseController(true, true, false)).toBe(false);
    expect(canUseController(true, true)).toBe(true);
    expect(canUseController(true, false)).toBe(false);
  });
  it("requires release after startup or returning from another application", () => {
    const gate = new ControllerFocusGate();
    const pressed = new Set(["accept", "down"]);
    expect(gate.allow(true, pressed)).toBe(false);
    expect(gate.allow(true, new Set())).toBe(false);
    expect(gate.allow(true, pressed)).toBe(true);
    expect(gate.allow(false, pressed)).toBe(false);
    expect(gate.allow(true, pressed)).toBe(false);
    expect(gate.allow(true, new Set())).toBe(false);
    expect(gate.allow(true, pressed)).toBe(true);
  });
  it("discards input on blur even if no background frame was polled", () => {
    const gate = new ControllerFocusGate();
    gate.allow(true, new Set());
    gate.reset();
    expect(gate.allow(true, new Set(["back"]))).toBe(false);
    gate.allow(true, new Set());
    expect(gate.allow(true, new Set(["back"]))).toBe(true);
  });
});
