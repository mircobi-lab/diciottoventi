//! Stato completo del mixer: lettura di tutto e scrittura di un singolo controllo.
//! Usato sia dalla riga di comando sia dall'app.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::protocollo::{self as p, Richiesta, Sorgente};
use crate::usb::Canale;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Uscita {
    /// Codice sorgente (-1 spento, 0-19 PCM, 20-27 analogici, 28-29 S/PDIF, 30-37 ADAT, 38-45 Mix A-H).
    pub sorgente: i16,
    /// dB, da -128 a +6.
    pub volume: i32,
    pub muto: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatoMixer {
    pub clock: u8,
    pub agganciato: bool,
    pub frequenza: u32,
    pub uscite: Vec<Uscita>,
    /// Sorgente dei 18 ingressi della matrice.
    pub matrice_ingressi: Vec<i16>,
    /// Guadagni [ingresso 0..18][mix 0..8] in dB.
    pub matrice_guadagni: Vec<Vec<i32>>,
    /// Sorgente dei 18 canali verso il computer.
    pub registrazione: Vec<i16>,
    /// Letture non riuscite (0 = tutto letto).
    pub errori: u32,
    /// Quali valori non hanno risposto, es. "matrice:3", "registra:12", "nodo:1.4".
    pub non_letti: Vec<String>,
}

/// Un singolo cambio richiesto dall'interfaccia.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Cambio {
    Uscita { uscita: u8, sorgente: i16 },
    Volume { uscita: u8, db: i32 },
    Muto { uscita: u8, muto: bool },
    Matrice { ingresso: u8, sorgente: i16 },
    Nodo { ingresso: u8, mix: u8, db: i32 },
    Registra { canale: u8, sorgente: i16 },
    Clock { clock: u8 },
}

struct Errori {
    n: u32,
    nomi: Vec<String>,
}

impl Errori {
    fn segna(&mut self, nome: String) {
        self.n += 1;
        self.nomi.push(nome);
    }
}

fn leggi_i16(c: &dyn Canale, r: &Richiesta, err: &mut Errori, nome: impl FnOnce() -> String) -> Option<i16> {
    match c.leggi(r, 2) {
        Ok(b) if b.len() >= 2 => Some(i16::from_le_bytes([b[0], b[1]])),
        _ => {
            err.segna(nome());
            None
        }
    }
}

pub fn leggi_tutto(c: &dyn Canale) -> StatoMixer {
    let i = c.intf();
    let mut e = Errori { n: 0, nomi: Vec::new() };

    let clock = match c.leggi(&p::clock(i), 1) {
        Ok(b) if !b.is_empty() => b[0],
        _ => {
            e.segna("clock".into());
            1
        }
    };
    let mut err_sync = 0;
    let (agganciato, frequenza) = leggi_sync(c, &mut err_sync);
    if err_sync > 0 {
        e.segna("sync".into());
    }

    let mut uscite = Vec::new();
    for u in 1..=p::USCITE {
        let sorgente = leggi_i16(c, &p::instradamento_uscita(u, i), &mut e, || format!("uscita:{u}")).unwrap_or(-1);
        let volume = leggi_i16(c, &p::volume_master(u, i), &mut e, || format!("volume:{u}"))
            .map(|v| (v as i32 / 256).clamp(p::DB_MIN, p::DB_MAX))
            .unwrap_or(0);
        let muto = leggi_i16(c, &p::muto_master(u, i), &mut e, || format!("muto:{u}")).map(|v| v != 0).unwrap_or(false);
        uscite.push(Uscita { sorgente, volume, muto });
    }

    let mut matrice_ingressi = Vec::new();
    let mut matrice_guadagni = Vec::new();
    for ing in 1..=p::MATRICE_IN {
        matrice_ingressi.push(leggi_i16(c, &p::instradamento_matrice(ing, i), &mut e, || format!("matrice:{ing}")).unwrap_or(-1));
        let riga = (0..p::MATRICE_OUT)
            .map(|m| {
                leggi_i16(c, &p::guadagno_matrice(ing, m, i), &mut e, || format!("nodo:{ing}.{m}"))
                    .map(|v| (v as i32 / 256).clamp(p::DB_MIN, p::DB_MAX))
                    .unwrap_or(p::DB_MIN)
            })
            .collect();
        matrice_guadagni.push(riga);
    }

    let registrazione = (1..=p::CANALI_REGISTRAZIONE)
        .map(|ch| leggi_i16(c, &p::instradamento_registrazione(ch, i), &mut e, || format!("registra:{ch}")).unwrap_or(-1))
        .collect();

    StatoMixer {
        clock, agganciato, frequenza, uscite, matrice_ingressi, matrice_guadagni, registrazione,
        errori: e.n, non_letti: e.nomi,
    }
}

