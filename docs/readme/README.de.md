# Moogle Workshop

[English](../../README.md) · [Español](README.es.md) · **Deutsch** · [Français](README.fr.md) ·
[Italiano](README.it.md) · [Português](README.pt.md) · [日本語](README.ja.md)

**So einfach spielst du Kingdom Hearts mit Mods auf dem PC.** Füge die Mods hinzu, die dir gefallen,
klick auf **Spielen**, fertig. Du willst das Originalspiel zurück? Spiel einfach ohne Mods, und
alles ist wieder wie vorher.

![Deine Bibliothek mit allen Spielen](../screenshots/library.png)

> [!WARNING]
> Moogle Workshop steckt noch in den Anfängen. Sichere deine Spielstände und wundere dich nicht,
> wenn der eine oder andere Mod noch nicht läuft.

## Download

Hol dir die [neueste Version](https://github.com/Yokimitsuro/moogle-workshop/releases/latest) für
dein System:

| System | Datei |
|---|---|
| Windows 10 und 11 | `windows-setup.exe`, oder `moogle-workshop-desktop.exe`, wenn du nichts installieren möchtest |
| Linux und Steam Deck | `linux.AppImage` |
| macOS | `macos-arm64.dmg`, oder `macos-x64.dmg` für einen Mac mit Intel |

Danach meldet sich die Anwendung von selbst, wenn es eine neue Version gibt, und aktualisiert sich
mit einem Klick.

- **Windows:** Falls eine Warnung erscheint, dass die App nicht erkannt wurde, klick auf *Weitere
  Informationen* und dann auf *Trotzdem ausführen*. Wenn du die `.exe` ohne Installation benutzt,
  leg sie in einen eigenen Ordner und benenne sie nicht um.
- **Linux und Steam Deck:** Mach die Datei ausführbar und öffne sie. Das klappt mit deinen
  Steam-Spielen und mit den Epic-Spielen, die du in [Heroic](https://heroicgameslauncher.com/)
  hast. Starte jede Sammlung mindestens einmal von dort, bevor du Mods benutzt. Auf einem echten
  Steam Deck wurde es noch nicht ausprobiert.
- **macOS:** Das klappt mit den Steam- und Epic-Spielen, die du in
  [CrossOver](https://www.codeweavers.com/crossover) hast, und mit den Epic-Spielen in Heroic.
  Starte jede Sammlung dort mindestens einmal, bevor du Mods benutzt. [Mit den echten Spielen wurde
  es noch nicht ausprobiert](../mac.md): Wenn du es versuchst, [erzähl uns, wie es läuft](https://github.com/Yokimitsuro/moogle-workshop/issues).

## So funktioniert's

1. **Öffne die Anwendung.** Sie findet deine Spiele von Steam und Epic von allein. Fehlt eines,
   wähle seinen Ordner in den **Einstellungen**.
2. **Füge Mods hinzu**: aus dem Katalog, über einen GitHub-Link oder mit einer heruntergeladenen
   Datei.
3. **Erstelle ein Profil** und pack die Mods hinein, die du willst.
4. **Klick auf Spielen.** Moogle Workshop bereitet das Spiel vor und startet es.

## Was noch geht

- **Mehrere Profile pro Spiel**, jedes mit eigenen Mods, eigener Reihenfolge und eigenen Optionen.
- **Sehen, wenn sich zwei Mods in die Quere kommen.** Das Profil sagt es dir, und der Mod weiter oben
  in der Liste gewinnt.
- **Mods aktuell halten.** Du erfährst, wenn es eine neue Version gibt, und es wird nur geladen, was
  sich geändert hat.
- **Mods entdecken**: im Katalog, der dich auch zur Seite jedes Spiels auf Nexus Mods bringt.
- **Mods weiterverwenden, die du schon hast.** Mods mit einer `mod.yml` und Patches für
  KHPCPatchManager laufen, ohne dass du noch etwas installieren musst.
- **Deine Spielstände bearbeiten** und mitnehmen: zwischen Steam, Epic, Microsoft Store, Switch, PS2, PS3, PS4, PSP, DS und GBA.
  Das ist neu, und die der Konsolen [wurden noch nicht ausprobiert](../save-editor.md).
- **Alles so einrichten, wie du es magst.** Maus, Tastatur oder Controller, sieben Sprachen und
  sechzehn Designs oder dein eigenes Hintergrundbild.

| Profile | Designs |
|---|---|
| ![Ein Profil, das auf zwei Mods hinweist, die sich in die Quere kommen](../screenshots/profiles.png) | ![Einige der Designs in den Einstellungen](../screenshots/settings.png) |
| **Mods erstellen** | **Werkzeuge** |
| ![Ein Mod entsteht aus den Dateien eines Spiels](../screenshots/create.png) | ![Werkzeuge aus der Community](../screenshots/tools.png) |

## Spiele

| Spiel | Mods |
|---|---|
| **HD 1.5+2.5:** Final Mix, Re:Chain of Memories, II Final Mix und Birth by Sleep | Ja |
| **HD 2.8:** Dream Drop Distance und 0.2 | Ja |
| **Kingdom Hearts III** und Re Mind | Ja |
| **358/2 Days** und **coded**, die PC-Ports | Ja, unter Windows |
| **358/2 Days** und **Re:coded**, die DS-Spiele | Ja, mit KHMelonMix und deiner eigenen ROM |
| **Melody of Memory** | Ja |

KHMelonMix ist ein Emulator. Du kannst ihn in den **Einstellungen** installieren, genau wie den Port
von 358/2 Days. ROMs werden nie heruntergeladen.

## Häufige Fragen

**Kann das mein Spiel kaputt machen?**
Eigentlich nicht: Bevor eine Datei geändert wird, wird das Original gesichert. Du bekommst es zurück,
wenn du ohne Mods spielst oder in den **Einstellungen** auf **Originale wiederherstellen** klickst.

**Sind Mods sicher?**
Sie werden von ihren Autoren veröffentlicht und vorher von niemandem geprüft. Nimm also die von
Leuten, denen du vertraust. Bringt ein Mod eigenen Code mit (Skripte oder DLL-Dateien), fragt dich
die Anwendung, bevor sie ihn ausführt.

**Wo liegen meine Mods? Kann ich sie verschieben?**
In deinem Benutzerordner. Wenn sie zu viel Platz brauchen, verschiebst du sie unter **Einstellungen ›
Mod-Ordner** auf ein anderes Laufwerk. Bei den Werkzeugen geht das genauso: **Einstellungen ›
Werkzeug-Ordner**.

**Ich habe dasselbe Spiel bei Steam und bei Epic. Welches wird benutzt?**
Das, was du möchtest: Jedes Profil kann eine andere Installation verwenden.

**Kann ich mit Archipelago spielen?**
Ja, in Kingdom Hearts, Kingdom Hearts II und Birth by Sleep. Klick auf **Seed hinzufügen** und wähle
deine Datei: Jeder Seed bekommt sein eigenes Profil und eigene Spielstände, mit den nötigen Mods schon
in der richtigen Reihenfolge. [So geht's](../archipelago.md).

**Kann ich für einen Mod eigene Spielstände haben?**
Ja. Setz unter **Profile** den Haken bei **Eigene Spielstände für dieses Profil**: Deine bleiben
unberührt und kommen zurück, wenn du das Spiel schließt. [Mehr dazu](../profile-saves.md).

**Ein Mod funktioniert nicht.**
Schau zuerst nach, [was in welchem Spiel geht](../compatibility-matrix.md). Wenn er laufen müsste,
[sag uns Bescheid](https://github.com/Yokimitsuro/moogle-workshop/issues) und schreib dazu, um
welchen Mod und welches Spiel es geht.

## Eigene Mods machen

Unter **Mods erstellen** entpackst du die Dateien eines Spiels, änderst mit deinen gewohnten
Programmen, was du willst, und klickst auf **Meine Änderungen suchen**. Die Anwendung sammelt alles
ein, was du geändert hast, und macht daraus einen Mod, den du gleich teilen kannst.

Die Dateien von KH III, 0.2 und Melody of Memory sind verschlüsselt. Zum Entpacken brauchst du den
Schlüssel des Spiels, den die Anwendung nicht enthält. Hast du deine Dateien schon, kannst du sie
direkt verwenden.

Unter **Werkzeuge** findest du Betrachter, Editoren und andere Programme aus der Community. Einige
lassen sich direkt dort installieren und aktualisieren, die anderen führen dich zu ihrer Seite.

- [Anleitung: einen Mod erstellen](../making-mods.md), Schritt für Schritt
- [Anleitung: ein Werkzeug veröffentlichen](../making-tools.md), damit man es von dort installieren kann
- [So erscheint dein Mod oder dein Werkzeug in der Anwendung](../publishing.md)

## Mehr erfahren

Diese Seiten und die Anleitungen gibt es nur auf Englisch.

- [Mitmachen](../../CONTRIBUTING.md): Ideen, Fehler, Übersetzungen und Code
- [Dokumentation](../README.md): wie es innen funktioniert
- [Sicherheit](../../SECURITY.md): was du tun kannst, wenn du eine Sicherheitslücke findest
- [Lizenz](../../LICENSE): Moogle Workshop ist kostenlos, und du kannst mithelfen, es besser zu
  machen. Wer es anderswo veröffentlichen oder den Code in einem anderen Projekt verwenden will,
  muss um Erlaubnis fragen

---

Ein Projekt aus der Community, ohne Verbindung zu Square Enix oder Disney, denen Kingdom Hearts und
die Bilder der Designs gehören. Die Mods auf den Bildern sind nur Beispiele.

Mods und Werkzeuge gehören denen, die sie erstellen, und haben jeweils ihre eigene Lizenz.

Bei der Entwicklung wurden KI-gestützte Programmierwerkzeuge verwendet.
