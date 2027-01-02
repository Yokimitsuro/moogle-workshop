import { t } from "../../i18n";

export interface News {
  /** One more than the one before. */
  id: number;
  changes: () => string[];
}

/**
 * What each update brings, in the words of a player. The newest goes first.
 * Add one before publishing a version with changes that they can see.
 */
export const allNews: readonly News[] = [
  {
    id: 5,
    changes: () => [
      t("Los mods grandes se descargan mucho más rápido."),
    ],
  },
  {
    id: 4,
    changes: () => [
      t("Si tienes el nuevo lanzador de Epic Games, tus juegos ya aparecen solos."),
      t("En Windows, el programa sin instalador ya no añade un desinstalador al actualizarse."),
    ],
  },
  {
    id: 3,
    changes: () => [
      t("Los mods funcionan con los juegos de cualquier tienda e idioma, también los de Japón."),
      t("En el Editor de partidas puedes llevar las de Kingdom Hearts III entre PS4, Switch 2 y el PC."),
      t("¿Algo no va bien? Pulsa Informar de un fallo, encima de Ajustes, y cuéntanoslo. Puedes añadir fotos."),
    ],
  },
  {
    id: 2,
    changes: () => [
      t("El Editor de partidas ya funciona: cambia el nivel, el munny, los objetos y más en tus partidas guardadas."),
      t("También puedes llevar partidas de un sitio a otro: entre Steam, Epic y Microsoft Store, o entre el PC y una consola, como Switch, Switch 2, PS2, PS3, PS4 o Nintendo DS."),
      t("¿Te han pasado una partida? Pulsa Importar partida y la pondremos en tu juego."),
      t("Puedes poner tu propia imagen a cada juego de la Biblioteca."),
    ],
  },
  {
    id: 1,
    changes: () => [
      t("Ya puedes añadir mods muy grandes, como los doblajes completos, también con sus vídeos."),
      t("Si un mod tiene partes opcionales, como las canciones, eliges cuáles quieres antes de descargarlo."),
      t("Si un mod no funciona sin otro, te avisamos y puedes añadir los dos a la vez."),
      t("En Crear mods puedes agrupar opciones para que solo se elija una, decir qué otros mods necesita el tuyo y usar los archivos que tengas en una Release de GitHub."),
      t("¿Juegas con Archipelago? Pulsa Añadir seed: cada seed tiene su propio perfil, con los mods que necesita ya en orden y sus propias partidas."),
      t("Cualquier perfil puede tener sus propias partidas, sin tocar las tuyas."),
      t("El filtro de favoritos está en todos los juegos."),
    ],
  },
];

/** The ones that the player has not seen. `seen` is what was saved, and a new player has nothing. */
export function unseenNews(seen: string | null, isNewPlayer: boolean, news = allNews): News[] {
  if (seen === null) return isNewPlayer ? [] : [...news];
  const last = Number(seen);
  return Number.isInteger(last) ? news.filter(({ id }) => id > last) : [];
}
