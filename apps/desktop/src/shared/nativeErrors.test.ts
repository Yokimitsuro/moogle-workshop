import { afterEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../i18n";
import { explainError } from "./nativeErrors";

afterEach(() => setLocalePreference("en"));

describe("native errors", () => {
  it("tells the player which program to close", () => {
    setLocalePreference("es");
    const suffix = " before preparing mods. Keep the game closed until preparation finishes. Steam can remain open.";
    expect(explainError("Close epicgameslauncher.exe" + suffix)).toContain("Cierra Epic Games Launcher");
    expect(explainError("Close kingdom hearts final mix.exe" + suffix))
      .toBe("Cierra kingdom hearts final mix.exe y vuelve a intentarlo.");
  });
  it("explains a damaged file in the chosen language", () => {
    const damaged = "invalid Zip archive: Could not find EOCD";
    setLocalePreference("es");
    expect(explainError(damaged)).toBe("Este archivo está dañado o no es un mod compatible.");
    setLocalePreference("en");
    expect(explainError(damaged)).toBe("This file is damaged or is not a compatible mod.");
  });
  it("tells the player where KHMelonMix and the ROMs should be", () => {
    setLocalePreference("es");
    const missing = explainError("KHMelonMix is missing from 'Z:\\Games\\KH $1\\Image\\melon'");
    expect(missing).toContain("en su carpeta: Z:\\Games\\KH $1\\Image\\melon.");
    expect(missing).toContain("pulsa Instalar KHMelonMix");
    expect(explainError("invalid ROM directory: cannot inspect 'Z:\\ROMs': (os error 3)"))
      .toContain("Pulsa Elegir carpeta de ROMs");
    expect(explainError("invalid Nintendo DS ROM: 'days.nds' has an invalid ARM9 range"))
      .toBe("days.nds está dañado o no es una ROM de Nintendo DS. Cámbialo por una copia correcta.");
  });
  it("explains why files were left alone", () => {
    setLocalePreference("es");
    expect(explainError("Another MelonMix.exe was already in the game")).toContain("la tuya se guarda");
    expect(explainError("file is missing, modified, or failed verification: \\\\?\\Z:\\KH\\Launcher.exe"))
      .toBe("Otro programa ha cambiado este archivo. Por seguridad no se puede continuar: Z:\\KH\\Launcher.exe");
    for (const message of ["KHMelonMix download cancelled", "KHMelonMix assets installation cancelled",
      "installation operation cancelled safely"]) {
      expect(explainError(message)).toBe("Operación cancelada.");
    }
  });
  it("keeps messages it does not know", () => {
    expect(explainError("Something unexpected: 0x5")).toBe("Something unexpected: 0x5");
    expect(explainError("Borrar perfil")).toBe("Delete profile");
  });
});
