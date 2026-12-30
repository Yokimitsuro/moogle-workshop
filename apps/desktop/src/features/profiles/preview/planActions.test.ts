import { describe, expect, it } from "vitest";
import { catalogs, translate } from "../../../i18n";
import { actionLabel } from "./planActions";
import type { PatchOperationPreview } from "../../../types";

describe("planned operation labels", () => {
  it("never describes a kept or edited file as deleted", () => {
    const actions: PatchOperationPreview["action"][] =
      ["replace", "add", "remove", "copy_original", "list_patch", "transform"];
    const labels = actions.map(actionLabel);
    expect(new Set(labels).size).toBe(actions.length);
    expect(labels.filter((label) => label === actionLabel("remove"))).toHaveLength(1);
  });
  it("is translated in every catalog", () => {
    for (const locale of Object.keys(catalogs) as (keyof typeof catalogs)[]) {
      expect(translate("Combinar tabla", locale)).not.toBe("Combinar tabla");
      expect(translate("Olvidar carpeta", locale)).not.toBe("Olvidar carpeta");
    }
  });
});
