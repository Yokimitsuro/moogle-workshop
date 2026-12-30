# Moogle Workshop

[English](../../README.md) · [Español](README.es.md) · **Deutsch** · [Français](README.fr.md) ·
[Italiano](README.it.md) · [Português](README.pt.md) · [日本語](README.ja.md)

Ein Mod-Manager für die PC-Versionen von Kingdom Hearts. Füge Mods hinzu, fasse sie in
Profilen zusammen, wähle eines aus und klicke auf **Spielen**. Wenn du ohne Mods spielst,
werden die Spieldateien wiederhergestellt.

Dies ist ein Projekt der Community. Es steht in keiner Verbindung zu Square Enix oder Disney
und wird von ihnen nicht unterstützt.

![Bibliothek mit einer Karte für jedes Spiel](../screenshots/library.png)

> [!WARNING]
> Das Projekt ist noch experimentell. Sichere deine Spielstände und rechne damit, dass einige
> Mods noch nicht funktionieren. Braucht ein Mod etwas, das nicht unterstützt wird, bleibt das
> Spiel unverändert und die Anwendung nennt den Grund.

## Was es kann

- Findet deine Spiele in Steam und Epic oder in einem Ordner deiner Wahl.
- Öffnet aus dem Katalog die Seite jedes Spiels auf Nexus Mods.
- Fügt Mods aus dem Katalog, über einen GitHub-Link, aus einer `.khmod`-, `.zip`- oder
  `.pak`-Datei oder aus einem KHPCPatchManager-Patch hinzu.
- Sagt dir, wenn es von einem Mod eine neue Version gibt, und aktualisiert ihn in allen seinen
  Profilen. Es werden nur die geänderten Dateien heruntergeladen.
