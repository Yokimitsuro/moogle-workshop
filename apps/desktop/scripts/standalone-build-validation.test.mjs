import { describe, expect, it } from "vitest";
import {
  validateStandaloneConfig,
  validateStandaloneExecutable,
} from "./standalone-build-validation.mjs";

describe("standalone desktop build validation", () => {
  it("accepts a frontend distribution without a development URL", () => {
    expect(() =>
      validateStandaloneConfig({ build: { frontendDist: "../dist" } }),
    ).not.toThrow();
  });

  it("rejects development and incomplete standalone configurations", () => {
    expect(() =>
      validateStandaloneConfig({
        build: {
          devUrl: "http://localhost:1420",
          frontendDist: "../dist",
        },
      }),
    ).toThrow(/devUrl/);
    expect(() => validateStandaloneConfig({ build: {} })).toThrow(
      /frontendDist/,
    );
  });

  it("requires evidence of the embedded Vite frontend", () => {
    expect(() =>
      validateStandaloneExecutable(
        Buffer.from("binary index.html assets/index-123.js payload"),
      ),
    ).not.toThrow();
    expect(() =>
      validateStandaloneExecutable(Buffer.from("binary index.html payload")),
    ).toThrow(/assets\/index-/);
    expect(() => validateStandaloneExecutable(new Uint8Array())).toThrow(
      /empty/,
    );
  });
});