/// Raggruppa i nomi dei valori non letti: "matrice 1-18, registra 3".
pub fn riassunto_non_letti(nomi: &[String]) -> String {
    let mut gruppi: Vec<(String, Vec<String>)> = Vec::new();
    for n in nomi {
        let (g, k) = n.split_once(':').unwrap_or((n.as_str(), ""));
        match gruppi.iter_mut().find(|(x, _)| x == g) {
            Some((_, v)) => v.push(k.to_string()),
            None => gruppi.push((g.to_string(), vec![k.to_string()])),
        }
    }
    gruppi
        .iter()
        .map(|(g, v)| if v.len() > 3 { format!("{g} ({} valori, da {} a {})", v.len(), v[0], v[v.len() - 1]) } else { format!("{g} {}", v.join(" ")) })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Aggancio del clock e frequenza (lettura veloce, per il controllo periodico).
pub fn leggi_sync(c: &dyn Canale, errori: &mut u32) -> (bool, u32) {
    let i = c.intf();
    let agganciato = match c.leggi(&p::sync(i), 1) {
        Ok(b) => b.first() == Some(&1),
        Err(_) => {
            *errori += 1;
            false
        }
    };
    let frequenza = match c.leggi(&p::frequenza(i), 4) {
        Ok(b) if b.len() >= 4 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        _ => {
            *errori += 1;
            0
        }
    };
    (agganciato, frequenza)
}

fn controlla(n: u8, min: u8, max: u8, cosa: &str) -> Result<(), String> {
    if (min..=max).contains(&n) { Ok(()) } else { Err(format!("{cosa} fuori intervallo ({min}-{max})")) }
}

fn sorgente(codice: i16, matrice: bool) -> Result<Sorgente, String> {
    let s = Sorgente::da_codice(codice).ok_or_else(|| format!("codice sorgente {codice} non valido"))?;
    if matrice && !s.ammessa_in_matrice() {
        return Err("un Mix non puo' entrare nella matrice".into());
    }
    Ok(s)
}

pub fn applica(c: &dyn Canale, cambio: &Cambio) -> Result<(), String> {
    let i = c.intf();
    match *cambio {
        Cambio::Uscita { uscita, sorgente: s } => {
            controlla(uscita, 1, p::USCITE, "uscita")?;
            c.scrivi(&p::instradamento_uscita(uscita, i), &p::sorgente_in_byte(sorgente(s, false)?))
        }
        Cambio::Volume { uscita, db } => {
            controlla(uscita, 0, p::USCITE, "uscita")?;
            c.scrivi(&p::volume_master(uscita, i), &p::db_in_byte(db))
        }
        Cambio::Muto { uscita, muto } => {
            controlla(uscita, 0, p::USCITE, "uscita")?;
            c.scrivi(&p::muto_master(uscita, i), &(muto as i16).to_le_bytes())
        }
        Cambio::Matrice { ingresso, sorgente: s } => {
            controlla(ingresso, 1, p::MATRICE_IN, "ingresso matrice")?;
            c.scrivi(&p::instradamento_matrice(ingresso, i), &p::sorgente_in_byte(sorgente(s, true)?))
        }
        Cambio::Nodo { ingresso, mix, db } => {
            controlla(ingresso, 1, p::MATRICE_IN, "ingresso matrice")?;
            controlla(mix, 0, p::MATRICE_OUT - 1, "mix")?;
            c.scrivi(&p::guadagno_matrice(ingresso, mix, i), &p::db_in_byte(db))
        }
        Cambio::Registra { canale, sorgente: s } => {
            controlla(canale, 1, p::CANALI_REGISTRAZIONE, "canale di registrazione")?;
            c.scrivi(&p::instradamento_registrazione(canale, i), &p::sorgente_in_byte(sorgente(s, false)?))
        }
        Cambio::Clock { clock } => {
            controlla(clock, 1, 3, "clock")?;
            c.scrivi(&p::clock(i), &[clock])
        }
    }
}

/// Livelli di picco dei 18 ingressi (valori grezzi u16, little endian).
pub fn leggi_misure(c: &dyn Canale) -> Result<Vec<u16>, String> {
    let b = c.leggi(&p::misure(p::MISURE_INGRESSI, c.intf()), 2 * p::MATRICE_IN as u16)?;
    Ok(b.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect())
}

pub fn salva(c: &dyn Canale) -> Result<(), String> {
    c.scrivi(&p::salva(c.intf()), &p::DATO_SALVA)
}

/// Scheda finta per la modalita' demo: ricorda quello che le si scrive.
pub struct Demo {
    memoria: Mutex<HashMap<(u8, u16, u16), Vec<u8>>>,
}

impl Default for Demo {
    fn default() -> Self {
        let mut m = HashMap::new();
        let mut metti = |r: Richiesta, v: Vec<u8>| {
            m.insert((r.request, r.value, r.index), v);
        };
        metti(p::clock(0), vec![1]);
        metti(p::sync(0), vec![1]);
        metti(p::frequenza(0), 48000u32.to_le_bytes().to_vec());
        // Uscite: Monitor e Line 3/4 dai Mix A-D, il resto dal computer
        for u in 1..=p::USCITE {
            let s = if u <= 4 { Sorgente::Mix(u - 1) } else { Sorgente::Pcm(u) };
            metti(p::instradamento_uscita(u, 0), p::sorgente_in_byte(s).to_vec());
            metti(p::volume_master(u, 0), p::db_in_byte(if u <= 2 { -12 } else { 0 }).to_vec());
            metti(p::muto_master(u, 0), vec![0, 0]);
        }
        // Ingressi della matrice come la tabella iniziale del driver
        let init: [i16; 18] = [20, 21, 22, 23, 24, 25, 26, 27, 30, 31, 32, 33, 34, 35, 28, 29, 0, 1];
        for (n, codice) in init.iter().enumerate() {
            metti(p::instradamento_matrice(n as u8 + 1, 0), codice.to_le_bytes().to_vec());
            for mix in 0..p::MATRICE_OUT {
                // Mix A/B: analogici 1-2 e PCM 1-2 a 0 dB in stereo
                let db = match (n, mix) {
                    (0, 0) | (1, 1) | (16, 0) | (17, 1) => 0,
                    (0, 2) | (1, 3) | (16, 2) | (17, 3) => -6,
                    _ => p::DB_MIN,
                };
                metti(p::guadagno_matrice(n as u8 + 1, mix, 0), p::db_in_byte(db).to_vec());
            }
        }
        for ch in 1..=p::CANALI_REGISTRAZIONE {
            let s = if ch <= 8 { Sorgente::Analogico(ch) } else if ch <= 10 { Sorgente::Spdif(ch - 8) } else { Sorgente::Adat(ch - 10) };
            metti(p::instradamento_registrazione(ch, 0), p::sorgente_in_byte(s).to_vec());
        }
        Self { memoria: Mutex::new(m) }
    }
}

impl Canale for Demo {
    fn intf(&self) -> u8 { 0 }
    fn simulata(&self) -> bool { true }
    fn leggi(&self, r: &Richiesta, lunghezza: u16) -> Result<Vec<u8>, String> {
        if r.request == p::REQ_MEM && r.value == p::MISURE_INGRESSI {
            // livelli finti che si muovono, per vedere i misuratori in demo
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
            return Ok((0..lunghezza / 2)
                .flat_map(|k| {
                    let k = k as f64;
                    let x = (0.5 + 0.5 * (t * (1.3 + k * 0.37)).sin() * (t * 0.7 + k).cos()).abs();
                    let v = if k < 4.0 || (8.0..10.0).contains(&k) { (x.powf(2.5) * 60000.0) as u16 } else { 0 };
                    v.to_le_bytes()
                })
                .collect());
        }
        let m = self.memoria.lock().unwrap();
        let mut v = m.get(&(r.request, r.value, r.index)).cloned().unwrap_or_default();
        v.resize(lunghezza as usize, 0);
        Ok(v)
    }
    fn scrivi(&self, r: &Richiesta, dati: &[u8]) -> Result<(), String> {
        if r.request == p::REQ_MEM {
            return Ok(()); // salvataggio: niente da ricordare
        }
        self.memoria.lock().unwrap().insert((r.request, r.value, r.index), dati.to_vec());
        Ok(())
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn demo_legge_e_scrive() {
        let d = Demo::default();
        let s = leggi_tutto(&d);
        assert_eq!(s.errori, 0);
        assert_eq!(s.uscite.len(), 20);
        assert_eq!(s.frequenza, 48000);
        assert_eq!(s.matrice_ingressi[0], 20);
        applica(&d, &Cambio::Nodo { ingresso: 3, mix: 5, db: -7 }).unwrap();
        applica(&d, &Cambio::Uscita { uscita: 20, sorgente: 45 }).unwrap();
        applica(&d, &Cambio::Muto { uscita: 1, muto: true }).unwrap();
        let s = leggi_tutto(&d);
        assert_eq!(s.matrice_guadagni[2][5], -7);
        assert_eq!(s.uscite[19].sorgente, 45);
        assert!(s.uscite[0].muto);
        assert!(applica(&d, &Cambio::Matrice { ingresso: 1, sorgente: 40 }).is_err());
    }

    #[test]
    fn cambio_da_json() {
        let c: Cambio = serde_json::from_str(r#"{"tipo":"nodo","ingresso":2,"mix":1,"db":-3}"#).unwrap();
        assert!(matches!(c, Cambio::Nodo { ingresso: 2, mix: 1, db: -3 }));
    }
}
