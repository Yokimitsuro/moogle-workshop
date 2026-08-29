import { describe, expect, it } from "vitest";
import { PRODUCT_NAME, PRODUCT_TAGLINE } from "./branding";

describe("product branding", () => {
  it("uses the public Moogle Workshop identity", () => {
    expect(PRODUCT_NAME).toBe("Moogle Workshop");
    expect(PRODUCT_TAGLINE).toBe("Unofficial KH Mod Manager");
  });
});
