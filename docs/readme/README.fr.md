# Moogle Workshop

[English](../../README.md) · [Español](README.es.md) · [Deutsch](README.de.md) · **Français** ·
[Italiano](README.it.md) · [Português](README.pt.md) · [日本語](README.ja.md)

Un gestionnaire de mods pour les versions PC de Kingdom Hearts. Ajoutez des mods, regroupez-les
dans des profils, choisissez-en un et appuyez sur **Jouer**. Les fichiers du jeu sont remis en
place quand vous jouez sans mods.

C'est un projet de la communauté. Il n'est ni affilié à Square Enix ou à Disney, ni approuvé par
eux.

![Bibliothèque avec une carte pour chaque jeu](../screenshots/library.png)

> [!WARNING]
> Le projet est encore expérimental. Sauvegardez vos parties, et attendez-vous à ce que certains
> mods ne fonctionnent pas encore. Si un mod a besoin de quelque chose qui n'est pas pris en
> charge, le jeu n'est pas modifié et l'application en donne la raison.

## Ce qu'il fait

- Trouve vos jeux dans Steam et Epic, ou dans le dossier de votre choix.
- Ouvre depuis le catalogue la page de chaque jeu sur Nexus Mods.
- Ajoute des mods depuis le catalogue, un lien GitHub, un fichier `.khmod`, `.zip` ou `.pak`, ou
  un patch de KHPCPatchManager.
- Vous prévient quand un mod a une nouvelle version, et le met à jour dans tous ses profils. Seuls
  les fichiers qui changent sont téléchargés.
