//! Collegamento USB con nusb. Le richieste passano dall'endpoint 0 del dispositivo,
//! senza prendere l'interfaccia audio: macOS puo' continuare a usare la scheda.

use std::time::Duration;

use nusb::transfer::{ControlIn, ControlOut, ControlType, Recipient};
use nusb::MaybeFuture;

use crate::protocollo::{self as p, Richiesta};

const ATTESA: Duration = Duration::from_millis(500);

pub trait Canale: Send + Sync {
    fn leggi(&self, r: &Richiesta, lunghezza: u16) -> Result<Vec<u8>, String>;
    fn scrivi(&self, r: &Richiesta, dati: &[u8]) -> Result<(), String>;
    fn intf(&self) -> u8;
    fn simulata(&self) -> bool { false }
}

pub struct Scheda {
    dev: nusb::Device,
    intf: u8,
}

/// Elenca le schede Focusrite collegate: (pid, nome prodotto, seriale).
pub fn elenca() -> Result<Vec<(u16, String, String)>, String> {
    let lista = nusb::list_devices().wait().map_err(|e| format!("elenco USB non riuscito: {e}"))?;
    Ok(lista
        .filter(|d| d.vendor_id() == p::VID)
        .map(|d| {
            (
                d.product_id(),
                d.product_string().unwrap_or("?").to_string(),
                d.serial_number().unwrap_or("-").to_string(),
            )
        })
        .collect())
}

impl Scheda {
    pub fn apri() -> Result<Self, String> {
        let info = nusb::list_devices()
            .wait()
            .map_err(|e| format!("elenco USB non riuscito: {e}"))?
            .find(|d| d.vendor_id() == p::VID && d.product_id() == p::PID_18I20)
            .ok_or("Scarlett 18i20 (prima generazione, 1235:800c) non trovata. E' accesa e collegata?")?;

        // Interfaccia Audio Control: classe 1, sottoclasse 1. Di solito e' la 0.
        let intf = info
            .interfaces()
            .find(|i| i.class() == 0x01 && i.subclass() == 0x01)
            .map(|i| i.interface_number())
            .unwrap_or(0);

        let dev = info.open().wait().map_err(|e| format!("apertura del dispositivo non riuscita: {e}"))?;
        Ok(Self { dev, intf })
    }
}

impl Canale for Scheda {
    fn intf(&self) -> u8 { self.intf }

    fn leggi(&self, r: &Richiesta, lunghezza: u16) -> Result<Vec<u8>, String> {
        self.dev
            .control_in(
                ControlIn {
                    control_type: ControlType::Class,
                    recipient: Recipient::Interface,
                    request: r.request,
                    value: r.value,
                    index: r.index,
                    length: lunghezza,
                },
                ATTESA,
            )
            .wait()
            .map_err(|e| format!("lettura {r:x?} non riuscita: {e}"))
    }

    fn scrivi(&self, r: &Richiesta, dati: &[u8]) -> Result<(), String> {
        self.dev
            .control_out(
                ControlOut {
                    control_type: ControlType::Class,
                    recipient: Recipient::Interface,
                    request: r.request,
                    value: r.value,
                    index: r.index,
                    data: dati,
                },
                ATTESA,
            )
            .wait()
            .map_err(|e| format!("scrittura {r:x?} non riuscita: {e}"))
    }
}

/// Modalita' simulata: non tocca l'USB, stampa i pacchetti.
pub struct Simulata;

impl Canale for Simulata {
    fn intf(&self) -> u8 { 0 }
    fn simulata(&self) -> bool { true }
    fn leggi(&self, r: &Richiesta, lunghezza: u16) -> Result<Vec<u8>, String> {
        println!("  [simula] IN  bmRequestType=0xa1 bRequest=0x{:02x} wValue=0x{:04x} wIndex=0x{:04x} wLength={lunghezza}", r.request, r.value, r.index);
        Ok(vec![0; lunghezza as usize])
    }
    fn scrivi(&self, r: &Richiesta, dati: &[u8]) -> Result<(), String> {
        println!("  [simula] OUT bmRequestType=0x21 bRequest=0x{:02x} wValue=0x{:04x} wIndex=0x{:04x} dati={dati:02x?}", r.request, r.value, r.index);
        Ok(())
    }
}
