# Moogle Workshop

[English](../../README.md) · **Español** · [Deutsch](README.de.md) · [Français](README.fr.md) ·
[Italiano](README.it.md) · [Português](README.pt.md) · [日本語](README.ja.md)

Un gestor de mods para las versiones de PC de Kingdom Hearts. Añade mods, júntalos en
perfiles, elige uno y pulsa **Jugar**. Los archivos del juego vuelven a su sitio cuando
juegas sin mods.

Es un proyecto de la comunidad. No está afiliado a Square Enix ni a Disney, ni cuenta con
su aprobación.

![Biblioteca con una tarjeta para cada juego](../screenshots/library.png)

> [!WARNING]
> El proyecto todavía es experimental. Haz una copia de tus partidas, y ten en cuenta que
> algunos mods aún no funcionan. Si un mod necesita algo que no se admite, el juego no se
> cambia y la aplicación dice por qué.

## Qué hace

- Encuentra tus juegos en Steam y Epic, o en la carpeta que elijas.
- Abre desde el catálogo la página de cada juego en Nexus Mods.
- Añade mods desde el catálogo, un enlace de GitHub, un archivo `.khmod`, `.zip` o `.pak`,
  o un parche de KHPCPatchManager.
- Te avisa cuando un mod tiene una versión nueva, y lo actualiza en todos sus perfiles. Solo
  descarga los archivos que cambian.
