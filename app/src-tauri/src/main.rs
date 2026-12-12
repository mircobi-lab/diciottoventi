// Diciottoventi: app con interfaccia MBStudio91 per il mixer della Scarlett 18i20 1a gen.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};

use diciottoventi::mixer::{self, Cambio, Demo, StatoMixer};
use diciottoventi::usb::{Canale, Scheda};
use serde::Serialize;
use tauri::State;

struct App {
    canale: Mutex<Option<Arc<dyn Canale>>>,
}

#[derive(Serialize)]
struct Collegamento {
    /// "scheda" oppure "demo"
    modo: &'static str,
    messaggio: String,
}

#[derive(Serialize)]
struct Sync {
    agganciato: bool,
    frequenza: u32,
    errori: u32,
}

fn canale(app: &State<App>) -> Result<Arc<dyn Canale>, String> {
    app.canale.lock().unwrap().clone().ok_or_else(|| "nessuna scheda collegata".to_string())
}

/// Cerca la scheda. Con demo = true parte senza scheda, con valori finti.
#[tauri::command]
async fn collega(app: State<'_, App>, demo: bool) -> Result<Collegamento, String> {
    let (c, esito): (Arc<dyn Canale>, Collegamento) = if demo {
        (Arc::new(Demo::default()), Collegamento { modo: "demo", messaggio: "Modalità demo: nessuna scheda".into() })
    } else {
        match Scheda::apri() {
            Ok(s) => (Arc::new(s), Collegamento { modo: "scheda", messaggio: "Scarlett 18i20 collegata".into() }),
            Err(e) => return Err(e),
        }
    };
    *app.canale.lock().unwrap() = Some(c);
    Ok(esito)
}

#[tauri::command]
async fn leggi_stato(app: State<'_, App>) -> Result<StatoMixer, String> {
    let c = canale(&app)?;
    Ok(mixer::leggi_tutto(c.as_ref()))
}

#[tauri::command]
async fn leggi_sync(app: State<'_, App>) -> Result<Sync, String> {
    let c = canale(&app)?;
    let mut errori = 0;
    let (agganciato, frequenza) = mixer::leggi_sync(c.as_ref(), &mut errori);
    Ok(Sync { agganciato, frequenza, errori })
}

#[tauri::command]
async fn imposta(app: State<'_, App>, cambio: Cambio) -> Result<(), String> {
    let c = canale(&app)?;
    mixer::applica(c.as_ref(), &cambio)
}

#[tauri::command]
async fn leggi_misure(app: State<'_, App>) -> Result<Vec<u16>, String> {
    let c = canale(&app)?;
    mixer::leggi_misure(c.as_ref())
}

#[tauri::command]
async fn salva(app: State<'_, App>) -> Result<(), String> {
    let c = canale(&app)?;
    mixer::salva(c.as_ref())
}

fn main() {
    tauri::Builder::default()
        .manage(App { canale: Mutex::new(None) })
        .invoke_handler(tauri::generate_handler![collega, leggi_stato, leggi_sync, leggi_misure, imposta, salva])
        .run(tauri::generate_context!())
        .expect("avvio di Diciottoventi non riuscito");
}
