# Moogle Workshop

[English](../../README.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md) ·
**Italiano** · [Português](README.pt.md) · [日本語](README.ja.md)

Un gestore di mod per le versioni PC di Kingdom Hearts. Aggiungi mod, raggruppale in profili,
scegline uno e premi **Gioca**. I file del gioco tornano al loro posto quando giochi senza mod.

È un progetto della comunità. Non è affiliato a Square Enix o a Disney, né approvato da loro.

![Libreria con una scheda per ogni gioco](../screenshots/library.png)

> [!WARNING]
> Il progetto è ancora sperimentale. Fai una copia dei tuoi salvataggi, e tieni conto che alcune
> mod non funzionano ancora. Se una mod ha bisogno di qualcosa che non è supportato, il gioco non
> viene modificato e l'applicazione spiega il motivo.

## Cosa fa

- Trova i tuoi giochi in Steam ed Epic, o in una cartella a tua scelta.
- Apre dal catalogo la pagina di ogni gioco su Nexus Mods.
- Aggiunge mod dal catalogo, da un link GitHub, da un file `.khmod`, `.zip` o `.pak`, o da una patch
  di KHPCPatchManager.
- Ti avvisa quando una mod ha una nuova versione, e la aggiorna in tutti i suoi profili. Scarica solo
  i file che cambiano.
