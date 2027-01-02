# The window

The desktop application is made with Tauri 2: the interface is a web page inside a window,
and everything that touches files or the internet is in Rust.

## Security

- The interface only receives plain data. It cannot read files, use the internet, or run
  programs. The only file that it opens is the picture that the player chooses for a theme.
- Reading packages, checking them, saving the library and finding the games are only in
  Rust, with limits of size.
- The interface has permission for the basic functions of the window, the windows to open
  and save files, the signed updates, and the restart after an update. Nothing else.
- The content policy only allows the files of the application and its own messages. The
  development version also allows the local address of Vite.
- Nothing about the user is sent anywhere.

## Search

The button of the top bar, Ctrl+K or Cmd+K open the search. It looks in the games, the mods
and the profiles, without the internet. Capital letters and accents do not matter, and it
shows 50 results at most. Choosing one opens its page and puts the focus on it; it does not
start or change anything.

## Themes

Settings offers the default theme and one for each Kingdom Hearts game. The
choice is stored in `localStorage` as `moogle-workshop.theme`; an unknown value
falls back to the default.

- `themes.ts` holds the two background colors, the accent, the decorative glow
  and the framing of the picture of each theme. Every other color is derived from
  them and set as a custom property on `<html>` before the first render.
  Stylesheets use those properties instead of literal colors.
- Library cards, profiles and game badges keep the colors and picture of their
  own game in every theme.
- Accents follow the color of each game's official logo, for example red for
  358/2 Days and yellow for Re:coded.
- `themes.test.ts` requires a contrast of at least 4.5:1 for text, accents and
  button labels, and a distinct theme for every supported game. A PC port shares the
  theme of its original.

### Pictures

The pictures are in `src/assets/themes`, one for each theme and with its name. They
are part of the application, so it does not read the games or use the internet to show
them. They are official pictures of the games and belong to Square Enix and Disney;
the license of the code does not cover them.

To add a theme, add one entry to `themes` and one picture with the same name. A test
checks that no picture is missing. To give a game its own colors, map its identifier
in `gameThemes`.

### The picture of the player

The player can also use a picture of their own. `picture.ts` makes it smaller, at most
1920 pixels, and finds its main colors. `customTheme.ts` makes the palette: dark surfaces
of the same hue, and an accent as light as the text needs. The player can change the
accent, and show the picture in the whole window or only in the corner. In the whole
window, a light picture is covered more than a dark one, so the text is always readable.

The picture and its colors are stored in `localStorage` as `moogle-workshop.theme.custom`,
so the theme does not depend on the original file and nothing is sent anywhere.

Each game of the library can have a picture too, at most 960 pixels wide or high. They are in
`localStorage`, one for each game, as `moogle-workshop.game-picture.<game>`. The colors of the
card stay the ones of the game.

## Report a problem

The form is in `src/features/reports`, and `src-tauri/src/reports.rs` sends it to the website, which opens an
issue with it. The application cannot have the key for that, because anybody could take it out of the program.

It sends what the player wrote, the game and its store, the pictures, the version of the application, the
system and the language. Nothing else, and only when the player presses **Send**. The pictures are made again
before that, so they lose the place and the camera that a file can say.

It can also send one file, such as a save, of at most 25 MB. It goes in a ZIP after the rest. The issue has a
link to it, but only the maker of the application can open it, because a save can say whose it is.

If it cannot be sent, the form stays as it was, with a link that opens GitHub with the same text.

## Icon

The app icon is stored as `app-icon.png`: the logo of `src/assets/logo-mw.png` on
a light tile, because the dark logo alone disappears on a dark taskbar. Desktop
PNG, ICO, ICNS, and Windows tile sizes are generated from it with `tauri icon`.
