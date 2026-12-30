import { describe, expect, it } from "vitest";
import { downloadPercent, nextDownloadProgress } from "./clientUpdate";

describe("update download progress", () => {
  it("tracks a bounded percentage from updater events", () => {
    let progress = nextDownloadProgress(
      { downloaded: 50, total: null, finished: false },
      { event: "Started", data: { contentLength: 100 } },
    );
    progress = nextDownloadProgress(progress, {
      event: "Progress",
      data: { chunkLength: 40 },
    });
    expect(downloadPercent(progress)).toBe(40);

    progress = nextDownloadProgress(progress, {
      event: "Progress",
      data: { chunkLength: 100 },
    });
    expect(progress.downloaded).toBe(100);
    expect(downloadPercent(progress)).toBe(100);

    progress = nextDownloadProgress(progress, { event: "Finished" });
    expect(progress.finished).toBe(true);
  });

  it("supports servers that omit content length", () => {
    let progress = nextDownloadProgress(
      { downloaded: 0, total: null, finished: false },
      { event: "Started", data: {} },
    );
    progress = nextDownloadProgress(progress, {
      event: "Progress",
      data: { chunkLength: 32 },
    });
    expect(progress.downloaded).toBe(32);
    expect(downloadPercent(progress)).toBeNull();
  });
});
