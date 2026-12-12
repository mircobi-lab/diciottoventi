# Diciottoventi

Controllo del mixer della Focusrite Scarlett 18i20 di prima generazione (USB 1235:800c), scritto in Rust da MBStudio91.

Scarlett Mix Control non funziona più da macOS Tahoe 26 in poi. La scheda continua a suonare perché è class compliant, ma routing, matrice e volumi delle uscite restano bloccati sull'ultima configurazione salvata. Diciottoventi parla direttamente con la scheda via USB e prende il posto del software originale.

Ci sono due programmi. L'app Diciottoventi ha l'interfaccia MBStudio91: pannello frontale e retro come la scheda, uscite, matrice e canali verso il computer. Il programma `diciottoventi` a riga di comando fa le stesse cose da Terminale.

## App

Scarica `Diciottoventi-app-macos.zip` dalla release "ultima":
https://github.com/mircobi-lab/diciottoventi/releases/download/ultima/Diciottoventi-app-macos.zip

L'app non è firmata con un certificato Apple. Dopo averla scompattata e spostata in Applicazioni, al primo avvio:

```
xattr -cr /Applications/Diciottoventi.app
```

Pagine:

- **Pannello**: frontale con i livelli degli ingressi e le manopole Monitor (uscite 1/2), Cuffia 1 (7/8) e Cuffia 2 (9/10); retro con un selettore sotto ogni presa di uscita. Il guadagno degli ingressi si regola con le manopole della scheda, il software non lo controlla.
- **Uscite**: le 10 coppie con sorgente, fader e muto.
- **Matrice**: 18 ingressi per 8 mix. Trascina su e giù o usa la rotella; doppio clic = 0 dB, alt-clic = spento.
- **Verso il computer**: cosa arriva al Mac su ciascuno dei 18 canali.

Senza scheda collegata l'app propone la modalità demo, che non tocca l'USB.

I misuratori degli ingressi sono sperimentali: il formato dei valori va ancora verificato sulla scheda con `diciottoventi misure`.

## Scaricare

L'ultima compilazione si scarica senza login da qui: https://github.com/mircobi-lab/diciottoventi/releases/download/ultima/diciottoventi-macos-universale.zip. La stessa versione è anche nella scheda Actions. Il binario è universale e gira sia sui Mac Intel sia sui Mac Apple silicon, da Catalina 10.15 in su.

Il binario non è firmato con un certificato Apple. Al primo avvio togli la quarantena:

```
cd ~/Downloads
unzip diciottoventi-macos-universale.zip
xattr -d com.apple.quarantine diciottoventi
chmod +x diciottoventi
```

## Primo test (sola lettura)

```
./diciottoventi elenca
./diciottoventi prova
```

`prova` legge clock, aggancio, frequenza e la sorgente dell'uscita 1, senza cambiare nulla. Fai partire la prova due volte: la prima a scheda ferma, la seconda mentre suona un brano. Se l'audio non si interrompe e arrivano 4 letture su 4, il controllo da Rust funziona anche mentre macOS usa la scheda.

## Comandi

| Comando | Cosa fa |
|---|---|
| `stato` | Sorgente e volume delle 20 uscite |
| `uscita 1 analog1` | Collega una sorgente a un'uscita (1-20) |
| `volume 1 -10` | Volume di un'uscita in dB, da -128 a +6 (0 = tutte) |
| `muto 3 si` | Muto di un'uscita (`si` / `no`) |
| `matrice 1 analog1` | Sorgente di un ingresso della matrice (1-18) |
| `nodo 1 a -6` | Guadagno dell'ingresso 1 verso il Mix A |
| `registra 1 analog1` | Cosa arriva al computer sul canale 1-18 |
| `clock interno` | Sorgente di clock: `interno`, `spdif`, `adat` |
| `salva` | Scrive le impostazioni nella memoria della scheda |
| `diagnosi` | Legge tutto e dice quali valori la scheda non rilegge |
| `misure` | Stampa 10 letture grezze dei misuratori dei 18 ingressi |

Nomi delle sorgenti: `pcm1`…`pcm20` (dal computer), `analog1`…`analog8`, `spdif1`, `spdif2`, `adat1`…`adat8`, `mixa`…`mixh`, `off`.

Se aggiungi `--simula` a qualsiasi comando, il programma stampa i pacchetti USB invece di inviarli. Va bene per controllare cosa farebbe senza toccare la scheda.

Le uscite vanno a coppie: 1-2 Monitor, 3-4 Line 3/4, … 9-10 Line 9/10, 11-12 S/PDIF, 13-20 ADAT.

## Da dove viene il protocollo

I fatti del protocollo (numeri delle unità, richieste USB, formato dei valori) vengono dalla documentazione nel driver ALSA `sound/usb/mixer_scarlett.c` del kernel Linux, di Tobias Hoffmann, Robin Gareus e Chris J Arges. Il codice Rust è scritto da zero e non copia il driver.

Riassunto in `src/protocollo.rs`:

- tutte le richieste sono di classe Audio, con destinatario Interfaccia, sull'endpoint 0
- `wIndex = (unità << 8) | interfaccia`, `wValue = (controllo << 8) | canale`
- unità 0x0a master, 0x28 clock, 0x29 frequenza, 0x32 ingressi matrice, 0x33 uscite, 0x34 registrazione, 0x3c guadagni matrice
- volumi in S16 = dB × 256, sorgenti in S16 con -1 = spento
- salvataggio: richiesta 0x03 su 0x3c, wValue 0x005a, dato 0xa5

## Stato

- [x] protocollo e test del formato dei pacchetti
- [x] riga di comando con modalità simulata
- [x] compilazione su GitHub Actions, binario universale per Intel e Apple silicon
- [x] letture sulla scheda vera (4 su 4)
- [x] app con interfaccia MBStudio91 (Tauri)
- [ ] verifica delle scritture sulla scheda vera
- [ ] formato dei misuratori
- [ ] preset, MIDI Learn
