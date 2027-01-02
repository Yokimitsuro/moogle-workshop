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
  it("says how much space a mod needs", () => {
    setLocalePreference("en");
    expect(explainError("not enough free space: need 3000000000 bytes")).toContain("you need 3,000 MB free");
    for (const error of ["not enough free space: need 5 bytes; available 1", "Espacio en disco insuficiente. (os error 112)"]) {
      expect(explainError(error)).toBe("There is not enough free disk space.");
    }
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
  it("tells the player what is missing on Linux", () => {
    setLocalePreference("es");
    expect(explainError("Open this collection once from Steam, so that Steam prepares Proton"))
      .toContain("Abre esta colección una vez desde Steam");
    expect(explainError("Open Steam before playing. The games need it on Linux.")).toContain("Abre Steam antes de jugar");
    expect(explainError("Open this collection once from Heroic, so that Heroic prepares Wine"))
      .toContain("Abre esta colección una vez desde Heroic");
    expect(explainError("The Wine settings of this collection cannot be read: crossover"))
      .toContain("elige una versión de Wine o Proton");
    expect(explainError("Only the games of Steam and Heroic can be started on Linux"))
      .toContain("Steam o con Heroic");
    expect(explainError("Proton could not start the game. Details: /home/deck/last-game.log"))
      .toBe("Proton no ha podido abrir el juego. Los detalles están en: /home/deck/last-game.log");
  });
  it("tells the player what is missing on a Mac", () => {
    setLocalePreference("es");
    expect(explainError("Open the Steam of CrossOver before playing. The games need it.")).toContain("Abre el Steam de CrossOver");
    expect(explainError("Only the games of CrossOver and Heroic can be started on a Mac")).toContain("CrossOver o con Heroic");
    expect(explainError("CrossOver is missing from the applications")).toContain("carpeta Aplicaciones");
    expect(explainError("Wine could not start the game. Details: /Users/sora/last-game.log"))
      .toBe("Wine no ha podido abrir el juego. Los detalles están en: /Users/sora/last-game.log");
  });
  it("explains why a Nintendo DS game cannot be played with mods", () => {
    setLocalePreference("es");
    expect(explainError("your ROM does not have the file 'UI/ttl/ttl.p2' that a mod changes"))
      .toBe("Uno de los mods cambia el archivo UI/ttl/ttl.p2, que no está en tu ROM. Seguramente es para otra versión del juego.");
    expect(explainError("the mods of this profile do not fit in the game")).toContain("no caben en el juego");
    expect(explainError("the ROM is damaged: a table ends too soon")).toContain("Tu ROM está dañada");
    expect(explainError("Nintendo DS preparation cancelled")).toBe("Operación cancelada.");
    expect(explainError("Mod does not match this installation fingerprint.")).toContain("otra versión del juego");
  });

  it("explains what happens with the mods of the PC ports", () => {
    setLocalePreference("es");
    expect(explainError("You changed the folder 'mods/Cloud (Moogle 00C1)' of the game. Move your changes to a folder of your own, delete that one and play again."))
      .toBe("Has cambiado la carpeta mods/Cloud (Moogle 00C1) del juego. Lleva tus cambios a una carpeta tuya, borra esa y vuelve a intentarlo.");
    expect(explainError("this game cannot use 'sd/OFFLINE0.TXT'")).toBe("Este juego no puede usar sd/OFFLINE0.TXT.");
    expect(explainError("the mod 'Roxas: {new}' has a file that this game cannot use: dll/setup.exe"))
      .toBe("Roxas: {new} tiene un archivo que este juego no puede usar: dll/setup.exe. Desactiva ese mod para jugar y avisa a su autor.");
    expect(explainError("PC HD target not supported: dll/a.b.exe. Only complete existing base assets can be replaced."))
      .toBe("Este juego no puede usar dll/a.b.exe.");
    expect(explainError("PC HD target is missing or ambiguous: obj/a.bin")).toBe("Este juego no puede usar obj/a.bin.");
    setLocalePreference("en");
    expect(explainError("Este mod es para KINGDOM HEARTS Re:coded de DS, y esos mods todavía no se pueden usar."))
      .toBe("This mod is for KINGDOM HEARTS Re:coded on DS. Those mods cannot be used yet.");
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
