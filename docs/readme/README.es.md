# Moogle Workshop

[English](../../README.md) · **Español** · [Deutsch](README.de.md) · [Français](README.fr.md) ·
[Italiano](README.it.md) · [Português](README.pt.md) · [日本語](README.ja.md)

**La forma más fácil de jugar a Kingdom Hearts con mods en PC.** Añade los mods que te gusten,
pulsa **Jugar** y listo. ¿Quieres volver al juego original? Juega sin mods y todo queda como
estaba.

![Tu biblioteca, con todos los juegos](../screenshots/library.png)

> [!WARNING]
> Moogle Workshop está en sus primeras versiones. Haz una copia de tus partidas guardadas y no te
> extrañes si algún mod todavía no funciona.

## Descarga

Bájate la [última versión](https://github.com/Yokimitsuro/moogle-workshop/releases/latest) para tu
sistema:

| Sistema | Archivo |
|---|---|
| Windows 10 y 11 | `windows-setup.exe`, o `moogle-workshop-desktop.exe` si prefieres no instalar nada |
| Linux y Steam Deck | `linux.AppImage` |
| macOS | `macos-arm64.dmg`, o `macos-x64.dmg` si tu Mac es Intel |

A partir de ahí, la propia aplicación te avisa cuando sale una versión nueva y se actualiza con un
clic.

- **Windows:** si te avisa de que no reconoce la aplicación, pulsa *Más información* y luego
  *Ejecutar de todas formas*. Si usas el `.exe` sin instalador, déjalo en una carpeta aparte y no
  le cambies el nombre.
- **Linux y Steam Deck:** dale permisos de ejecución al archivo y ábrelo. Funciona con tus juegos
  de Steam y con los de Epic que tengas en [Heroic](https://heroicgameslauncher.com/). Antes de
  usar mods, abre cada colección desde allí al menos una vez. Aún no se ha probado en una Steam
  Deck de verdad.
- **macOS:** funciona con los juegos de Steam y Epic que tengas en
  [CrossOver](https://www.codeweavers.com/crossover), y con los de Epic que tengas en Heroic. Antes
  de usar mods, abre cada colección desde ahí al menos una vez. [Todavía no se ha probado con los
  juegos de verdad](../mac.md): si lo pruebas, [cuéntanos qué tal](https://github.com/Yokimitsuro/moogle-workshop/issues).

## Cómo se usa

1. **Ábrelo.** Encuentra él solo tus juegos de Steam y Epic. Si falta alguno, elige su carpeta en
   **Ajustes**.
2. **Añade mods** desde el catálogo, con un enlace de GitHub o con un archivo que hayas descargado.
3. **Crea un perfil** y mete en él los mods que quieras.
4. **Pulsa Jugar.** Moogle Workshop prepara el juego y lo abre.

## Qué más puedes hacer

- **Tener varios perfiles por juego**, cada uno con sus mods, su orden y sus opciones.
- **Saber si dos mods chocan.** El perfil te avisa, y manda el que esté más arriba en la lista.
- **Llevar los mods al día.** Te enteras cuando sale una versión nueva, y solo se descarga lo que ha
  cambiado.
- **Descubrir mods** en el catálogo, que también te lleva a la página de cada juego en Nexus Mods.
- **Aprovechar los mods que ya tienes.** Funcionan los que llevan un `mod.yml` y los parches de
  KHPCPatchManager, sin instalar nada más.
- **Editar tus partidas** y llevarlas de un sitio a otro: Steam, Epic, Microsoft Store, Switch, PS2, PS3, PS4, PSP, DS o GBA. Es
  nuevo, y las de consola [todavía no se han probado](../save-editor.md).
- **Dejarlo a tu gusto.** Ratón, teclado o mando, siete idiomas y dieciséis temas, o tu propia imagen
  de fondo.

| Perfiles | Temas |
|---|---|
| ![Un perfil que avisa de que dos de sus mods chocan](../screenshots/profiles.png) | ![Algunos de los temas, en Ajustes](../screenshots/settings.png) |
| **Crear mods** | **Herramientas** |
| ![Creando un mod con los archivos de un juego](../screenshots/create.png) | ![Herramientas hechas por la comunidad](../screenshots/tools.png) |

## Juegos

| Juego | ¿Se le pueden poner mods? |
|---|---|
| **HD 1.5+2.5:** Final Mix, Re:Chain of Memories, II Final Mix y Birth by Sleep | Sí |
| **HD 2.8:** Dream Drop Distance y 0.2 | Sí |
| **Kingdom Hearts III** y Re Mind | Sí |
| **358/2 Days** y **coded**, los ports de PC | Sí, en Windows |
| **358/2 Days** y **Re:coded**, los de DS | Sí, con KHMelonMix y tu propia ROM |
| **Melody of Memory** | Sí |

KHMelonMix es un emulador. Puedes instalarlo desde **Ajustes**, igual que el port de 358/2 Days. Las
ROM no se descargan nunca.

## Preguntas frecuentes

**¿Puede estropearme el juego?**
No debería: antes de tocar un archivo, guarda una copia del original. Para recuperarlos, juega sin
mods o pulsa **Restaurar originales** en **Ajustes**.

**¿Los mods son seguros?**
Los publican sus autores y nadie los revisa antes, así que usa los de gente de la que te fíes. Si un
mod trae su propio código (scripts o archivos DLL), la aplicación te pregunta antes de ejecutarlo.

**¿Dónde están mis mods? ¿Puedo moverlos?**
En tu carpeta de usuario. Si ocupan demasiado, llévalos a otro disco en **Ajustes › Carpeta de los
mods**. Con las herramientas es igual: **Ajustes › Carpeta de las herramientas**.

**Tengo el mismo juego en Steam y en Epic. ¿Cuál se usa?**
El que tú quieras: cada perfil puede usar una instalación distinta.

**¿Puedo jugar con Archipelago?**
Sí, en Kingdom Hearts, Kingdom Hearts II y Birth by Sleep. Pulsa **Añadir seed** y elige tu archivo:
cada seed tiene su propio perfil y sus propias partidas, con los mods que necesita ya en orden. [Aquí
tienes cómo](../archipelago.md).

**¿Puedo tener partidas aparte para un mod?**
Sí. En **Perfiles**, marca **Partidas propias para este perfil**: las tuyas no se tocan y vuelven al
cerrar el juego. [Más información](../profile-saves.md).

**Hay un mod que no me funciona.**
Mira primero [qué funciona en cada juego](../compatibility-matrix.md). Si debería ir,
[cuéntanoslo](https://github.com/Yokimitsuro/moogle-workshop/issues) y dinos qué mod es y de qué
juego.

## Crea tus propios mods

En **Crear mods**, extrae los archivos de un juego, cambia lo que quieras con tus programas de
siempre y pulsa **Buscar mis cambios**. La aplicación junta todo lo que has cambiado y te prepara el
mod, listo para compartir.

KH III, 0.2 y Melody of Memory tienen sus archivos cifrados. Para extraerlos necesitas la clave del
juego, que la aplicación no incluye. Si ya tienes tus archivos, puedes usarlos directamente.

En **Herramientas** hay visores, editores y otros programas hechos por la comunidad. Algunos se
instalan y se actualizan desde ahí mismo, y los demás te llevan a su página.

- [Guía para crear un mod](../making-mods.md), paso a paso
- [Guía para publicar una herramienta](../making-tools.md), para que se pueda instalar desde ahí
- [Cómo hacer que tu mod o tu herramienta salga en la aplicación](../publishing.md)

## Más información

Estas páginas y las guías están en inglés.

- [Colaborar](../../CONTRIBUTING.md): ideas, fallos, traducciones y código
- [Documentación](../README.md): cómo funciona por dentro
- [Seguridad](../../SECURITY.md): qué hacer si encuentras un fallo de seguridad
- [Licencia](../../LICENSE): es gratis y puedes ayudar a mejorarlo. Para publicarlo en otro sitio o
  usar su código en otro proyecto, hay que pedir permiso

---

Es un proyecto de la comunidad, sin relación con Square Enix ni Disney, que son los dueños de Kingdom
Hearts y de las imágenes de los temas. Los mods de las capturas son de ejemplo.

Los mods y las herramientas son de quienes los crean, y cada uno tiene su propia licencia.

En su desarrollo se han usado herramientas de programación con IA.
