import { afterEach, describe, expect, it, vi } from "vitest";

const native = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn(), stop: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: native.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: native.listen }));
vi.mock("./runtime", () => ({ isDesktopRuntime: () => true }));

import { followModLinks } from "./links";

const settle = () => new Promise((resolve) => { setTimeout(resolve); });

describe("links to add a mod", () => {
  afterEach(() => vi.resetAllMocks());

  it("shows the one that started the application and the ones that come later", async () => {
    let arrives = () => {};
    native.listen.mockImplementation(async (_name: string, handler: () => void) => { arrives = handler; return native.stop; });
    native.invoke.mockResolvedValueOnce("Sora/First").mockResolvedValueOnce(null).mockResolvedValueOnce("Sora/Second");
    const shown: string[] = [];
    const stop = followModLinks((repository) => shown.push(repository));
    await settle();
    arrives();
    await settle();
    arrives();
    await settle();
    expect(shown).toEqual(["Sora/First", "Sora/Second"]);

    stop();
    await settle();
    expect(native.stop).toHaveBeenCalledOnce();
  });
});
