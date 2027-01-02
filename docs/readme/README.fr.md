# Moogle Workshop

[English](../../README.md) · [Español](README.es.md) · [Deutsch](README.de.md) · **Français** ·
[Italiano](README.it.md) · [Português](README.pt.md) · [日本語](README.ja.md)

**Le moyen le plus simple de jouer à Kingdom Hearts avec des mods sur PC.** Ajoutez les mods qui vous
plaisent, cliquez sur **Jouer**, et c'est parti. Envie de retrouver le jeu d'origine ? Jouez sans
mods et tout redevient comme avant.

![Votre bibliothèque, avec tous les jeux](../screenshots/library.png)

> [!WARNING]
> Moogle Workshop en est à ses premières versions. Faites une copie de vos sauvegardes, et ne soyez
> pas surpris si certains mods ne marchent pas encore.

## Téléchargement

Récupérez la [dernière version](https://github.com/Yokimitsuro/moogle-workshop/releases/latest) pour
votre système :

| Système | Fichier |
|---|---|
| Windows 10 et 11 | `windows-setup.exe`, ou `moogle-workshop-desktop.exe` si vous préférez ne rien installer |
| Linux et Steam Deck | `linux.AppImage` |
| macOS | `macos-arm64.dmg`, ou `macos-x64.dmg` pour un Mac Intel |

Ensuite, l'application vous prévient quand une nouvelle version sort et se met à jour en un clic.

- **Windows :** si un message indique que l'application n'est pas reconnue, cliquez sur *Informations
  complémentaires*, puis sur *Exécuter quand même*. Si vous utilisez le `.exe` sans installateur,
  gardez-le dans un dossier à part et ne le renommez pas.
- **Linux et Steam Deck :** rendez le fichier exécutable et ouvrez-le. Il fonctionne avec vos jeux
  Steam et avec les jeux Epic que vous avez dans [Heroic](https://heroicgameslauncher.com/). Avant
  d'utiliser des mods, lancez chaque compilation au moins une fois depuis là-bas. Il n'a pas encore
  été essayé sur un vrai Steam Deck.
- **macOS :** il fonctionne avec les jeux Steam et Epic que vous avez dans
  [CrossOver](https://www.codeweavers.com/crossover), et avec les jeux Epic que vous avez dans
  Heroic. Avant d'utiliser des mods, lancez chaque collection depuis là au moins une fois. Il [n'a pas
  encore été essayé avec les vrais jeux](../mac.md) : si vous l'essayez, [dites-nous ce que ça donne](https://github.com/Yokimitsuro/moogle-workshop/issues).

## Comment ça marche

1. **Ouvrez l'application.** Elle trouve toute seule vos jeux Steam et Epic. S'il en manque un,
   choisissez son dossier dans les **Paramètres**.
2. **Ajoutez des mods** depuis le catalogue, avec un lien GitHub ou avec un fichier que vous avez
   téléchargé.
3. **Créez un profil** et mettez-y les mods de votre choix.
4. **Cliquez sur Jouer.** Moogle Workshop prépare le jeu et le lance.

## Et aussi

- **Plusieurs profils par jeu**, chacun avec ses mods, leur ordre et leurs options.
- **Savoir si deux mods se gênent.** Le profil vous le dit, et c'est le plus haut dans la liste qui
  l'emporte.
- **Garder vos mods à jour.** Vous savez quand une nouvelle version sort, et seul ce qui a changé est
  téléchargé.
- **Découvrir des mods** dans le catalogue, qui mène aussi à la page de chaque jeu sur Nexus Mods.
- **Réutiliser les mods que vous avez déjà.** Ceux qui ont un `mod.yml` et les patchs de
  KHPCPatchManager fonctionnent, sans rien installer d'autre.
- **Modifier vos sauvegardes** et les emporter ailleurs : Steam, Epic, Microsoft Store, Switch, PS2, PS3, PS4, PSP, DS ou GBA.
  C'est nouveau, et celles des consoles [n'ont pas encore été essayées](../save-editor.md).
- **Tout régler à votre goût.** Souris, clavier ou manette, sept langues, et seize thèmes ou votre
  propre image de fond.

| Profils | Thèmes |
|---|---|
| ![Un profil qui signale deux mods qui se gênent](../screenshots/profiles.png) | ![Quelques thèmes, dans les Paramètres](../screenshots/settings.png) |
| **Créer des mods** | **Outils** |
| ![Création d'un mod à partir des fichiers d'un jeu](../screenshots/create.png) | ![Des outils faits par la communauté](../screenshots/tools.png) |

## Jeux

| Jeu | Mods |
|---|---|
| **HD 1.5+2.5 :** Final Mix, Re:Chain of Memories, II Final Mix et Birth by Sleep | Oui |
| **HD 2.8 :** Dream Drop Distance et 0.2 | Oui |
| **Kingdom Hearts III** et Re Mind | Oui |
| **358/2 Days** et **coded**, les portages PC | Oui, sous Windows |
| **358/2 Days** et **Re:coded**, les jeux DS | Oui, avec KHMelonMix et votre propre ROM |
| **Melody of Memory** | Oui |

KHMelonMix est un émulateur. Vous pouvez l'installer depuis les **Paramètres**, tout comme le port de
358/2 Days. Aucune ROM n'est jamais téléchargée.

## Questions fréquentes

**Est-ce que ça peut abîmer mon jeu ?**
Normalement non : avant de modifier un fichier, l'application garde une copie de l'original. Pour tout
récupérer, jouez sans mods ou cliquez sur **Restaurer les originaux** dans les **Paramètres**.

**Les mods sont-ils sûrs ?**
Ils sont publiés par leurs auteurs et personne ne les vérifie avant : prenez ceux de gens en qui vous
avez confiance. Si un mod contient son propre code (scripts ou fichiers DLL), l'application vous
demande votre accord avant de l'exécuter.

**Où sont mes mods ? Puis-je les déplacer ?**
Dans votre dossier utilisateur. S'ils prennent trop de place, mettez-les sur un autre disque dans
**Paramètres › Dossier des mods**. C'est pareil pour les outils : **Paramètres › Dossier des outils**.

**J'ai le même jeu sur Steam et sur Epic. Lequel est utilisé ?**
Celui que vous voulez : chaque profil peut utiliser une installation différente.

**Est-ce que je peux jouer avec Archipelago ?**
Oui, dans Kingdom Hearts, Kingdom Hearts II et Birth by Sleep. Cliquez sur **Ajouter une seed** et
choisissez votre fichier : chaque seed a son propre profil et ses propres sauvegardes, avec les mods
nécessaires déjà dans le bon ordre. [Voici comment faire](../archipelago.md).

**Est-ce que je peux avoir des sauvegardes à part pour un mod ?**
Oui. Dans **Profils**, cochez **Sauvegardes propres à ce profil** : les vôtres ne sont pas touchées et
reviennent quand vous fermez le jeu. [En savoir plus](../profile-saves.md).

**Un mod ne marche pas.**
Regardez d'abord [ce qui fonctionne dans chaque jeu](../compatibility-matrix.md). S'il devrait
marcher, [dites-le-nous](https://github.com/Yokimitsuro/moogle-workshop/issues), en précisant le mod
et le jeu.

## Créez vos propres mods

Dans **Créer des mods**, extrayez les fichiers d'un jeu, modifiez ce que vous voulez avec vos logiciels
habituels, puis cliquez sur **Chercher mes modifications**. L'application réunit tout ce que vous avez
changé et en fait un mod, prêt à partager.

Les fichiers de KH III, 0.2 et Melody of Memory sont chiffrés. Pour les extraire, il vous faut la clé
du jeu, que l'application ne contient pas. Si vous avez déjà vos fichiers, vous pouvez les utiliser
directement.

Dans **Outils**, vous trouverez des visionneuses, des éditeurs et d'autres programmes faits par la
communauté. Certains s'installent et se mettent à jour directement de là, les autres vous mènent à
leur page.

- [Guide pour créer un mod](../making-mods.md), étape par étape
- [Guide pour publier un outil](../making-tools.md), afin qu'on puisse l'installer depuis cette page
- [Comment faire apparaître votre mod ou votre outil dans l'application](../publishing.md)

## Pour en savoir plus

Ces pages et les guides sont en anglais.

- [Contribuer](../../CONTRIBUTING.md) : idées, bugs, traductions et code
- [Documentation](../README.md) : comment ça marche à l'intérieur
- [Sécurité](../../SECURITY.md) : que faire si vous trouvez une faille
- [Licence](../../LICENSE) : c'est gratuit, et vous pouvez aider à l'améliorer. Pour le publier ailleurs
  ou utiliser son code dans un autre projet, il faut demander l'autorisation

---

Un projet de la communauté, sans lien avec Square Enix ni Disney, à qui appartiennent Kingdom Hearts et
les images des thèmes. Les mods des captures sont des exemples.

Les mods et les outils appartiennent à leurs auteurs, et chacun a sa propre licence.

Des outils de programmation assistée par IA ont été utilisés pour le développement.
