import { describe, expect, it } from "vitest";
import { previewPage } from "./previewPageRange";

describe("preview pagination", () => {
  it("includes the final 95 entries of 3095 and preserves global numbering", () => {
    expect(previewPage(3095, 0, 100)).toEqual({ index: 0, pages: 31, first: 1, last: 100 });
    expect(previewPage(3095, 200, 100)).toEqual({ index: 2, pages: 31, first: 201, last: 300 });
    expect(previewPage(3095, 3000, 100)).toEqual({ index: 30, pages: 31, first: 3001, last: 3095 });
  });
  it("handles empty, single and exact-size pages", () => {
    expect(previewPage(0, 0, 100)).toEqual({ index: 0, pages: 1, first: 0, last: 0 });
    expect(previewPage(1, 0, 100).last).toBe(1);
    expect(previewPage(200, 100, 100)).toEqual({ index: 1, pages: 2, first: 101, last: 200 });
  });
});
