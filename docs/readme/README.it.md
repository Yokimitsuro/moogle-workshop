# Moogle Workshop

[English](../../README.md) · [Español](README.es.md) · [Deutsch](README.de.md) ·
[Français](README.fr.md) · **Italiano** · [Português](README.pt.md) · [日本語](README.ja.md)

**Il modo più semplice per giocare a Kingdom Hearts con le mod su PC.** Aggiungi le mod che ti
piacciono, premi **Gioca** e il gioco è fatto. Vuoi tornare al gioco originale? Gioca senza mod e
tutto torna com'era.

![La tua libreria, con tutti i giochi](../screenshots/library.png)

> [!WARNING]
> Moogle Workshop è ancora alle prime versioni. Fai una copia dei tuoi salvataggi e non stupirti se
> qualche mod non funziona ancora.

## Download

Scarica l'[ultima versione](https://github.com/Yokimitsuro/moogle-workshop/releases/latest) per il
tuo sistema:

| Sistema | File |
|---|---|
| Windows 10 e 11 | `windows-setup.exe`, oppure `moogle-workshop-desktop.exe` se preferisci non installare niente |
| Linux e Steam Deck | `linux.AppImage` |
| macOS | `macos-arm64.dmg`, oppure `macos-x64.dmg` se il tuo Mac è Intel |

Da lì in poi, l'applicazione ti avvisa quando esce una nuova versione e si aggiorna con un clic.

- **Windows:** se compare un avviso di app non riconosciuta, premi *Ulteriori informazioni* e poi
  *Esegui comunque*. Se usi il file `.exe` senza installarlo, tienilo in una cartella a parte e non
  rinominarlo.