- Legge le mod con un `mod.yml`. Non serve installare nessun altro gestore.
- Estrae i file di un gioco e [crea una mod](#creare-una-mod) con quelli che modifichi.
- Installa e aggiorna gli [strumenti](#strumenti-per-creare-mod) della comunità.
- Conserva più profili per ogni gioco, con l'ordine e le opzioni di ogni mod. Se due mod modificano lo
  stesso file, vince quella più in alto, e il profilo te lo segnala.
- Prepara il gioco quando premi Gioca, e cambia solo il necessario.
- Fa una copia di ogni file prima di modificarlo. Se qualcosa va storto, torna indietro.
- Chiede prima che una mod esegua il proprio codice (script Lua o file DLL), e lo chiede di nuovo se
  quel codice cambia.
- Funziona con mouse, tastiera o controller, in sette lingue e con quattordici temi. Puoi anche usare
  una tua immagine.

![Profili con le loro mod, e un avviso quando due di esse modificano gli stessi file](../screenshots/profiles.png)

## Giochi

| Gioco | Mod |
|---|---|
| Kingdom Hearts Final Mix | File del gioco, ricette `mod.yml`, Lua e DLL |
| Re:Chain of Memories | File del gioco, Lua e DLL |
| Kingdom Hearts II Final Mix | File del gioco, ricette `mod.yml`, Lua e DLL |
| Birth by Sleep Final Mix | File del gioco, archivi ARC, Lua e DLL |
| Dream Drop Distance HD | File del gioco, Lua e DLL |
| 0.2 Birth by Sleep | File `.pak` |
| Kingdom Hearts III + Re Mind | File `.pak` |
| Melody of Memory | Avvia solo il gioco; le sue mod hanno un proprio programma di installazione |
| 358/2 Days, port per PC | Cartelle di mod e file `.days` |
| coded, port per PC | Cartelle di mod |
| 358/2 Days | File `.days`, con [KHMelonMix](../khmelonmix-integration.md) e la tua ROM |
| Re:coded | Avvia solo il gioco, con KHMelonMix e la tua ROM |

Per i dettagli, guarda [cosa funziona in ogni gioco](../compatibility-matrix.md).

## Installazione

**Windows 10 o 11 (64 bit).** L'applicazione è un solo `.exe`: copialo in una cartella tutta sua e
aprilo. Non cambiargli nome, perché gli aggiornamenti lo cercano. C'è anche un programma di
installazione. Usa Microsoft WebView2, incluso in Windows 11 e nelle versioni aggiornate di
Windows 10.

**Linux e Steam Deck.** L'applicazione è un `.AppImage`: consenti che venga eseguito come programma e
aprilo. Questa parte è nuova e non è ancora stata provata su una vera Steam Deck.

- Apre i giochi di Steam, anche quando Steam viene da Flatpak, e i giochi di Epic che hai installato
  con [Heroic](https://heroicgameslauncher.com/). Ogni gioco usa la versione di Proton o Wine che hai
  scelto lì.
- Apri una volta ogni raccolta da Steam o Heroic prima di usare le mod. Per giocare ai giochi di
  Steam, lascia Steam aperto.
- KHMelonMix funziona in una cartella tutta sua. I port per PC esistono solo per Windows.

**macOS.** Si può giocare solo alle versioni DS di 358/2 Days, con le mod, e di Re:coded, con
KHMelonMix.

Le tue mod sono nella cartella del tuo utente. **Impostazioni › Cartella delle mod** le sposta su un
altro disco. Se un gioco è installato due volte, ogni profilo può scegliere la sua installazione.

Le versioni pubblicate ne cercano una nuova all'apertura, e si aggiornano da sole quando premi il
pulsante dell'avviso.

## Creare una mod

**Crea mod** trasforma in una mod i file che modifichi. I modelli, le immagini e i suoni si modificano
con i programmi che preferisci.

1. Scegli il gioco e premi **Estrai gioco**. I suoi file vengono salvati nella cartella che scegli, e
   il gioco non viene modificato.
2. Modifica i file che vuoi in quella cartella.
3. Premi **Cerca le mie modifiche**. Nella mod vanno solo i file che hai modificato.
4. Aggiungi opzioni se vuoi, come un altro colore o altre voci. Ogni giocatore le attiva o le
   disattiva.
5. Scrivi il nome, l'autore e la versione, e scegli un'icona.
6. Salvala come file `.khmod` per condividerla, o come cartella con un `mod.yml` per il tuo
   repository. Puoi anche aggiungerla alla tua libreria per provarla.

![Creare una mod con i file di un gioco](../screenshots/create.png)

Ogni gioco delle raccolte HD occupa da 2 a 9 GB una volta estratto, o da 14 a 54 GB con le immagini e i
suoni HD. Kingdom Hearts III, 0.2 e i port per PC non ne hanno bisogno: scegli la cartella con i tuoi
file.

[Creare una mod](../mod-creator.md) spiega le cartelle, le opzioni e i limiti.

## Strumenti per creare mod

**Strumenti** mostra i programmi che la comunità pubblica su GitHub: visualizzatori, editor,
convertitori… Puoi filtrarli per gioco, e vedere solo quelli che hai installato.

- Se il suo autore lo ha preparato, uno strumento si installa, si apre, si aggiorna e si disinstalla
  dall'applicazione. Altrimenti c'è un link alla sua pagina.
- Ogni strumento sta in una cartella tutta sua. Nei giochi non cambia nulla.
  **Impostazioni › Cartella degli strumenti** li sposta su un altro disco.
- Nessuno controlla questi programmi, quindi l'applicazione chiede prima di installarne uno. Installa
  solo quelli di cui ti fidi.

![Strumenti della comunità, uno dei quali installato](../screenshots/tools.png)

### Mostra il tuo strumento

Aggiungi al tuo repository GitHub il topic `moogle-workshop-tool`, e quello di ogni gioco con cui
funziona. Sono gli stessi [delle mod](#mostra-la-tua-mod-nel-catalogo).

Per permettere di installarlo, aggiungi un `tool.yml` nella cartella principale:

```yaml
title: BBS Model Editor
description: Opens and changes the models of Birth by Sleep.
windows:
  download: BbsEditor-*.zip
  open: BbsEditor.exe
```

`download` è il nome di un file della tua ultima versione, con `*` nella parte che cambia. `open` è il
programma dentro lo ZIP. Un `icon.png` nella cartella principale è la sua immagine.
[Strumenti per creare mod](../tools.md) spiega tutto il resto.

## Mostra la tua mod nel catalogo

Aggiungi due topic al tuo repository GitHub: `moogle-workshop` e quello del gioco. Se funziona in più
giochi, aggiungi quello di ognuno.

| Topic | Gioco |
|---|---|
| `kh1` | Kingdom Hearts Final Mix |
| `recom` | Re:Chain of Memories |
| `kh2` | Kingdom Hearts II Final Mix |
| `bbs` | Birth by Sleep Final Mix |
| `kh3d` | Dream Drop Distance HD |
| `kh02` | 0.2 Birth by Sleep |
| `kh3` | Kingdom Hearts III |
| `khmom` | Melody of Memory |
| `khdays` | 358/2 Days, port per PC e DS |
| `khcoded` | coded, port per PC |
| `khrecoded` | Re:coded |
| `khml` | Missing-Link |

Con un `mod.yml` nella cartella principale, la mod si può aggiungere dall'applicazione. Senza, il
catalogo rimanda alla tua pagina. Le mod dei port per PC non ne hanno bisogno: bastano le cartelle,
come spiega [la loro pagina](../ports-adapter.md).

![Temi e lingue nelle impostazioni](../screenshots/settings.png)

Le schermate usano mod di esempio. Le immagini dei temi sono incluse nell'applicazione e appartengono
ai loro proprietari, Square Enix e Disney.

## Compilare

Servono Rust 1.98.0, Node.js 24.20.0 e pnpm 11.24.0.

```sh
corepack enable
corepack prepare pnpm@11.24.0 --activate
pnpm --dir apps/desktop install --frozen-lockfile
pnpm --dir apps/desktop tauri build --no-bundle
```

Il risultato è `target/release/moogle-workshop-desktop.exe`. Per lavorare sull'interfaccia e vedere
subito le modifiche, usa `pnpm --dir apps/desktop tauri:dev`.

Prima di inviare una modifica:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
pnpm --dir apps/desktop build
pnpm --dir apps/desktop test
```

GitHub esegue gli stessi controlli su Windows, Linux e macOS. Un push su `main` che li supera pubblica
anche una versione; guarda [versioni e aggiornamenti](../release-and-updates.md).

## Com'è organizzato il codice

| Cartella | Contenuto |
|---|---|
| `crates/` | La logica, in piccole librerie Rust: formati, giochi, profili, negozi e installazione |
| `apps/desktop/src/` | L'interfaccia, con una cartella per ogni parte dell'applicazione |
| `apps/desktop/src-tauri/` | La parte nativa dell'applicazione |
| `apps/cli/` | Uno strumento a riga di comando per i controlli |
| `docs/` | Come funziona ogni parte |

Comincia dall'[architettura](../architecture.md). L'[indice della documentazione](../README.md) ha
tutte le pagine, in inglese. Le più utili:

- [Come Gioca prepara un profilo](../profile-play-workflow.md)
- [Come i file vengono installati e ripristinati](../filesystem-transactions.md)
- [Da dove possono venire le mod](../external-mod-sources.md)
- [Compatibilità con `mod.yml`](../legacy-repository-compat.md)
- [Il formato `.khmod`](../khmod-format.md)
- [Script Lua e file DLL](../lua-backend-integration.md)
- [Controller](../controller-navigation.md) e [lingue](../localization.md)

Il codice è scritto a partire dalla documentazione pubblica e da come si comportano i file. Il codice
di altri gestori di mod non viene copiato; guarda la
[politica clean room](../clean-room-policy.md).

Strumenti di programmazione assistiti dall'IA hanno aiutato a rendere possibile tutto questo.
