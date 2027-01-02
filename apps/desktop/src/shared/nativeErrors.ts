import { t } from "../i18n";
import { transferSize } from "./transferSize";

const otherSave = /^this save is not the one that was shown/i;

/** Native errors are technical English. The ones a player can meet and solve get a plain explanation. */
const explanations: readonly [RegExp, (match: RegExpExecArray) => string][] = [
  [/^not enough free space: need (\d+) bytes$/i, (match) =>
    t("No hay espacio suficiente: hacen falta {size} libres. Libera espacio o elige otra carpeta para tus mods en Ajustes.", { size: transferSize(Number(match[1])) })],
  // The numbers are the ones of Windows and of the other systems.
  [/^not enough free space|\(os error (?:112|28)\)/i, () => t("No hay espacio suficiente en el disco.")],
  [/Another loader is present: ([\w.-]+\.dll)/i, (match) =>
    t("En la carpeta del juego hay otro cargador de mods: {file}. Los dos a la vez no funcionan. Quítalo con el programa que lo puso o bórralo, y vuelve a intentarlo.", { file: match[1] ?? "" })],
  [/^The mods folder is missing: (.+)$/i, (match) =>
    t("No se encuentra la carpeta de tus mods: {folder}. Conecta su disco o elige otra en Ajustes.", { folder: match[1] ?? "" })],
  [/^The tools folder is missing: (.+)$/i, (match) =>
    t("No se encuentra la carpeta de las herramientas: {folder}. Conecta su disco o elige otra en Ajustes.", { folder: match[1] ?? "" })],
  [/^this folder already has the tool '(.+)'$/i, (match) =>
    t("Esa carpeta ya tiene {name}. Elige otra, o desinstala antes una de las dos.", { name: match[1] ?? "" })],
  [/^This folder cannot be used/i, () =>
    t("No se puede escribir en esa carpeta. Elige otra.")],
  [/^Choose a folder that is not inside a game/i, () =>
    t("Esa carpeta es de un juego. Elige otra fuera de él.")],
  [/^There is not enough free space in this folder/i, () =>
    t("No hay espacio suficiente en esa carpeta.")],
  [/^A mod changed while it was being moved/i, () =>
    t("Un mod ha cambiado mientras se movía. Tus mods siguen donde estaban; vuelve a intentarlo.")],
  [/^We could not find where the game keeps its saves/i, () =>
    t("No encontramos dónde guarda el juego las partidas. Juega una vez sin partidas propias, guarda y vuelve a intentarlo.")],
  [/^the saves of a profile are still in the game/i, () =>
    t("Un juego sigue abierto con las partidas de un perfil. Ciérralo y vuelve a intentarlo.")],
  [/^the saves could not be changed in (.+?): /i, (match) =>
    t("No se pueden cambiar las partidas. Comprueba que ningún otro programa esté usando este archivo y que el antivirus no lo bloquee: {file}", { file: match[1] ?? "" })],
  [/^the copy of your saves is not complete: (.+)$/i, (match) =>
    t("La copia de tus partidas está dañada, así que no hemos cambiado nada más. Está en {folder}", { folder: match[1] ?? "" })],
  [/^the save is a link to another file/i, () =>
    t("Este juego guarda la partida en un enlace a otro archivo, y no podemos cambiarla. Quita las partidas propias de este perfil para jugar.")],
  [/^the save cannot be used in (.+?): /i, (match) =>
    t("No se puede usar este archivo. Comprueba que ningún otro programa lo tenga abierto: {file}", { file: match[1] ?? "" })],
  [/^there are no saves of these games in (.+\.(?:rar|7z|zip))$/i, (match) =>
    t("Descomprime antes este archivo y abre la carpeta que salga: {file}", { file: match[1] ?? "" })],
  [/^there are no saves of these games in (.+)$/i, (match) =>
    t("Aquí no hay partidas que podamos leer: {file}. Si son de una PS3 o una PS4, tienen que estar descifradas.", { file: match[1] ?? "" })],
  [/^the saves of the Microsoft Store could not be read/i, () =>
    t("Hemos encontrado partidas de Microsoft Store, pero no podemos leerlas.")],
  [/^these saves are locked with an account/i, () =>
    t("Estas partidas van ligadas a una cuenta de Steam o de Epic Games. Ábrelas en la carpeta donde las guarda el juego.")],
  [/^this save is not there any more/i, () => t("Esa partida ya no está ahí. Pulsa Volver a buscar.")],
  [otherSave, () => t("Esa partida ha cambiado desde que la miraste. Ya ves la de ahora: revísala y vuelve a intentarlo.")],
  [/^the game keeps its save there/i, () => t("Ahí es donde el juego guarda sus partidas. Elige otra carpeta u otro nombre.")],
  [/^this save cannot be changed/i, () =>
    t("Esa partida no se puede usar: está dañada o es de otra versión del juego.")],
  [/^this kind of file can only be read/i, () => t("En este tipo de archivo no se pueden meter partidas nuevas.")],
  [/^'(.+)' cannot have that value/i, () => t("Uno de los valores no sirve para este juego.")],
  [/^these saves are of different games/i, () => t("Esas dos partidas son de juegos o versiones distintas.")],
  [/^the game needs a save of its own first/i, () => t("Guarda antes una vez en ese juego y vuelve a intentarlo.")],
  [/^there is no free slot/i, () => t("No queda ningún hueco libre. Elige una partida para ocupar su sitio.")],
  [/^the save does not fit there/i, () => t("La partida no cabe ahí.")],
  [/^there is nothing to undo/i, () => t("No hay ningún cambio que deshacer.")],
  [/^the save changed after the last edit/i, () =>
    t("El juego ha guardado después del último cambio. Si lo deshiciéramos, perderías lo que has jugado.")],
  [/^the copy of the save cannot be used/i, () => t("La copia de antes del cambio está dañada y no se puede recuperar.")],
  [/^Close epic\S* before preparing mods/i, () =>
    t("Cierra Epic Games Launcher del todo y vuelve a intentarlo. Suele quedarse abierto junto al reloj de Windows.")],
  [/^Close (.+?) before preparing mods/i, (match) =>
    t("Cierra {program} y vuelve a intentarlo.", { program: match[1] ?? "" })],
  [/^invalid Zip archive/i, () => t("Este archivo está dañado o no es un mod compatible.")],
  [/ZIP archive contains an unsafe entry/i, () =>
    t("Este ZIP guarda las rutas de forma no válida. Descomprímelo, vuelve a comprimirlo con el Explorador de Windows e inténtalo otra vez.")],
  [/^Steam (?:has (?:a pending|unfinished)|changed the)/i, () =>
    t("Steam está actualizando o comprobando el juego. Espera a que termine y vuelve a intentarlo.")],
  [/interrupted installation/i, () =>
    t("La última preparación quedó a medias. Restaura los archivos originales en Ajustes antes de jugar.")],
  [/^another installer is using/i, () =>
    t("La instalación está ocupada. Espera unos segundos y vuelve a intentarlo.")],
  [/^You changed the folder '(.+?)' of the game/i, (match) =>
    t("Has cambiado la carpeta {folder} del juego. Lleva tus cambios a una carpeta tuya, borra esa y vuelve a intentarlo.", { folder: match[1] ?? "" })],
  [/^another window is changing the mods/i, () =>
    t("La instalación está ocupada. Espera unos segundos y vuelve a intentarlo.")],
  [/^this mod only has optional parts/i, () => t("Este mod solo tiene partes opcionales. Marca al menos una.")],
  [/^this seed is not a mod yet/i, () =>
    t("Esta seed es de una versión antigua del randomizer y todavía no es un mod. Conviértela con el programa del randomizer y añade el mod que te dé.")],
  [/^this file has the seeds of several players/i, () =>
    t("Este archivo tiene las seeds de varios jugadores. Descomprímelo y elige la tuya.")],
  [/^(?:this game cannot use|Este juego no puede usar) '(.+)'$/i, (match) =>
    t("Este juego no puede usar {file}.", { file: match[1] ?? "" })],
  [/^PC HD target (?:not supported|is missing or ambiguous): (.+?)(?:\. Only complete .*)?$/i, (match) =>
    t("Este juego no puede usar {file}.", { file: match[1] ?? "" })],
  [/^the mod '(.+)' has a file that this game cannot use: (.+)$/i, (match) =>
    t("{name} tiene un archivo que este juego no puede usar: {file}. Desactiva ese mod para jugar y avisa a su autor.", { name: match[1] ?? "", file: match[2] ?? "" })],
  [/^Este mod es para (.+) de DS, y esos mods/, (match) =>
    t("Este mod es para {game} de DS, y esos mods todavía no se pueden usar.", { game: match[1] ?? "" })],
  [/^El archivo '(.+)' del mod está dañado/, (match) =>
    t("El archivo {file} del mod está dañado. Vuelve a descargar el mod.", { file: match[1] ?? "" })],
  [/^The files of the game have mods/i, () =>
    t("Este juego tiene mods puestos en sus archivos. Restaura los originales en Ajustes y vuelve a intentarlo.")],
  [/^this is not a key/i, () => t("Eso no parece una clave. Cópiala entera, sin nada más.")],
  [/^the files of the game need their key/i, () =>
    t("Para estos archivos hace falta la clave del juego. Escríbela en «Prepara los archivos».")],
  [/^this is not the key of the game/i, () => t("Esa clave no abre los archivos del juego. Comprueba que sea la suya.")],
  [/^the files of the game cannot be read/i, () =>
    t("No se pueden leer los archivos del juego. Compruébalos en Steam o en Epic y vuelve a intentarlo.")],
  [/^the game must be installed to make its mods/i, () =>
    t("Para crear mods de este juego tienes que tenerlo instalado, y debe aparecer en tu Biblioteca.")],
  [/^the folder has no files for this game/i, () => t("En esa carpeta no hay archivos para este juego.")],
  [/^the folder has too many files/i, () => t("Esa carpeta tiene demasiados archivos. Elige solo la del mod.")],
  [/^the folder has several mods/i, () => t("En esa carpeta hay varios mods. Elige la de uno solo.")],
  [/^the folder cannot be read/i, () => t("No se puede leer esa carpeta. Elige otra.")],
  [/^there is already a folder with the name of the mod/i, () =>
    t("Ahí ya hay una carpeta con el nombre de este mod. Elige otro sitio o cambia el nombre del mod.")],
  [/^the new folder would be inside the files of the mod/i, () =>
    t("Elige un sitio que esté fuera de la carpeta con tus archivos.")],
  [/^the name of the option '(.*)' cannot be used/i, (match) =>
    t("No se puede usar el nombre de la opción «{name}». Ponle a su carpeta uno más corto y sin símbolos raros.", { name: match[1] ?? "" })],
  [/^the name of the group '(.*)' is too long/i, (match) =>
    t("El nombre del grupo «{name}» es demasiado largo.", { name: match[1] ?? "" })],
  [/^'(.*)' is not a mod of GitHub/i, (match) =>
    t("{name} no es un mod de GitHub. Escribe su dirección, o autor/repositorio.", { name: match[1] ?? "" })],
  [/^'(.+)' is too large for a release/i, (match) =>
    t("GitHub no admite archivos de más de 2 GB, y {file} los pasa. Puedes guardar el mod como .khmod y compartirlo por otro sitio.", { file: match[1] ?? "" })],
  [/^the version is not a number/i, () => t("Escribe la versión con números, por ejemplo 1.0.0.")],
  [/^the picture cannot be used as an icon/i, () =>
    t("Esa imagen no sirve como icono. Usa una PNG, JPG o WebP de menos de 2 MB, por ejemplo de 512 × 512.")],
  [/^the file is too large to be sent/i, () => t("El archivo ocupa demasiado. El máximo son 25 MB.")],
  [/^the mod is too large/i, () => t("El mod ocupa demasiado. El máximo son 16 GB.")],
  [/^'(.+)' is the same PAK as another one/i, (match) =>
    t("{file} es igual que otro .pak de la carpeta. Quita uno de los dos.", { file: match[1] ?? "" })],
  [/^cannot read '(.+?)': /i, (match) =>
    t("No se puede leer {file}. Ciérralo en los otros programas y vuelve a intentarlo.", { file: match[1] ?? "" })],
  [/^package .+ changed since it was imported/i, () =>
    t("El archivo de un mod ha cambiado desde que lo añadiste. Bórralo de Mis mods y vuelve a añadirlo.")],
  [/^Resolve profile compatibility problems/i, () =>
    t("Este perfil tiene mods incompatibles entre sí. Mira la vista previa de cambios para ver cuáles.")],
  [/^Installing mods for this game is not supported yet/i, () =>
    t("Todavía no se pueden instalar mods en este juego.")],
  [/^Wait until the work in progress ends before updating/i, () =>
    t("Espera a que termine lo que está en marcha y vuelve a pulsar Reintentar.")],
  [/^Open this collection once from Steam/i, () =>
    t("Abre esta colección una vez desde Steam para que prepare Proton. Después ciérrala y vuelve a intentarlo.")],
  [/^Open Steam before playing/i, () => t("Abre Steam antes de jugar. En Linux los juegos lo necesitan.")],
  [/^Open the Steam of CrossOver/i, () =>
    t("Abre el Steam de CrossOver antes de jugar. Los juegos lo necesitan.")],
  [/^Open this collection once from Heroic/i, () =>
    t("Abre esta colección una vez desde Heroic para que prepare Wine. Después ciérrala y vuelve a intentarlo.")],
  [/^The Wine settings of this collection cannot be read/i, () =>
    t("No se pueden leer los ajustes de esta colección en Heroic. Ábrelos allí, elige una versión de Wine o Proton y vuelve a intentarlo.")],
  [/^Only the games of Steam and Heroic can be started on Linux/i, () =>
    t("En Linux solo se pueden abrir los juegos instalados con Steam o con Heroic.")],
  [/^Only the games of CrossOver and Heroic can be started on a Mac/i, () =>
    t("En Mac solo se pueden abrir los juegos instalados con CrossOver o con Heroic.")],
  [/^CrossOver is missing/i, () =>
    t("No se encuentra CrossOver. Tiene que estar en la carpeta Aplicaciones.")],
  [/^(Proton|Wine) could not start the game\. Details: (.+)$/i, (match) =>
    t("{program} no ha podido abrir el juego. Los detalles están en: {file}", { program: match[1] ?? "", file: match[2] ?? "" })],
  [/^KHMelonMix is missing from '(.+)'$/i, (match) =>
    t("KHMelonMix ya no está en su carpeta: {folder}. Si la moviste o le cambiaste el nombre, devuélvela a ese sitio. Si no la tienes, pulsa Instalar KHMelonMix.", { folder: match[1] ?? "" })],
  [/^invalid ROM directory/i, () =>
    t("No se encuentra tu carpeta de ROMs. Pulsa Elegir carpeta de ROMs y dinos dónde está ahora.")],
  [/^invalid Nintendo DS ROM: '(.+?)'/i, (match) =>
    t("{file} está dañado o no es una ROM de Nintendo DS. Cámbialo por una copia correcta.", { file: match[1] ?? "" })],
  [/^the ROM is damaged/i, () =>
    t("Tu ROM está dañada o no es de Nintendo DS. Cámbiala por una copia correcta.")],
  [/^your ROM does not have the file '(.+)'/i, (match) =>
    t("Uno de los mods cambia el archivo {file}, que no está en tu ROM. Seguramente es para otra versión del juego.", { file: match[1] ?? "" })],
  [/^the mods of this profile do not fit/i, () =>
    t("Los mods de este perfil ocupan demasiado y no caben en el juego. Desactiva alguno.")],
  [/^a mod could not be read/i, () =>
    t("El archivo de un mod ha cambiado desde que lo añadiste. Bórralo de Mis mods y vuelve a añadirlo.")],
  [/^Mod does not match this installation/i, () =>
    t("Uno de los mods es para otra versión del juego.")],
  [/^file is missing, modified, or failed verification: (?:\\\\\?\\)?(.+)$/i, (match) =>
    t("Otro programa ha cambiado este archivo. Por seguridad no se puede continuar: {file}", { file: match[1] ?? "" })],
  [/^(?:KHMelonMix .*cancelled|Nintendo DS preparation cancelled|installation operation cancelled safely)$/i, () =>
    t("Operación cancelada.")],
  [/^No downloaded KHMelonMix assets were found/i, () =>
    t("No encontramos los archivos de audio y vídeo en tu carpeta Descargas. Pulsa Abrir descarga en Drive, espera a que termine y vuelve a intentarlo.")],
  [/^Another MelonMix\.exe was already in the game/i, () =>
    t("Ya tienes otra versión de MelonMix.exe en el juego. Si instalas esta, la tuya se guarda y vuelve al desinstalar.")],
  [/^GitHub search limit reached/i, () =>
    t("GitHub solo permite unas pocas búsquedas por minuto. Espera un minuto y vuelve a intentarlo.")],
  [/^GitHub could not be reached/i, () =>
    t("No se puede conectar con GitHub. Comprueba tu conexión a internet y vuelve a intentarlo.")],
  [/^(?:GitHub answered with an error|Unexpected GitHub answer)/i, () =>
    t("GitHub no responde bien ahora mismo. Vuelve a intentarlo dentro de un rato.")],
  [/^No se pudo resolver el servidor Git|class=(?:Net|Http|Ssl)\b/, () =>
    t("No se puede conectar con la página del mod. Comprueba tu conexión a internet y vuelve a intentarlo.")],
  [/^The repository has another mod now/i, () => t("En su página hay ahora otro mod distinto.")],
  [/^close the tool '(.+)' first/i, (match) =>
    t("Cierra {program} y vuelve a intentarlo.", { program: match[1] ?? "" })],
  [/^invalid tool\.yml: (.+)$/is, (match) =>
    t("El tool.yml de esta herramienta tiene un error. Avisa a su autor: {detail}", { detail: match[1] ?? "" })],
  [/^the last version has several files '(.+)'$/i, (match) =>
    t("Su última versión tiene varios archivos {file} y no se sabe cuál usar. Mira en su página.", { file: match[1] ?? "" })],
  [/^(?:the last version has no file|the download of this tool has no program) '(.+)'$/i, (match) =>
    t("Su autor no ha publicado bien esta versión: falta {file}. Mira en su página.", { file: match[1] ?? "" })],
  [/^the ZIP of this tool/i, () => t("El ZIP de esta herramienta no es válido. Mira en su página.")],
  [/^the download (?:of this tool )?is too large/i, () => t("La descarga ocupa demasiado. Mira en su página.")],
  [/^the download is damaged/i, () => t("La descarga ha llegado dañada. Vuelve a intentarlo.")],
  [/^this mod downloads its files from GitHub/i, () =>
    t("Este mod descarga sus archivos de GitHub. Añádelo con el enlace de su página, no con un archivo.")],
  [/^mod\.yml: 'download' needs the game/i, () => t("A su mod.yml le falta decir de qué juego es. Avisa a su autor.")],
  [/^mod\.yml: this game also needs the changes/i, () =>
    t("A su mod.yml le falta decir qué archivos del juego cambia. Avisa a su autor.")],
  [/^the download '(.+)' has nothing for this game$/i, (match) =>
    t("En {file} no hay nada que sirva para este juego. Avisa a su autor.", { file: match[1] ?? "" })],
  [/^The installer is already open/i, () => t("El instalador ya está abierto.")],
  [/^this repository has no published version yet/i, () => t("Su autor todavía no ha publicado ninguna versión.")],
  [/^GitHub download limit reached/i, () =>
    t("GitHub solo permite unas pocas descargas por hora. Vuelve a intentarlo dentro de un rato.")],
  [/^This tool (?:has no version for this system|cannot be installed from here)/i, () =>
    t("Esta herramienta no se puede instalar desde aquí. Mira en su página.")],
  [/^(?:The program of this tool is missing|This tool has no known program)/i, () =>
    t("No está el programa de esta herramienta. Puede que lo haya quitado tu antivirus. Desinstálala y vuelve a instalarla.")],
  [/^A different file already exists at the KHMelonMix/i, () =>
    t("En la carpeta de KHMelonMix hay otro MelonMix.exe distinto del oficial.")],
];

export function explainError(message: string): string {
  for (const [pattern, explain] of explanations) {
    const match = pattern.exec(message);
    if (match) return explain(match);
  }
  return t(message);
}

/** Whether the game has saved since the player saw the save. */
export const isOtherSave = (reason: unknown) => otherSave.test(reason instanceof Error ? reason.message : String(reason));

export function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}