- Lit les mods avec un `mod.yml`. Aucun autre gestionnaire n'a besoin d'être installé.
- Extrait les fichiers d'un jeu et [crée un mod](#créer-un-mod) avec ceux que vous modifiez.
- Installe et met à jour les [outils](#outils-pour-créer-des-mods) de la communauté.
- Garde plusieurs profils pour chaque jeu, avec l'ordre et les options de chaque mod. Si deux mods
  modifient le même fichier, celui qui est le plus haut l'emporte, et le profil vous le signale.
- Prépare le jeu quand vous appuyez sur Jouer, et ne change que le nécessaire.
- Fait une copie de chaque fichier avant de le modifier. En cas d'échec, tout est remis en place.
- Demande votre accord avant qu'un mod exécute son propre code (scripts Lua ou fichiers DLL), et le
  redemande si ce code change.
- Fonctionne à la souris, au clavier ou à la manette, en sept langues et avec quatorze thèmes. Vous
  pouvez aussi utiliser votre propre image.

![Profils avec leurs mods, et un avis quand deux d'entre eux modifient les mêmes fichiers](../screenshots/profiles.png)

## Jeux

| Jeu | Mods |
|---|---|
| Kingdom Hearts Final Mix | Fichiers du jeu, recettes `mod.yml`, Lua et DLL |
| Re:Chain of Memories | Fichiers du jeu, Lua et DLL |
| Kingdom Hearts II Final Mix | Fichiers du jeu, recettes `mod.yml`, Lua et DLL |
| Birth by Sleep Final Mix | Fichiers du jeu, archives ARC, Lua et DLL |
| Dream Drop Distance HD | Fichiers du jeu, Lua et DLL |
| 0.2 Birth by Sleep | Fichiers `.pak` |
| Kingdom Hearts III + Re Mind | Fichiers `.pak` |
| Melody of Memory | Lance seulement le jeu ; ses mods ont leur propre installateur |
| 358/2 Days, portage PC | Dossiers de mods et fichiers `.days` |
| coded, portage PC | Dossiers de mods |
| 358/2 Days | Fichiers `.days`, avec [KHMelonMix](../khmelonmix-integration.md) et votre propre ROM |
| Re:coded | Lance seulement le jeu, avec KHMelonMix et votre propre ROM |

Pour les détails, voyez [ce qui fonctionne dans chaque jeu](../compatibility-matrix.md).

## Installer

**Windows 10 ou 11 (64 bits).** L'application est un seul `.exe` : copiez-le dans un dossier à lui
et ouvrez-le. Gardez son nom, car les mises à jour le cherchent. Il existe aussi un installateur.
Elle utilise Microsoft WebView2, fourni avec Windows 11 et avec les versions à jour de Windows 10.

**Linux et Steam Deck.** L'application est un `.AppImage` : autorisez son exécution comme programme
et ouvrez-le. Cette partie est nouvelle et n'a pas encore été essayée sur un vrai Steam Deck.

- Elle ouvre les jeux de Steam, même quand Steam vient de Flatpak, et les jeux d'Epic que vous avez
  installés avec [Heroic](https://heroicgameslauncher.com/). Chaque jeu utilise la version de Proton
  ou de Wine que vous y avez choisie.
- Ouvrez une fois chaque collection depuis Steam ou Heroic avant d'utiliser des mods. Pour jouer aux
  jeux de Steam, laissez Steam ouvert.
- KHMelonMix fonctionne dans son propre dossier. Les portages PC n'existent que pour Windows.

**macOS.** Seules les versions DS de 358/2 Days, avec des mods, et de Re:coded sont jouables, avec
KHMelonMix.

Vos mods sont gardés dans votre dossier utilisateur. **Paramètres › Dossier des mods** les déplace
sur un autre disque. Si un jeu est installé deux fois, chaque profil peut choisir son installation.

Les versions publiées en cherchent une nouvelle à l'ouverture, et se mettent à jour quand vous
appuyez sur le bouton de l'avis.

## Créer un mod

**Créer des mods** transforme en mod les fichiers que vous modifiez. Les modèles, les images et les
sons se modifient avec les programmes de votre choix.

1. Choisissez le jeu et appuyez sur **Extraire le jeu**. Ses fichiers sont enregistrés dans le
   dossier de votre choix, et le jeu n'est pas modifié.
2. Modifiez les fichiers que vous voulez dans ce dossier.
3. Appuyez sur **Chercher mes modifications**. Seuls les fichiers que vous avez modifiés vont dans
   le mod.
4. Ajoutez des options si vous le voulez, comme une autre couleur ou d'autres voix. Chaque joueur
   les active ou les désactive.
5. Écrivez le nom, l'auteur et la version, et choisissez une icône.
6. Enregistrez-le comme fichier `.khmod` pour le partager, ou comme dossier avec un `mod.yml` pour
   votre dépôt. Vous pouvez aussi l'ajouter à votre bibliothèque pour l'essayer.

![Créer un mod avec les fichiers d'un jeu](../screenshots/create.png)

Chaque jeu des collections HD occupe de 2 à 9 Go une fois extrait, ou de 14 à 54 Go avec les images
et les sons HD. Kingdom Hearts III, 0.2 et les portages PC n'en ont pas besoin : choisissez le
dossier avec vos fichiers.

[Créer un mod](../mod-creator.md) explique les dossiers, les options et les limites.

## Outils pour créer des mods

**Outils** montre les programmes que la communauté publie sur GitHub : visionneuses, éditeurs,
convertisseurs… Vous pouvez les filtrer par jeu, et ne voir que ceux que vous avez installés.

- Si son auteur l'a préparé, un outil s'installe, s'ouvre, se met à jour et se désinstalle depuis
  l'application. Sinon, il y a un lien vers sa page.
- Chaque outil reste dans son propre dossier. Rien ne change dans les jeux.
  **Paramètres › Dossier des outils** les déplace sur un autre disque.
- Personne ne vérifie ces programmes, l'application demande donc votre accord avant d'en installer
  un. N'installez que ceux en qui vous avez confiance.

![Outils de la communauté, dont un installé](../screenshots/tools.png)

### Montrez votre outil

Ajoutez à votre dépôt GitHub le topic `moogle-workshop-tool`, et celui de chaque jeu avec lequel il
fonctionne. Ce sont les mêmes que [ceux des mods](#montrez-votre-mod-dans-le-catalogue).

Pour qu'on puisse l'installer, ajoutez un `tool.yml` dans le dossier principal :

```yaml
title: BBS Model Editor
description: Opens and changes the models of Birth by Sleep.
windows:
  download: BbsEditor-*.zip
  open: BbsEditor.exe
```

`download` est le nom d'un fichier de votre dernière version, avec `*` à la place de ce qui change.
`open` est le programme à l'intérieur du ZIP. Un `icon.png` dans le dossier principal est son image.
[Outils pour créer des mods](../tools.md) explique tout le reste.

## Montrez votre mod dans le catalogue

Ajoutez deux topics à votre dépôt GitHub : `moogle-workshop` et celui du jeu. S'il fonctionne dans
plusieurs jeux, ajoutez celui de chacun.

| Topic | Jeu |
|---|---|
| `kh1` | Kingdom Hearts Final Mix |
| `recom` | Re:Chain of Memories |
| `kh2` | Kingdom Hearts II Final Mix |
| `bbs` | Birth by Sleep Final Mix |
| `kh3d` | Dream Drop Distance HD |
| `kh02` | 0.2 Birth by Sleep |
| `kh3` | Kingdom Hearts III |
| `khmom` | Melody of Memory |
| `khdays` | 358/2 Days, portage PC et DS |
| `khcoded` | coded, portage PC |
| `khrecoded` | Re:coded |
| `khml` | Missing-Link |

Avec un `mod.yml` dans le dossier principal, on peut ajouter le mod depuis l'application. Sans lui,
le catalogue renvoie vers votre page. Les mods des portages PC n'en ont pas besoin : les dossiers
suffisent, comme l'explique [leur page](../ports-adapter.md).

![Thèmes et langues dans les paramètres](../screenshots/settings.png)

Les captures utilisent des mods d'exemple. Les images des thèmes sont fournies avec l'application et
appartiennent à leurs propriétaires, Square Enix et Disney.

## Compiler

Il vous faut Rust 1.98.0, Node.js 24.20.0 et pnpm 11.24.0.

```sh
corepack enable
corepack prepare pnpm@11.24.0 --activate
pnpm --dir apps/desktop install --frozen-lockfile
pnpm --dir apps/desktop tauri build --no-bundle
```

Le résultat est `target/release/moogle-workshop-desktop.exe`. Pour travailler sur l'interface et voir
les changements aussitôt, utilisez `pnpm --dir apps/desktop tauri:dev`.

Avant d'envoyer un changement :

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
pnpm --dir apps/desktop build
pnpm --dir apps/desktop test
```

GitHub fait les mêmes vérifications sous Windows, Linux et macOS. Un envoi vers `main` qui les réussit
publie aussi une version ; voyez [versions et mises à jour](../release-and-updates.md).

## Comment le code est organisé

| Dossier | Contenu |
|---|---|
| `crates/` | La logique, en petites bibliothèques Rust : formats, jeux, profils, boutiques et installation |
| `apps/desktop/src/` | L'interface, avec un dossier pour chaque partie de l'application |
| `apps/desktop/src-tauri/` | La partie native de l'application |
| `apps/cli/` | Un outil en ligne de commande pour les vérifications |
| `docs/` | Le fonctionnement de chaque partie |

Commencez par l'[architecture](../architecture.md). L'[index de la documentation](../README.md)
contient toutes les pages, en anglais. Les plus utiles :

- [Comment Jouer prépare un profil](../profile-play-workflow.md)
- [Comment les fichiers sont installés et remis en place](../filesystem-transactions.md)
- [D'où peuvent venir les mods](../external-mod-sources.md)
- [Compatibilité avec `mod.yml`](../legacy-repository-compat.md)
- [Le format `.khmod`](../khmod-format.md)
- [Scripts Lua et fichiers DLL](../lua-backend-integration.md)
- [Manette](../controller-navigation.md) et [langues](../localization.md)

Le code est écrit à partir de la documentation publique et du comportement des fichiers. Le code
d'autres gestionnaires de mods n'est pas copié ; voyez la
[politique de salle blanche](../clean-room-policy.md).

Des outils de programmation assistée par IA ont aidé à rendre tout cela possible.