- Liest Mods mit einer `mod.yml`. Kein anderer Mod-Manager muss installiert sein.
- Entpackt die Dateien eines Spiels und [erstellt einen Mod](#einen-mod-erstellen) aus denen,
  die du änderst.
- Installiert und aktualisiert die [Werkzeuge](#werkzeuge-zum-erstellen-von-mods) der Community.
- Speichert mehrere Profile für jedes Spiel, mit der Reihenfolge und den Optionen jedes Mods.
  Ändern zwei Mods dieselbe Datei, gewinnt der weiter oben, und das Profil weist dich darauf hin.
- Bereitet das Spiel vor, wenn du auf Spielen klickst, und ändert nur das Nötige.
- Legt vor jeder Änderung eine Kopie der Datei an. Geht etwas schief, wird alles zurückgesetzt.
- Fragt nach, bevor ein Mod eigenen Code ausführt (Lua-Skripte oder DLL-Dateien), und fragt
  erneut, wenn sich dieser Code ändert.
- Funktioniert mit Maus, Tastatur oder Controller, in sieben Sprachen und mit vierzehn
  Designs. Du kannst auch dein eigenes Bild verwenden.

![Profile mit ihren Mods und ein Hinweis, wenn zwei davon dieselben Dateien ändern](../screenshots/profiles.png)

## Spiele

| Spiel | Mods |
|---|---|
| Kingdom Hearts Final Mix | Spieldateien, `mod.yml`-Rezepte, Lua und DLL |
| Re:Chain of Memories | Spieldateien, Lua und DLL |
| Kingdom Hearts II Final Mix | Spieldateien, `mod.yml`-Rezepte, Lua und DLL |
| Birth by Sleep Final Mix | Spieldateien, ARC-Archive, Lua und DLL |
| Dream Drop Distance HD | Spieldateien, Lua und DLL |
| 0.2 Birth by Sleep | `.pak`-Dateien |
| Kingdom Hearts III + Re Mind | `.pak`-Dateien |
| Melody of Memory | Startet nur das Spiel; seine Mods haben ein eigenes Installationsprogramm |
| 358/2 Days, PC-Port | Mod-Ordner und `.days`-Dateien |
| coded, PC-Port | Mod-Ordner |
| 358/2 Days | `.days`-Dateien, mit [KHMelonMix](../khmelonmix-integration.md) und deiner eigenen ROM |
| Re:coded | Startet nur das Spiel, mit KHMelonMix und deiner eigenen ROM |

Die Einzelheiten stehen unter [Was in jedem Spiel funktioniert](../compatibility-matrix.md).

## Installieren

**Windows 10 oder 11 (64 Bit).** Die Anwendung ist eine einzige `.exe`: Kopiere sie in einen
eigenen Ordner und öffne sie. Ändere ihren Namen nicht, denn die Updates suchen danach. Es gibt
auch ein Installationsprogramm. Sie verwendet Microsoft WebView2, das in Windows 11 und in
aktuellen Versionen von Windows 10 enthalten ist.

**Linux und Steam Deck.** Die Anwendung ist ein `.AppImage`: Erlaube, dass es als Programm
ausgeführt wird, und öffne es. Dieser Teil ist neu und wurde noch nicht auf einem echten Steam
Deck getestet.

- Sie öffnet die Spiele von Steam, auch wenn Steam aus Flatpak stammt, und die Spiele von Epic,
  die du mit [Heroic](https://heroicgameslauncher.com/) installiert hast. Jedes Spiel verwendet
  die Proton- oder Wine-Version, die du dort gewählt hast.
- Öffne jede Sammlung einmal über Steam oder Heroic, bevor du Mods verwendest. Lass Steam
  geöffnet, um die Spiele von Steam zu spielen.
- KHMelonMix läuft in einem eigenen Ordner. Die PC-Ports gibt es nur für Windows.

**macOS.** Nur die DS-Versionen von 358/2 Days, mit Mods, und Re:coded lassen sich spielen, mit
KHMelonMix.

Deine Mods liegen in deinem Benutzerordner. **Einstellungen › Mod-Ordner** verschiebt sie auf
ein anderes Laufwerk. Ist ein Spiel zweimal installiert, kann jedes Profil seine Installation
wählen.

Veröffentlichte Versionen suchen beim Öffnen nach einer neuen und aktualisieren sich selbst,
wenn du auf die Schaltfläche des Hinweises klickst.

## Einen Mod erstellen

**Mods erstellen** macht aus den Dateien, die du änderst, einen Mod. Modelle, Bilder und Töne
bearbeitest du mit den Programmen deiner Wahl.

1. Wähle das Spiel und klicke auf **Spiel entpacken**. Seine Dateien werden im Ordner deiner
   Wahl gespeichert, und das Spiel bleibt unverändert.
2. Ändere in diesem Ordner die Dateien, die du möchtest.
3. Klicke auf **Meine Änderungen suchen**. In den Mod kommen nur die Dateien, die du geändert
   hast.
4. Füge Optionen hinzu, wenn du möchtest, zum Beispiel eine andere Farbe oder andere Stimmen.
   Jeder schaltet sie selbst ein oder aus.
5. Gib den Namen, den Autor und die Version ein und wähle ein Symbol.
6. Speichere ihn als `.khmod`-Datei, um ihn zu teilen, oder als Ordner mit einer `mod.yml` für
   dein Repository. Du kannst ihn auch zu deiner Bibliothek hinzufügen, um ihn zu testen.

![Einen Mod mit den Dateien eines Spiels erstellen](../screenshots/create.png)

Jedes Spiel der HD-Sammlungen belegt entpackt 2 bis 9 GB, mit den HD-Bildern und -Tönen 14 bis
54 GB. Kingdom Hearts III, 0.2 und die PC-Ports brauchen das nicht: Wähle den Ordner mit deinen
Dateien.

[Einen Mod erstellen](../mod-creator.md) erklärt die Ordner, die Optionen und die Grenzen.

## Werkzeuge zum Erstellen von Mods

**Werkzeuge** zeigt die Programme, die die Community auf GitHub veröffentlicht: Betrachter,
Editoren, Konverter … Du kannst sie nach Spiel filtern und nur die installierten anzeigen.

- Hat der Autor es vorbereitet, lässt sich ein Werkzeug in der Anwendung installieren, öffnen,
  aktualisieren und deinstallieren. Sonst gibt es einen Link zu seiner Seite.
- Jedes Werkzeug bleibt in einem eigenen Ordner. An den Spielen wird nichts geändert.
  **Einstellungen › Werkzeug-Ordner** verschiebt sie auf ein anderes Laufwerk.
- Niemand prüft diese Programme, deshalb fragt die Anwendung vor der Installation nach.
  Installiere nur die, denen du vertraust.

![Werkzeuge der Community, eines davon installiert](../screenshots/tools.png)

### Zeige dein Werkzeug

Füge deinem GitHub-Repository das Topic `moogle-workshop-tool` hinzu und das jedes Spiels, mit
dem es funktioniert. Es sind dieselben wie [die der Mods](#zeige-deinen-mod-im-katalog).

Damit man es installieren kann, lege eine `tool.yml` in den Hauptordner:

```yaml
title: BBS Model Editor
description: Opens and changes the models of Birth by Sleep.
windows:
  download: BbsEditor-*.zip
  open: BbsEditor.exe
```

`download` ist der Name einer Datei deiner letzten Version, mit `*` an der Stelle, die sich
ändert. `open` ist das Programm im ZIP. Eine `icon.png` im Hauptordner ist sein Bild.
[Werkzeuge zum Erstellen von Mods](../tools.md) erklärt alles Weitere.

## Zeige deinen Mod im Katalog

Füge deinem GitHub-Repository zwei Topics hinzu: `moogle-workshop` und das des Spiels.
Funktioniert er in mehreren Spielen, füge das von jedem hinzu.

| Topic | Spiel |
|---|---|
| `kh1` | Kingdom Hearts Final Mix |
| `recom` | Re:Chain of Memories |
| `kh2` | Kingdom Hearts II Final Mix |
| `bbs` | Birth by Sleep Final Mix |
| `kh3d` | Dream Drop Distance HD |
| `kh02` | 0.2 Birth by Sleep |
| `kh3` | Kingdom Hearts III |
| `khmom` | Melody of Memory |
| `khdays` | 358/2 Days, PC-Port und DS |
| `khcoded` | coded, PC-Port |
| `khrecoded` | Re:coded |
| `khml` | Missing-Link |

Mit einer `mod.yml` im Hauptordner lässt sich der Mod in der Anwendung hinzufügen. Ohne sie
verlinkt der Katalog deine Seite. Die Mods der PC-Ports brauchen sie nicht: Die Ordner genügen,
wie [ihre Seite](../ports-adapter.md) erklärt.

![Designs und Sprachen in den Einstellungen](../screenshots/settings.png)

Die Aufnahmen verwenden Beispiel-Mods. Die Bilder der Designs sind in der Anwendung enthalten
und gehören ihren Eigentümern, Square Enix und Disney.

## Kompilieren

Du brauchst Rust 1.98.0, Node.js 24.20.0 und pnpm 11.24.0.

```sh
corepack enable
corepack prepare pnpm@11.24.0 --activate
pnpm --dir apps/desktop install --frozen-lockfile
pnpm --dir apps/desktop tauri build --no-bundle
```

Das Ergebnis ist `target/release/moogle-workshop-desktop.exe`. Um an der Oberfläche zu arbeiten
und Änderungen sofort zu sehen, verwende `pnpm --dir apps/desktop tauri:dev`.

Bevor du eine Änderung einreichst:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
pnpm --dir apps/desktop build
pnpm --dir apps/desktop test
```

GitHub führt dieselben Prüfungen unter Windows, Linux und macOS aus. Ein Push nach `main`, der
sie besteht, veröffentlicht auch eine Version; siehe
[Versionen und Updates](../release-and-updates.md).

## Wie der Code aufgebaut ist

| Ordner | Inhalt |
|---|---|
| `crates/` | Die Logik, in kleinen Rust-Bibliotheken: Formate, Spiele, Profile, Shops und Installation |
| `apps/desktop/src/` | Die Oberfläche, mit einem Ordner für jeden Teil der Anwendung |
| `apps/desktop/src-tauri/` | Die native Seite der Anwendung |
| `apps/cli/` | Ein Kommandozeilenprogramm für Prüfungen |
| `docs/` | Wie jeder Teil funktioniert |

Beginne mit der [Architektur](../architecture.md). Das
[Verzeichnis der Dokumentation](../README.md) enthält alle Seiten, auf Englisch. Die
nützlichsten:

- [Wie Spielen ein Profil vorbereitet](../profile-play-workflow.md)
- [Wie Dateien installiert und wiederhergestellt werden](../filesystem-transactions.md)
- [Woher Mods kommen können](../external-mod-sources.md)
- [Kompatibilität mit `mod.yml`](../legacy-repository-compat.md)
- [Das Format `.khmod`](../khmod-format.md)
- [Lua-Skripte und DLL-Dateien](../lua-backend-integration.md)
- [Controller](../controller-navigation.md) und [Sprachen](../localization.md)

Der Code beruht auf öffentlicher Dokumentation und auf dem Verhalten der Dateien. Code anderer
Mod-Manager wird nicht kopiert; siehe die [Clean-Room-Richtlinie](../clean-room-policy.md).

KI-gestützte Programmierwerkzeuge haben geholfen, dies möglich zu machen.
