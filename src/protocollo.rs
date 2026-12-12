//! Protocollo USB del mixer della Focusrite Scarlett 18i20 di prima generazione.
//!
//! Fonte della documentazione: commento e tabelle del driver ALSA
//! `sound/usb/mixer_scarlett.c` del kernel Linux (Tobias Hoffmann, Robin Gareus,
//! Chris J Arges). Il codice qui sotto e' scritto da zero: dal driver sono presi
//! solo i fatti del protocollo (numeri di unita', richieste, formati dei valori).
//!
//! Tutte le richieste sono di classe Audio, destinatario Interfaccia:
//! - wIndex = (unita' << 8) | numero dell'interfaccia Audio Control
//! - wValue = (controllo << 8) | canale
//! - bRequest 0x01 (CUR) per i controlli normali, 0x03 (MEM) per sync e salvataggio

/// Vendor ID Focusrite.
pub const VID: u16 = 0x1235;
/// Product ID della Scarlett 18i20 prima generazione.
pub const PID_18I20: u16 = 0x800c;

pub const REQ_CUR: u8 = 0x01;
pub const REQ_MEM: u8 = 0x03;

/// Unita' (byte alto di wIndex).
pub mod unita {
    pub const MASTER: u8 = 0x0a;
    pub const CLOCK: u8 = 0x28;
    pub const FREQ: u8 = 0x29;
    pub const MUX_MATRICE: u8 = 0x32;
    pub const MUX_USCITE: u8 = 0x33;
    pub const MUX_REGISTRAZIONE: u8 = 0x34;
    pub const MATRICE: u8 = 0x3c;
}

/// Numero di uscite fisiche (10 coppie stereo).
pub const USCITE: u8 = 20;
/// Ingressi della matrice di mix.
pub const MATRICE_IN: u8 = 18;
/// Bus di mix (Mix A..H).
pub const MATRICE_OUT: u8 = 8;
/// Canali inviati al computer.
pub const CANALI_REGISTRAZIONE: u8 = 18;

/// Nomi delle 10 coppie di uscita, nell'ordine del dispositivo.
pub const COPPIE: [&str; 10] = [
    "Monitor", "Line 3/4", "Line 5/6", "Line 7/8", "Line 9/10",
    "S/PDIF", "ADAT 1/2", "ADAT 3/4", "ADAT 5/6", "ADAT 7/8",
];

/// Una richiesta di controllo pronta da spedire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Richiesta {
    pub request: u8,
    pub value: u16,
    pub index: u16,
}

impl Richiesta {
    pub fn cur(unita: u8, controllo: u8, canale: u8, intf: u8) -> Self {
        Self { request: REQ_CUR, value: ((controllo as u16) << 8) | canale as u16, index: ((unita as u16) << 8) | intf as u16 }
    }
    pub fn mem(unita: u8, value: u16, intf: u8) -> Self {
        Self { request: REQ_MEM, value, index: ((unita as u16) << 8) | intf as u16 }
    }
}

/// Sorgente collegabile a un'uscita, a un ingresso della matrice o a un canale di registrazione.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sorgente {
    Spento,
    Pcm(u8),      // 1..=20, dal computer
    Analogico(u8), // 1..=8
    Spdif(u8),    // 1..=2
    Adat(u8),     // 1..=8
    Mix(u8),      // 0..=7 = A..H
}

impl Sorgente {
    /// Valore sul filo (S16). "Spento" e' -1.
    pub fn codice(self) -> i16 {
        match self {
            Sorgente::Spento => -1,
            Sorgente::Pcm(n) => n as i16 - 1,
            Sorgente::Analogico(n) => 20 + n as i16 - 1,
            Sorgente::Spdif(n) => 28 + n as i16 - 1,
            Sorgente::Adat(n) => 30 + n as i16 - 1,
            Sorgente::Mix(n) => 38 + n as i16,
        }
    }

    pub fn da_codice(c: i16) -> Option<Self> {
        Some(match c {
            -1 => Sorgente::Spento,
            0..=19 => Sorgente::Pcm((c + 1) as u8),
            20..=27 => Sorgente::Analogico((c - 19) as u8),
            28..=29 => Sorgente::Spdif((c - 27) as u8),
            30..=37 => Sorgente::Adat((c - 29) as u8),
            38..=45 => Sorgente::Mix((c - 38) as u8),
            _ => return None,
        })
    }