- Lee los mods con `mod.yml`. No hace falta instalar ningún otro gestor.
- Extrae los archivos de un juego y [crea un mod](#crear-un-mod) con los que cambies.
- Instala y actualiza las [herramientas](#herramientas-para-crear-mods) que hace la comunidad.
- Guarda varios perfiles para cada juego, con el orden y las opciones de cada mod. Si dos
  mods cambian el mismo archivo, gana el que está más arriba, y el perfil te lo dice.
- Prepara el juego cuando pulsas Jugar, y solo cambia lo necesario.
- Hace una copia de cada archivo antes de cambiarlo. Si algo falla, vuelve atrás.
- Pregunta antes de que un mod ejecute su propio código (scripts de Lua o archivos DLL), y
  vuelve a preguntar si ese código cambia.
- Funciona con ratón, teclado o mando, en siete idiomas y con catorce temas. También puedes
  usar tu propia imagen.

![Perfiles con sus mods, y un aviso cuando dos de ellos cambian los mismos archivos](../screenshots/profiles.png)

## Juegos

| Juego | Mods |
|---|---|
| Kingdom Hearts Final Mix | Archivos del juego, recetas `mod.yml`, Lua y DLL |
| Re:Chain of Memories | Archivos del juego, Lua y DLL |
| Kingdom Hearts II Final Mix | Archivos del juego, recetas `mod.yml`, Lua y DLL |
| Birth by Sleep Final Mix | Archivos del juego, archivos ARC, Lua y DLL |
| Dream Drop Distance HD | Archivos del juego, Lua y DLL |
| 0.2 Birth by Sleep | Archivos `.pak` |
| Kingdom Hearts III + Re Mind | Archivos `.pak` |
| Melody of Memory | Solo abre el juego; sus mods tienen su propio instalador |
| 358/2 Days, port de PC | Carpetas de mods y archivos `.days` |
| coded, port de PC | Carpetas de mods |
| 358/2 Days | Archivos `.days`, con [KHMelonMix](../khmelonmix-integration.md) y tu propia ROM |
| Re:coded | Solo abre el juego, con KHMelonMix y tu propia ROM |

Mira [qué funciona en cada juego](../compatibility-matrix.md) para ver los detalles.

## Instalar

**Windows 10 u 11 (64 bits).** La aplicación es un solo `.exe`: cópialo en una carpeta para
él solo y ábrelo. No le cambies el nombre, porque las actualizaciones lo buscan. También hay
un instalador. Usa Microsoft WebView2, que viene con Windows 11 y con las versiones
actualizadas de Windows 10.

**Linux y Steam Deck.** La aplicación es un `.AppImage`: permite que se ejecute como un
programa y ábrelo. Esta parte es nueva y todavía no se ha probado en una Steam Deck real.

- Abre los juegos de Steam, también cuando Steam viene de Flatpak, y los juegos de Epic que
  hayas instalado con [Heroic](https://heroicgameslauncher.com/). Cada juego usa la versión
  de Proton o Wine que elegiste allí.
- Abre una vez cada colección desde Steam o Heroic antes de usar mods. Para jugar a los
  juegos de Steam, deja Steam abierto.
- KHMelonMix funciona en su propia carpeta. Los ports de PC solo existen para Windows.

**macOS.** Solo se puede jugar a las versiones de DS de 358/2 Days, con mods, y de Re:coded,
con KHMelonMix.

Tus mods se guardan en la carpeta de tu usuario. **Ajustes › Carpeta de los mods** los pasa a
otro disco. Si tienes un juego instalado dos veces, cada perfil puede elegir su instalación.

Las versiones publicadas buscan una nueva al abrirse, y se actualizan solas cuando pulsas el
botón del aviso.

## Crear un mod

**Crear mods** convierte en un mod los archivos que cambies. Los modelos, las imágenes y los
sonidos se editan con los programas que prefieras.

1. Elige el juego y pulsa **Extraer juego**. Sus archivos se guardan en la carpeta que elijas,
   y el juego no se cambia.
2. Cambia los archivos que quieras de esa carpeta.
3. Pulsa **Buscar mis cambios**. Al mod solo van los archivos que has cambiado.
4. Añade opciones si quieres, como otro color u otras voces. Cada jugador las activa o las
   desactiva.
5. Escribe el nombre, el autor y la versión, y elige un icono.
6. Guárdalo como un archivo `.khmod` para compartirlo, o como una carpeta con un `mod.yml`
   para tu repositorio. También puedes añadirlo a tu biblioteca para probarlo.

![Crear un mod con los archivos de un juego](../screenshots/create.png)

Cada juego de las colecciones HD ocupa de 2 a 9 GB una vez extraído, o de 14 a 54 GB con las
imágenes y los sonidos HD. Kingdom Hearts III, 0.2 y los ports de PC no lo necesitan: elige
la carpeta con tus archivos.

[Crear un mod](../mod-creator.md) explica las carpetas, las opciones y los límites.

## Herramientas para crear mods

**Herramientas** enseña los programas que la comunidad publica en GitHub: visores, editores,
conversores… Puedes filtrarlos por juego y ver solo los que tienes instalados.

- Si su autor la ha preparado, una herramienta se instala, se abre, se actualiza y se
  desinstala desde la aplicación. Si no, hay un enlace a su página.
- Cada herramienta está en su propia carpeta. No se cambia nada en los juegos.
  **Ajustes › Carpeta de las herramientas** las pasa a otro disco.
- Nadie revisa estos programas, así que la aplicación pregunta antes de instalar uno. Instala
  solo los que te den confianza.

![Herramientas de la comunidad, una de ellas instalada](../screenshots/tools.png)

### Enseña tu herramienta

Añade a tu repositorio de GitHub la etiqueta `moogle-workshop-tool`, y la de cada juego con el
que funciona. Son las mismas que [las de los mods](#enseña-tu-mod-en-el-catálogo).

Para que se pueda instalar, añade un `tool.yml` a la carpeta principal:

```yaml
title: BBS Model Editor
description: Opens and changes the models of Birth by Sleep.
windows:
  download: BbsEditor-*.zip
  open: BbsEditor.exe
```

`download` es el nombre de un archivo de tu última versión, con `*` en la parte que cambia.
`open` es el programa que hay dentro del ZIP. Un `icon.png` en la carpeta principal es su
imagen. [Herramientas para crear mods](../tools.md) explica todo lo demás.

## Enseña tu mod en el catálogo

Añade dos etiquetas a tu repositorio de GitHub: `moogle-workshop` y la del juego. Si funciona
en varios juegos, añade la de cada uno.

| Etiqueta | Juego |
|---|---|
| `kh1` | Kingdom Hearts Final Mix |
| `recom` | Re:Chain of Memories |
| `kh2` | Kingdom Hearts II Final Mix |
| `bbs` | Birth by Sleep Final Mix |
| `kh3d` | Dream Drop Distance HD |
| `kh02` | 0.2 Birth by Sleep |
| `kh3` | Kingdom Hearts III |
| `khmom` | Melody of Memory |
| `khdays` | 358/2 Days, port de PC y DS |
| `khcoded` | coded, port de PC |
| `khrecoded` | Re:coded |
| `khml` | Missing-Link |

Con un `mod.yml` en la carpeta principal, el mod se puede añadir desde la aplicación. Sin él,
el catálogo enlaza a tu página. Los mods de los ports de PC no lo necesitan: bastan las
carpetas, como explica [su página](../ports-adapter.md).

![Temas e idiomas en los ajustes](../screenshots/settings.png)

Las capturas usan mods de ejemplo. Las imágenes de los temas vienen con la aplicación y son de
sus dueños, Square Enix y Disney.

## Compilar

Necesitas Rust 1.98.0, Node.js 24.20.0 y pnpm 11.24.0.

```sh
corepack enable
corepack prepare pnpm@11.24.0 --activate
pnpm --dir apps/desktop install --frozen-lockfile
pnpm --dir apps/desktop tauri build --no-bundle
```

El resultado es `target/release/moogle-workshop-desktop.exe`. Para trabajar en la interfaz y
ver los cambios al momento, usa `pnpm --dir apps/desktop tauri:dev`.

Antes de enviar un cambio:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
pnpm --dir apps/desktop build
pnpm --dir apps/desktop test
```

GitHub hace las mismas comprobaciones en Windows, Linux y macOS. Subir a `main` un cambio que
las pasa también publica una versión; mira
[versiones y actualizaciones](../release-and-updates.md).

## Cómo está ordenado el código

| Carpeta | Contenido |
|---|---|
| `crates/` | La lógica, en pequeñas bibliotecas de Rust: formatos, juegos, perfiles, tiendas e instalación |
| `apps/desktop/src/` | La interfaz, con una carpeta para cada parte de la aplicación |
| `apps/desktop/src-tauri/` | La parte nativa de la aplicación |
| `apps/cli/` | Una herramienta de línea de comandos para hacer comprobaciones |
| `docs/` | Cómo funciona cada parte |

Empieza por la [arquitectura](../architecture.md). El
[índice de la documentación](../README.md) tiene todas las páginas, en inglés. Las más útiles:

- [Cómo prepara Jugar un perfil](../profile-play-workflow.md)
- [Cómo se instalan y se devuelven los archivos](../filesystem-transactions.md)
- [De dónde pueden venir los mods](../external-mod-sources.md)
- [Compatibilidad con `mod.yml`](../legacy-repository-compat.md)
- [El formato `.khmod`](../khmod-format.md)
- [Scripts de Lua y archivos DLL](../lua-backend-integration.md)
- [Mando](../controller-navigation.md) e [idiomas](../localization.md)

El código está escrito a partir de documentación pública y de cómo se comportan los archivos.
No se copia código de otros gestores de mods; mira la
[política de sala limpia](../clean-room-policy.md).

Se han usado herramientas de programación con IA para ayudar a hacer esto posible.
