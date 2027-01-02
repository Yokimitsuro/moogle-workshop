import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setLocalePreference } from "../../i18n";
import { newDraft, reportUrl, toReport, type About, type Draft } from "./report";
import { ReportDialog } from "./ReportDialog";
import type { ReportForm, ReportState } from "./useReport";

const about: About = { version: "0.1.81", storeOf: (game) => game === "kh2-final-mix" ? "Steam" : null };
const draft = (changes: Partial<Draft> = {}): Draft => ({ ...newDraft(), text: " It closes. ", ...changes });
const picture = "data:image/jpeg;base64,/9j/AAAA";

describe("the reports", () => {
  beforeEach(() => {
    setLocalePreference("en");
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (X11; Linux x86_64)" });
  });
  afterEach(() => { vi.unstubAllGlobals(); });

  it("sends what the player wrote, with the version and the store of the game", () => {
    const written = draft({ game: "kh2-final-mix", pictures: [picture] });
    expect(toReport(written, about)).toEqual({
      id: written.id, text: "It closes.", game: "KINGDOM HEARTS II FINAL MIX (Steam)", version: "0.1.81",
      system: "Linux", language: "en", pictures: ["/9j/AAAA"],
    });
    expect(toReport(draft({ game: "kh3-remind" }), about).game).toBe("KINGDOM HEARTS III + Re Mind");
    expect(toReport(draft(), about).game).toBeNull();
  });

  it("writes the same in GitHub when it could not be sent", () => {
    const body = (written: Draft) => new URL(reportUrl(written, about)).searchParams.get("body");
    expect(body(draft({ game: "kh2-final-mix" })))
      .toBe("It closes.\n\nKINGDOM HEARTS II FINAL MIX (Steam)\nMoogle Workshop 0.1.81 · Linux");
    expect(body(draft())).toBe("It closes.\n\nMoogle Workshop 0.1.81 · Linux");
    const long = reportUrl(draft({ text: "ソラ".repeat(2000) }), about);
    expect(long.length).toBeLessThanOrEqual(6000);
    expect(new URL(long).searchParams.get("body")).toMatch(/^ソラ.+\n\nMoogle Workshop 0\.1\.81 · Linux$/s);
  });

  it("asks for little, and says how it went", () => {
    const nothing = () => undefined;
    const view = (state: ReportState, changes: Partial<Draft> = {}) => {
      const report: ReportForm = {
        about, isOpen: true, draft: draft(changes), state, fileError: null, write: nothing, open: nothing, close: nothing,
        addPicture: async () => true, chooseFile: async () => undefined, send: async () => undefined, removePicture: nothing,
      };
      return renderToStaticMarkup(<ReportDialog report={report} />);
    };
    const send = '<button type="submit" class="primary-button" disabled=""';
    expect(view({ kind: "writing" })).not.toContain(send);
    expect(view({ kind: "writing" }, { text: "  " })).toContain(send);
    expect(view({ kind: "writing" })).toContain("paste with Ctrl+V");
    expect(view({ kind: "writing" }, { pictures: [picture, picture, picture] })).not.toContain("Add picture");
    const withFile = view({ kind: "writing" }, { file: "E:\\Saves\\KHFM_WW.png" });
    expect(withFile).toContain("<strong>KHFM_WW.png</strong>");
    expect(withFile).not.toContain("E:\\Saves");
    expect(withFile).not.toContain("Add file");
    expect(view({ kind: "sending" })).toContain("Sending…");
    const again = "add the pictures and the file again";
    expect(view({ kind: "failed" })).toContain("https://github.com/Yokimitsuro/moogle-workshop/issues/new?body=It+closes.");
    expect(view({ kind: "failed" })).not.toContain(again);
    expect(view({ kind: "failed" }, { file: "/home/me/card.ps2" })).toContain(again);
    const sent = view({ kind: "sent", url: "https://github.com/Yokimitsuro/moogle-workshop/issues/12" });
    expect(sent).toContain('href="https://github.com/Yokimitsuro/moogle-workshop/issues/12"');
    expect(sent).not.toContain("<form");
  });
});