    /// Legge nomi come "pcm1", "analog3", "an3", "spdif2", "adat5", "mixa", "off".
    pub fn da_testo(t: &str) -> Option<Self> {
        let t = t.trim().to_ascii_lowercase().replace([' ', '_', '-'], "");
        if matches!(t.as_str(), "off" | "spento" | "nessuno") {
            return Some(Sorgente::Spento);
        }
        if let Some(r) = t.strip_prefix("mix") {
            let c = r.chars().next()?;
            if r.len() == 1 && ('a'..='h').contains(&c) {
                return Some(Sorgente::Mix(c as u8 - b'a'));
            }
            return None;
        }
        let (pref, num) = t.split_at(t.find(|c: char| c.is_ascii_digit())?);
        let n: u8 = num.parse().ok()?;
        let s = match pref {
            "pcm" | "daw" | "pc" => Sorgente::Pcm(n),
            "analog" | "analogico" | "an" | "in" => Sorgente::Analogico(n),
            "spdif" => Sorgente::Spdif(n),
            "adat" => Sorgente::Adat(n),
            _ => return None,
        };
        s.valida().then_some(s)
    }

    pub fn valida(self) -> bool {
        match self {
            Sorgente::Spento => true,
            Sorgente::Pcm(n) => (1..=20).contains(&n),
            Sorgente::Analogico(n) | Sorgente::Adat(n) => (1..=8).contains(&n),
            Sorgente::Spdif(n) => (1..=2).contains(&n),
            Sorgente::Mix(n) => n < 8,
        }
    }

    /// Le sorgenti che possono entrare nella matrice (i Mix no).
    pub fn ammessa_in_matrice(self) -> bool {
        !matches!(self, Sorgente::Mix(_))
    }

    pub fn nome(self) -> String {
        match self {
            Sorgente::Spento => "Spento".into(),
            Sorgente::Pcm(n) => format!("PCM {n}"),
            Sorgente::Analogico(n) => format!("Analogico {n}"),
            Sorgente::Spdif(n) => format!("S/PDIF {n}"),
            Sorgente::Adat(n) => format!("ADAT {n}"),
            Sorgente::Mix(n) => format!("Mix {}", (b'A' + n) as char),
        }
    }
}

/// Sorgente di clock (U8, 1 byte).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clock {
    Interno = 1,
    Spdif = 2,
    Adat = 3,
}

impl Clock {
    pub fn da_testo(t: &str) -> Option<Self> {
        match t.trim().to_ascii_lowercase().as_str() {
            "interno" | "internal" | "int" => Some(Clock::Interno),
            "spdif" | "s/pdif" => Some(Clock::Spdif),
            "adat" => Some(Clock::Adat),
            _ => None,
        }
    }
    pub fn da_byte(b: u8) -> Option<Self> {
        match b { 1 => Some(Clock::Interno), 2 => Some(Clock::Spdif), 3 => Some(Clock::Adat), _ => None }
    }
    pub fn nome(self) -> &'static str {
        match self { Clock::Interno => "Interno", Clock::Spdif => "S/PDIF", Clock::Adat => "ADAT" }
    }
}

// ---------- Costruttori delle richieste ----------

/// Canale del controllo master per l'uscita 1..=20 (0 = tutte).
pub fn canale_master(uscita: u8) -> u8 { uscita }

pub fn volume_master(uscita: u8, intf: u8) -> Richiesta { Richiesta::cur(unita::MASTER, 0x02, canale_master(uscita), intf) }
pub fn muto_master(uscita: u8, intf: u8) -> Richiesta { Richiesta::cur(unita::MASTER, 0x01, canale_master(uscita), intf) }
/// Uscita 1..=20.
pub fn instradamento_uscita(uscita: u8, intf: u8) -> Richiesta { Richiesta::cur(unita::MUX_USCITE, 0x00, uscita - 1, intf) }
/// Ingresso matrice 1..=18.
pub fn instradamento_matrice(ingresso: u8, intf: u8) -> Richiesta { Richiesta::cur(unita::MUX_MATRICE, 0x06, ingresso - 1, intf) }
/// Canale di registrazione 1..=18.
pub fn instradamento_registrazione(canale: u8, intf: u8) -> Richiesta { Richiesta::cur(unita::MUX_REGISTRAZIONE, 0x00, canale - 1, intf) }
/// Guadagno del nodo matrice: ingresso 1..=18, mix 0..=7.
pub fn guadagno_matrice(ingresso: u8, mix: u8, intf: u8) -> Richiesta {
    Richiesta::cur(unita::MATRICE, 0x00, ((ingresso - 1) << 3) + (mix & 0x07), intf)
}
pub fn clock(intf: u8) -> Richiesta { Richiesta::cur(unita::CLOCK, 0x01, 0, intf) }
pub fn frequenza(intf: u8) -> Richiesta { Richiesta::cur(unita::FREQ, 0x01, 0, intf) }
/// Stato di aggancio del clock (lettura MEM, 1 byte: 1 = agganciato).
pub fn sync(intf: u8) -> Richiesta { Richiesta::mem(unita::MATRICE, 0x0002, intf) }
/// Misuratori di picco (lettura MEM). Gruppo 0 = 18 ingressi, 2 byte per canale.
/// Formato del valore ancora da verificare sulla scheda: per ora trattato come u16 lineare.
pub fn misure(gruppo: u16, intf: u8) -> Richiesta { Richiesta::mem(unita::MATRICE, gruppo, intf) }
pub const MISURE_INGRESSI: u16 = 0x0000;

