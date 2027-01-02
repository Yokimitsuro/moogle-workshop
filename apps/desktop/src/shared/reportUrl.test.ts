import { expect, it, vi } from "vitest";
import { setLocalePreference } from "../i18n";
import { reportUrl } from "./reportUrl";

it("opens a new issue with the questions and the version", () => {
  setLocalePreference("en");
  vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (X11; Linux x86_64)" });
  const url = new URL(reportUrl("0.1.81"));
  expect(url.origin + url.pathname).toBe("https://github.com/Yokimitsuro/moogle-workshop/issues/new");
  const body = url.searchParams.get("body")!;
  expect(body).toContain("**What happened?");
  expect(body.split("\n").at(-1)).toBe("Moogle Workshop 0.1.81 · Linux");
  vi.stubGlobal("navigator", { userAgent: "" });
  expect(new URL(reportUrl("")).searchParams.get("body")).toMatch(/Moogle Workshop$/);
  vi.unstubAllGlobals();
});
