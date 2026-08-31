import { describe, expect, it } from "vitest";
import { artworkThumbnail, thumbnailSize } from "./artworkThumbnail";

describe("bounded mod icon thumbnails", () => {
  it("preserves aspect ratio and does not upscale", () => {
    expect(thumbnailSize(1024, 1024)).toEqual([128, 128]);
    expect(thumbnailSize(1920, 1080)).toEqual([128, 72]);
    expect(thumbnailSize(24, 48)).toEqual([24, 48]);
    expect(thumbnailSize(1, 8192)).toEqual([1, 128]);
  });
  it("rejects unsafe dimensions", () => {
    for (const [width, height] of [[0, 1], [-1, 10], [8193, 1], [8192, 8192], [NaN, 1]]) {
      expect(thumbnailSize(width, height)).toBeNull();
    }
  });
  it("does not load remote or executable image formats", async () => {
    for (const source of [null, "https://example.com/icon.png", "data:image/svg+xml;base64,AAAA", "data:text/html;base64,AAAA"]) {
      expect(await artworkThumbnail(source)).toBeNull();
    }
  });
});
