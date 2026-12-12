//! Diciottoventi: controllo del mixer della Focusrite Scarlett 18i20 di prima
//! generazione, scritto in Rust. Prototipo a riga di comando.


use clap::{Parser, Subcommand};
use diciottoventi::protocollo::{self as p, Clock, Sorgente};
use diciottoventi::usb::{self, Canale, Scheda, Simulata};

#[derive(Parser)]
#[command(name = "diciottoventi", version, about = "Mixer della Scarlett 18i20 prima generazione (MBStudio91)")]
struct Cli {
    /// Non invia nulla alla scheda: stampa i pacchetti USB che invierebbe
    #[arg(long, global = true)]
    simula: bool,
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Elenca le schede Focusrite collegate
    Elenca,
    /// Test di sola lettura: clock, aggancio e frequenza. Non cambia nulla.
    Prova,
    /// Mostra instradamento e volume di tutte le 20 uscite
    Stato,
    /// Collega una sorgente a un'uscita. Es: uscita 1 analog1 | uscita 3 mixa | uscita 2 off
    Uscita { uscita: u8, sorgente: String },
    /// Volume di un'uscita (1-20, 0 = tutte) in dB, da -128 a +6
    Volume {
        uscita: u8,
        #[arg(allow_hyphen_values = true)]
        db: i32,
    },
    /// Muto di un'uscita (1-20, 0 = tutte): si | no
    Muto { uscita: u8, stato: String },
    /// Collega una sorgente a un ingresso della matrice (1-18)
    Matrice { ingresso: u8, sorgente: String },
    /// Guadagno di un nodo della matrice: ingresso 1-18, mix A-H, dB
    Nodo {
        ingresso: u8,
        mix: char,
        #[arg(allow_hyphen_values = true)]
        db: i32,
    },
    /// Sceglie cosa arriva al computer sul canale di registrazione 1-18
    Registra { canale: u8, sorgente: String },
    /// Sorgente di clock: interno | spdif | adat
    Clock { sorgente: String },
    /// Salva le impostazioni nella memoria della scheda
    Salva,
    /// Legge tutti i valori e dice quali non rispondono
    Diagnosi,
    /// Legge 10 volte i misuratori dei 18 ingressi e stampa i valori grezzi (per verificare il formato)
    Misure,
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = esegui(cli) {
        eprintln!("Errore: {e}");
        std::process::exit(1);
    }
}