/// Salvataggio nella memoria della scheda (scrittura MEM, dato 0xa5).
pub fn salva(intf: u8) -> Richiesta { Richiesta::mem(unita::MATRICE, 0x005a, intf) }
pub const DATO_SALVA: [u8; 1] = [0xa5];

// ---------- Conversioni dei valori ----------

pub const DB_MIN: i32 = -128;
pub const DB_MAX: i32 = 6;

/// dB interi -> S16 little endian (dB * 256).
pub fn db_in_byte(db: i32) -> [u8; 2] {
    let v = (db.clamp(DB_MIN, DB_MAX) * 256) as i16;
    v.to_le_bytes()
}

pub fn byte_in_db(b: &[u8]) -> Option<i32> {
    let v = i16::from_le_bytes(b.get(..2)?.try_into().ok()?);
    Some((v as i32 / 256).clamp(DB_MIN, DB_MAX))
}

pub fn sorgente_in_byte(s: Sorgente) -> [u8; 2] { s.codice().to_le_bytes() }

pub fn byte_in_sorgente(b: &[u8]) -> Option<Sorgente> {
    Sorgente::da_codice(i16::from_le_bytes(b.get(..2)?.try_into().ok()?))
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn codici_sorgenti_come_tabella_iniziale_del_driver() {
        // matrix_mux_init della 18i20: Analog 1..8 -> 20..27, ADAT 1..6 -> 30..35,
        // S/PDIF -> 28,29, PCM 1,2 -> 0,1
        assert_eq!(Sorgente::Analogico(1).codice(), 20);
        assert_eq!(Sorgente::Analogico(8).codice(), 27);
        assert_eq!(Sorgente::Adat(1).codice(), 30);
        assert_eq!(Sorgente::Spdif(2).codice(), 29);
        assert_eq!(Sorgente::Pcm(1).codice(), 0);
        assert_eq!(Sorgente::Mix(0).codice(), 38);
        assert_eq!(Sorgente::Mix(7).codice(), 45);
        assert_eq!(Sorgente::Spento.codice(), -1);
        for c in -1..=45 {
            assert_eq!(Sorgente::da_codice(c).unwrap().codice(), c);
        }
        assert!(Sorgente::da_codice(46).is_none());
    }

    #[test]
    fn testo_sorgenti() {
        assert_eq!(Sorgente::da_testo("pcm1"), Some(Sorgente::Pcm(1)));
        assert_eq!(Sorgente::da_testo("Analog 3"), Some(Sorgente::Analogico(3)));
        assert_eq!(Sorgente::da_testo("mixB"), Some(Sorgente::Mix(1)));
        assert_eq!(Sorgente::da_testo("off"), Some(Sorgente::Spento));
        assert_eq!(Sorgente::da_testo("adat9"), None);
        assert_eq!(Sorgente::da_testo("mixz"), None);
    }

    #[test]
    fn indirizzi() {
        // Uscita 1 (Monitor L): unita' 0x33, canale 0
        let r = instradamento_uscita(1, 0);
        assert_eq!((r.request, r.value, r.index), (0x01, 0x0000, 0x3300));
        // Volume uscita 2 (Monitor R): controllo 0x02, canale 2
        let r = volume_master(2, 0);
        assert_eq!((r.value, r.index), (0x0202, 0x0a00));
        // Nodo matrice ingresso 2, Mix C: (1<<3)+2 = 10
        assert_eq!(guadagno_matrice(2, 2, 0).value, 0x000a);
        assert_eq!(sync(0), Richiesta { request: 0x03, value: 0x0002, index: 0x3c00 });
        assert_eq!(salva(0).value, 0x005a);
        assert_eq!(clock(0).index, 0x2800);
        assert_eq!(frequenza(0).value, 0x0100);
    }

    #[test]
    fn decibel() {
        assert_eq!(db_in_byte(0), [0, 0]);
        assert_eq!(db_in_byte(-10), (-2560i16).to_le_bytes());
        assert_eq!(byte_in_db(&db_in_byte(-10)), Some(-10));
        assert_eq!(byte_in_db(&db_in_byte(99)), Some(6));
    }
}
