import { describe, expect, it } from "vitest";
import {
  directionalScore,
  nextIndex,
  keyboardAction,
  pressedActions,
} from "./useControllerNavigation";

function gamepad({
  axes = [0, 0],
  pressed = [],
  connected = true,
}: {
  axes?: number[];
  pressed?: number[];
  connected?: boolean;
} = {}): Gamepad {
  const buttons = Array.from({ length: 16 }, (_, index) => ({
    pressed: pressed.includes(index),
    touched: pressed.includes(index),
    value: pressed.includes(index) ? 1 : 0,
  }));
  return { axes, buttons, connected } as unknown as Gamepad;
}

describe("controller input mapping", () => {
  it("maps the standard D-pad and A/B buttons", () => {
    expect(
      pressedActions([gamepad({ pressed: [0, 1, 12, 15] })]),
    ).toEqual(new Set(["up", "right", "accept", "back"]));
  });

  it("maps analogue-stick directions beyond the dead zone only", () => {
    expect(pressedActions([gamepad({ axes: [-0.8, 0.9] })])).toEqual(
      new Set(["down", "left"]),
    );
    expect(pressedActions([gamepad({ axes: [0.5, -0.5] })])).toEqual(
      new Set(),
    );
  });

  it("ignores disconnected controllers", () => {
    expect(
      pressedActions([gamepad({ connected: false, pressed: [0, 12] })]),
    ).toEqual(new Set());
  });
});

describe("directional navigation", () => {
  it("rejects candidates behind the requested direction", () => {
    expect(directionalScore("right", -20, 0)).toBeNull();
    expect(directionalScore("up", 0, 20)).toBeNull();
  });

  it("prefers nearby aligned controls over diagonal ones", () => {
    const aligned = directionalScore("right", 50, 2);
    const diagonal = directionalScore("right", 40, 30);
    expect(aligned).not.toBeNull();
    expect(diagonal).not.toBeNull();
    expect(aligned!).toBeLessThan(diagonal!);
  });

  it("goes around the choices of a list", () => {
    expect([nextIndex(0, 3), nextIndex(2, 3), nextIndex(0, 1)]).toEqual([1, 0, 0]);
    expect(nextIndex(-1, 0)).toBe(-1);
  });

  it("maps arrow keys and Escape consistently", () => {
    expect(keyboardAction("ArrowUp")).toBe("up");
    expect(keyboardAction("ArrowDown")).toBe("down");
    expect(keyboardAction("ArrowLeft")).toBe("left");
    expect(keyboardAction("ArrowRight")).toBe("right");
    expect(keyboardAction("Escape")).toBe("back");
    expect(keyboardAction("Enter")).toBeNull();
  });
});