fn esegui(cli: Cli) -> Result<(), String> {
    if let Comando::Elenca = cli.comando {
        let l = usb::elenca()?;
        if l.is_empty() {
            println!("Nessuna scheda Focusrite collegata.");
        }
        for (pid, nome, seriale) in l {
            let nota = if pid == p::PID_18I20 { "  <- Scarlett 18i20 1a gen, supportata" } else { "" };
            println!("1235:{pid:04x}  {nome}  seriale {seriale}{nota}");
        }
        return Ok(());
    }

    let canale: Box<dyn Canale> = if cli.simula { Box::new(Simulata) } else { Box::new(Scheda::apri()?) };
    let c = canale.as_ref();
    let i = c.intf();

    match cli.comando {
        Comando::Elenca => unreachable!(),
        Comando::Prova => prova(c),
        Comando::Stato => stato(c),
        Comando::Uscita { uscita, sorgente } => {
            controlla(uscita, 1, p::USCITE, "uscita")?;
            let s = sorgente_da(&sorgente)?;
            c.scrivi(&p::instradamento_uscita(uscita, i), &p::sorgente_in_byte(s))?;
            println!("Uscita {uscita} <- {}", s.nome());
            Ok(())
        }
        Comando::Volume { uscita, db } => {
            controlla(uscita, 0, p::USCITE, "uscita")?;
            if !(p::DB_MIN..=p::DB_MAX).contains(&db) {
                return Err(format!("il volume va da {} a +{} dB", p::DB_MIN, p::DB_MAX));
            }
            c.scrivi(&p::volume_master(uscita, i), &p::db_in_byte(db))?;
            println!("Volume uscita {uscita}: {db} dB");
            Ok(())
        }
        Comando::Muto { uscita, stato } => {
            controlla(uscita, 0, p::USCITE, "uscita")?;
            let muto = match stato.to_ascii_lowercase().as_str() {
                "si" | "sì" | "on" | "1" => 1i16,
                "no" | "off" | "0" => 0,
                _ => return Err("scrivi si oppure no".into()),
            };
            c.scrivi(&p::muto_master(uscita, i), &muto.to_le_bytes())?;
            println!("Uscita {uscita}: {}", if muto == 1 { "MUTO" } else { "attiva" });
            Ok(())
        }
        Comando::Matrice { ingresso, sorgente } => {
            controlla(ingresso, 1, p::MATRICE_IN, "ingresso della matrice")?;
            let s = sorgente_da(&sorgente)?;
            if !s.ammessa_in_matrice() {
                return Err("un Mix non puo' entrare nella matrice".into());
            }
            c.scrivi(&p::instradamento_matrice(ingresso, i), &p::sorgente_in_byte(s))?;
            println!("Matrice ingresso {ingresso} <- {}", s.nome());
            Ok(())
        }
        Comando::Nodo { ingresso, mix, db } => {
            controlla(ingresso, 1, p::MATRICE_IN, "ingresso della matrice")?;
            let m = mix.to_ascii_lowercase();
            if !m.is_ascii_lowercase() || (m as u8 - b'a') >= p::MATRICE_OUT {
                return Err("il mix va da A a H".into());
            }
            if !(p::DB_MIN..=p::DB_MAX).contains(&db) {
                return Err(format!("il guadagno va da {} a +{} dB", p::DB_MIN, p::DB_MAX));
            }
            c.scrivi(&p::guadagno_matrice(ingresso, m as u8 - b'a', i), &p::db_in_byte(db))?;
            println!("Nodo ingresso {ingresso} -> Mix {}: {db} dB", m.to_ascii_uppercase());
            Ok(())
        }
        Comando::Registra { canale, sorgente } => {
            controlla(canale, 1, p::CANALI_REGISTRAZIONE, "canale di registrazione")?;
            let s = sorgente_da(&sorgente)?;
            c.scrivi(&p::instradamento_registrazione(canale, i), &p::sorgente_in_byte(s))?;
            println!("Registrazione canale {canale} <- {}", s.nome());
            Ok(())
        }
        Comando::Clock { sorgente } => {
            let k = Clock::da_testo(&sorgente).ok_or("scrivi interno, spdif oppure adat")?;
            c.scrivi(&p::clock(i), &[k as u8])?;
            println!("Clock: {}", k.nome());
            Ok(())
        }
        Comando::Diagnosi => {
            let s = diciottoventi::mixer::leggi_tutto(c);
            println!("Valori letti con errore: {}", s.errori);
            if s.errori > 0 {
                println!("Quali: {}", diciottoventi::mixer::riassunto_non_letti(&s.non_letti));
                // ripete la prima lettura fallita per mostrare l'errore preciso
                if let Some(primo) = s.non_letti.first() {
                    let (g, k) = primo.split_once(':').unwrap_or((primo.as_str(), "1"));
                    let n: u8 = k.split('.').next().and_then(|x| x.parse().ok()).unwrap_or(1);
                    let r = match g {
                        "matrice" => Some(p::instradamento_matrice(n, i)),
                        "registra" => Some(p::instradamento_registrazione(n, i)),
                        "uscita" => Some(p::instradamento_uscita(n, i)),
                        "volume" => Some(p::volume_master(n, i)),
                        "muto" => Some(p::muto_master(n, i)),
                        _ => None,
                    };
                    if let Some(r) = r {
                        match c.leggi(&r, 2) {
                            Ok(b) => println!("Ripetuta {primo}: risposta {b:02x?}"),
                            Err(e) => println!("Ripetuta {primo}: {e}"),
                        }
                    }
                }
            }
            Ok(())
        }
        Comando::Misure => {
            for _ in 0..10 {
                let v = diciottoventi::mixer::leggi_misure(c)?;
                println!("{v:?}");
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
            Ok(())
        }
        Comando::Salva => {
            c.scrivi(&p::salva(i), &p::DATO_SALVA)?;
            println!("Impostazioni salvate nella scheda.");
            Ok(())
        }
    }
}

fn controlla(n: u8, min: u8, max: u8, cosa: &str) -> Result<(), String> {
    if (min..=max).contains(&n) { Ok(()) } else { Err(format!("{cosa} va da {min} a {max}")) }
}

fn sorgente_da(t: &str) -> Result<Sorgente, String> {
    Sorgente::da_testo(t).ok_or_else(|| {
        format!("sorgente \"{t}\" non valida. Esempi: pcm1..pcm20, analog1..analog8, spdif1, spdif2, adat1..adat8, mixa..mixh, off")
    })
}

/// Test di sola lettura. Se passa mentre la scheda suona, la strada e' aperta.
fn prova(c: &dyn Canale) -> Result<(), String> {
    let i = c.intf();
    println!("Interfaccia Audio Control: {i}");
    let mut ok = 0;

    match c.leggi(&p::clock(i), 1) {
        Ok(b) => {
            ok += 1;
            let nome = b.first().and_then(|&x| Clock::da_byte(x)).map(|k| k.nome()).unwrap_or("sconosciuto");
            println!("Clock:      {nome}  (byte {b:02x?})");
        }
        Err(e) => println!("Clock:      ERRORE {e}"),
    }
    match c.leggi(&p::sync(i), 1) {
        Ok(b) => {
            ok += 1;
            println!("Aggancio:   {}  (byte {b:02x?})", if b.first() == Some(&1) { "agganciato" } else { "non agganciato" });
        }
        Err(e) => println!("Aggancio:   ERRORE {e}"),
    }
    match c.leggi(&p::frequenza(i), 4) {
        Ok(b) if b.len() >= 4 => {
            ok += 1;
            println!("Frequenza:  {} Hz", u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        }
        Ok(b) => println!("Frequenza:  risposta corta {b:02x?}"),
        Err(e) => println!("Frequenza:  ERRORE {e}"),
    }
    match c.leggi(&p::instradamento_uscita(1, i), 2) {
        Ok(b) => {
            ok += 1;
            let s = p::byte_in_sorgente(&b).map(|s| s.nome()).unwrap_or_else(|| format!("codice {b:02x?}"));
            println!("Uscita 1:   {s}");
        }
        Err(e) => println!("Uscita 1:   ERRORE {e}"),
    }

    println!();
    if c.simulata() {
        println!("Simulazione: nessun dato vero letto. Togli --simula per provare con la scheda.");
        return Ok(());
    }
    if ok == 4 {
        println!("RISULTATO: 4 letture su 4. Il controllo del mixer da Rust funziona.");
        println!("Ripeti il test con musica in riproduzione: se l'audio non si interrompe, si puo' procedere con l'interfaccia grafica.");
        Ok(())
    } else {
        Err(format!("{ok} letture su 4 riuscite. Copia questo output e mandalo per l'analisi."))
    }
}

fn stato(c: &dyn Canale) -> Result<(), String> {
    let i = c.intf();
    println!("{:<4} {:<14} {:<14} {:>8}", "N.", "Coppia", "Sorgente", "Volume");
    for u in 1..=p::USCITE {
        let sorg = c
            .leggi(&p::instradamento_uscita(u, i), 2)
            .ok()
            .and_then(|b| p::byte_in_sorgente(&b))
            .map(|s| s.nome())
            .unwrap_or_else(|| "?".into());
        let vol = c
            .leggi(&p::volume_master(u, i), 2)
            .ok()
            .and_then(|b| p::byte_in_db(&b))
            .map(|d| format!("{d} dB"))
            .unwrap_or_else(|| "?".into());
        let lato = if u % 2 == 1 { "L" } else { "R" };
        let coppia = format!("{} {lato}", p::COPPIE[((u - 1) / 2) as usize]);
        println!("{u:<4} {coppia:<14} {sorg:<14} {vol:>8}");
    }
    Ok(())
}