- **Linux e Steam Deck:** rendi eseguibile il file e aprilo. Funziona con i tuoi giochi di Steam e con
  quelli di Epic che hai su [Heroic](https://heroicgameslauncher.com/). Prima di usare le mod, avvia
  ogni raccolta da lì almeno una volta. Non è ancora stato provato su uno Steam Deck vero.
- **macOS:** funziona con i giochi di Steam e di Epic che hai in
  [CrossOver](https://www.codeweavers.com/crossover), e con quelli di Epic che hai su Heroic. Prima
  di usare le mod, avvia ogni raccolta da lì almeno una volta. [Non è ancora stato provato con i giochi
  veri](../mac.md): se lo provi, [raccontaci com'è andata](https://github.com/Yokimitsuro/moogle-workshop/issues).

## Come si usa

1. **Aprilo.** Trova da solo i tuoi giochi di Steam ed Epic. Se ne manca uno, scegli la sua cartella
   nelle **Impostazioni**.
2. **Aggiungi le mod** dal catalogo, con un link di GitHub o con un file che hai scaricato.
3. **Crea un profilo** e mettici le mod che vuoi.
4. **Premi Gioca.** Moogle Workshop prepara il gioco e lo avvia.

## Cos'altro puoi fare

- **Avere più profili per ogni gioco**, ciascuno con le sue mod, il suo ordine e le sue opzioni.
- **Sapere se due mod sono in conflitto.** Il profilo te lo dice, e vince quella più in alto
  nell'elenco.
- **Tenere aggiornate le mod.** Sai quando esce una nuova versione, e si scarica solo quello che è
  cambiato.
- **Scoprire nuove mod** nel catalogo, che ti porta anche alla pagina di ogni gioco su Nexus Mods.
- **Usare le mod che hai già.** Funzionano quelle con un `mod.yml` e le patch di KHPCPatchManager, senza
  installare altro.
- **Modificare i tuoi salvataggi** e portarli da una parte all'altra: Steam, Epic, Microsoft Store, Switch, PS2, PS3,
  PS4, PSP, DS o GBA. È una novità, e quelli delle console [non sono ancora stati provati](../save-editor.md).
- **Sistemarlo come piace a te.** Mouse, tastiera o controller, sette lingue e sedici temi, oppure
  una tua immagine di sfondo.

| Profili | Temi |
|---|---|
| ![Un profilo che segnala due mod in conflitto](../screenshots/profiles.png) | ![Alcuni dei temi, nelle Impostazioni](../screenshots/settings.png) |
| **Crea mod** | **Strumenti** |
| ![Creazione di una mod dai file di un gioco](../screenshots/create.png) | ![Strumenti fatti dalla comunità](../screenshots/tools.png) |

## Giochi

| Gioco | Mod |
|---|---|
| **HD 1.5+2.5:** Final Mix, Re:Chain of Memories, II Final Mix e Birth by Sleep | Sì |
| **HD 2.8:** Dream Drop Distance e 0.2 | Sì |
| **Kingdom Hearts III** e Re Mind | Sì |
| **358/2 Days** e **coded**, i port per PC | Sì, su Windows |
| **358/2 Days** e **Re:coded**, i giochi per DS | Sì, con KHMelonMix e la tua ROM |
| **Melody of Memory** | Sì |

KHMelonMix è un emulatore. Puoi installarlo dalle **Impostazioni**, come il port di 358/2 Days. Le
ROM non vengono mai scaricate.

## Domande frequenti

**Può rovinarmi il gioco?**
Non dovrebbe: prima di toccare un file, salva una copia dell'originale. Per riavere gli originali,
gioca senza mod o premi **Ripristina originali** nelle **Impostazioni**.

**Le mod sono sicure?**
Le pubblicano i loro autori e nessuno le controlla prima, quindi usa quelle di persone di cui ti fidi.
Se una mod ha del codice suo (script o file DLL), l'applicazione te lo chiede prima di eseguirlo.

**Dove sono le mie mod? Posso spostarle?**
Nella tua cartella utente. Se occupano troppo, portale su un altro disco in **Impostazioni › Cartella
delle mod**. Per gli strumenti è lo stesso: **Impostazioni › Cartella degli strumenti**.

**Ho lo stesso gioco su Steam e su Epic. Quale viene usato?**
Quello che vuoi tu: ogni profilo può usare un'installazione diversa.

**Posso giocare con Archipelago?**
Sì, in Kingdom Hearts, Kingdom Hearts II e Birth by Sleep. Premi **Aggiungi seed** e scegli il tuo
file: ogni seed ha il suo profilo e i suoi salvataggi, con le mod che le servono già in ordine. [Ecco
come si fa](../archipelago.md).

**Posso avere salvataggi separati per una mod?**
Sì. In **Profili**, spunta **Salvataggi separati per questo profilo**: i tuoi non vengono toccati e
tornano quando chiudi il gioco. [Altre informazioni](../profile-saves.md).

**Una mod non mi funziona.**
Guarda prima [cosa funziona in ogni gioco](../compatibility-matrix.md). Se dovrebbe andare,
[faccelo sapere](https://github.com/Yokimitsuro/moogle-workshop/issues) e dicci di quale mod e di
quale gioco si tratta.

## Crea le tue mod

In **Crea mod**, estrai i file di un gioco, modifica quello che vuoi con i programmi che usi di solito
e premi **Cerca le mie modifiche**. L'applicazione raccoglie tutto quello che hai cambiato e ti prepara
la mod, pronta da condividere.

I file di KH III, 0.2 e Melody of Memory sono cifrati. Per estrarli ti serve la chiave del gioco, che
l'applicazione non include. Se hai già i tuoi file, puoi usarli direttamente.

In **Strumenti** trovi visualizzatori, editor e altri programmi fatti dalla comunità. Alcuni si
installano e si aggiornano direttamente da lì, gli altri ti portano alla loro pagina.

- [Guida per creare una mod](../making-mods.md), passo dopo passo
- [Guida per pubblicare uno strumento](../making-tools.md), così si può installare da lì
- [Come far comparire la tua mod o il tuo strumento nell'applicazione](../publishing.md)

## Per saperne di più

Queste pagine e le guide sono in inglese.

- [Collaborare](../../CONTRIBUTING.md): idee, bug, traduzioni e codice
- [Documentazione](../README.md): come funziona all'interno
- [Sicurezza](../../SECURITY.md): cosa fare se trovi una falla
- [Licenza](../../LICENSE): è gratuito e puoi aiutare a migliorarlo. Per pubblicarlo altrove o usare il
  suo codice in un altro progetto, bisogna chiedere il permesso

---

È un progetto della comunità, senza alcun legame con Square Enix o Disney, a cui appartengono Kingdom
Hearts e le immagini dei temi. Le mod nelle schermate sono di esempio.

Le mod e gli strumenti appartengono a chi li crea, e ognuno ha la propria licenza.

Per lo sviluppo sono stati usati strumenti di programmazione con IA.
