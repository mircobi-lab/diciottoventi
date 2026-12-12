// Diciottoventi: interfaccia del mixer della Scarlett 18i20 prima generazione.
'use strict';

// ---------- Sorgenti ----------
const DB_MIN = -128, DB_MAX = 6, FADER_MIN = -60;
const COPPIE = ['Monitor', 'Line 3/4', 'Line 5/6', 'Line 7/8', 'Line 9/10', 'S/PDIF', 'ADAT 1/2', 'ADAT 3/4', 'ADAT 5/6', 'ADAT 7/8'];
const MIX = 'ABCDEFGH';

function nomeSorgente(c) {
  if (c < 0) return 'Spento';
  if (c <= 19) return 'DAW ' + (c + 1);
  if (c <= 27) return 'Analog ' + (c - 19);
  if (c <= 29) return 'S/PDIF ' + (c - 27);
  if (c <= 37) return 'ADAT ' + (c - 29);
  return 'Mix ' + MIX[c - 38];
}
function opzioni(conMix) {
  const gruppi = [
    ['', [-1]],
    ['Dal computer', range(0, 19)],
    ['Ingressi analogici', range(20, 27)],
    ['S/PDIF', range(28, 29)],
    ['ADAT', range(30, 37)],
  ];
  if (conMix) gruppi.push(['Mix della matrice', range(38, 45)]);
  return gruppi.map(([g, cod]) => {
    const o = cod.map(c => `<option value="${c}">${nomeSorgente(c)}</option>`).join('');
    return g ? `<optgroup label="${g}">${o}</optgroup>` : o;
  }).join('');
}
function range(a, b) { const r = []; for (let i = a; i <= b; i++) r.push(i); return r; }
const fmtDb = db => db <= DB_MIN ? '−∞' : (db > 0 ? '+' : '') + db;
const $ = s => document.querySelector(s);

// ---------- Collegamento con Rust (o simulazione nel browser) ----------
const tauri = window.__TAURI__ && window.__TAURI__.core;
const api = tauri ? (cmd, args) => tauri.invoke(cmd, args) : simulazione();

function simulazione() {
  // Solo per provare la pagina nel browser: stessi valori della modalità demo in Rust.
  const s = {
    clock: 1, agganciato: true, frequenza: 48000, errori: 0,
    uscite: range(1, 20).map(u => ({ sorgente: u <= 4 ? 37 + u : u - 1, volume: u <= 2 ? -12 : 0, muto: false })),
    matrice_ingressi: [20, 21, 22, 23, 24, 25, 26, 27, 30, 31, 32, 33, 34, 35, 28, 29, 0, 1],
    matrice_guadagni: range(0, 17).map(n => range(0, 7).map(m =>
      ([[0, 0], [1, 1], [16, 0], [17, 1]].some(([a, b]) => a === n && b === m)) ? 0 :
      ([[0, 2], [1, 3], [16, 2], [17, 3]].some(([a, b]) => a === n && b === m)) ? -6 : DB_MIN)),
    registrazione: range(1, 18).map(c => c <= 8 ? 19 + c : c <= 10 ? 19 + c : 19 + c),
  };
  return async (cmd, a) => {
    if (cmd === 'collega') return { modo: 'demo', messaggio: 'Anteprima nel browser' };
    if (cmd === 'leggi_stato') return JSON.parse(JSON.stringify(s));
    if (cmd === 'leggi_sync') return { agganciato: s.agganciato, frequenza: s.frequenza, errori: 0 };
    if (cmd === 'salva') return null;
    if (cmd === 'leggi_misure') { const t = Date.now() / 1000; return range(0, 17).map(k => (k < 4 || k === 8 || k === 9) ? Math.round(60000 * Math.pow(Math.abs(0.5 + 0.5 * Math.sin(t * (1.3 + k * .37)) * Math.cos(t * .7 + k)), 2.5)) : 0); }
    if (cmd === 'imposta') {
      const c = a.cambio;
      if (c.tipo === 'uscita') s.uscite[c.uscita - 1].sorgente = c.sorgente;
      if (c.tipo === 'volume') s.uscite[c.uscita - 1].volume = c.db;
      if (c.tipo === 'muto') s.uscite[c.uscita - 1].muto = c.muto;
      if (c.tipo === 'matrice') s.matrice_ingressi[c.ingresso - 1] = c.sorgente;
      if (c.tipo === 'nodo') s.matrice_guadagni[c.ingresso - 1][c.mix] = c.db;
      if (c.tipo === 'registra') s.registrazione[c.canale - 1] = c.sorgente;
      if (c.tipo === 'clock') s.clock = c.clock;
      return null;
    }
  };
}

// Memoria degli ultimi valori impostati da qui: serve per i valori che la scheda non rilegge.
const memo = (() => { try { return JSON.parse(localStorage.getItem('diciottoventi.memo') || '{}'); } catch (_) { return {}; } })();
function nomeValore(c) {
  switch (c.tipo) {
    case 'uscita': return 'uscita:' + c.uscita;
    case 'volume': return 'volume:' + c.uscita;
    case 'muto': return 'muto:' + c.uscita;
    case 'matrice': return 'matrice:' + c.ingresso;
    case 'nodo': return `nodo:${c.ingresso}.${c.mix}`;
    case 'registra': return 'registra:' + c.canale;
    case 'clock': return 'clock';
  }
}
function ricorda(c) {
  if (modo !== 'scheda') return;
  memo[nomeValore(c)] = c;
  try { localStorage.setItem('diciottoventi.memo', JSON.stringify(memo)); } catch (_) { /* memoria non disponibile */ }
}
// Mette nello stato letto gli ultimi valori impostati da qui, dove la scheda non ha risposto.
function completaDaMemo(s) {
  const senza = [];
  for (const n of s.non_letti || []) {
    const c = memo[n];
    if (!c) { senza.push(n); continue; }
    if (c.tipo === 'uscita') s.uscite[c.uscita - 1].sorgente = c.sorgente;
    else if (c.tipo === 'volume') s.uscite[c.uscita - 1].volume = c.db;
    else if (c.tipo === 'muto') s.uscite[c.uscita - 1].muto = c.muto;
    else if (c.tipo === 'matrice') s.matrice_ingressi[c.ingresso - 1] = c.sorgente;
    else if (c.tipo === 'nodo') s.matrice_guadagni[c.ingresso - 1][c.mix] = c.db;
    else if (c.tipo === 'registra') s.registrazione[c.canale - 1] = c.sorgente;
    else if (c.tipo === 'clock') s.clock = c.clock;
  }
  return senza;
}
// Selettori senza valore conosciuto: mostrano "NON LETTO" finché non si sceglie.
function segnaNonLetti(nomi) {
  document.querySelectorAll('option.non-letto').forEach(o => o.remove());
  for (const n of nomi) {
    const [g, k] = n.split(':');
    let sels = [];
    if (g === 'matrice') sels = [ui.matIng[k - 1]];
    else if (g === 'registra') sels = [ui.reg[k - 1]];
    else if (g === 'uscita') sels = ui.selUscita[k] || [];
    sels.forEach(sel => {
      if (!sel) return;
      const o = document.createElement('option'); o.className = 'non-letto'; o.value = ''; o.textContent = 'Non letto'; o.disabled = true;
      sel.prepend(o); sel.value = '';
    });
  }
}
function riassunto(nomi) {
  const g = {};
  nomi.forEach(n => { const [a, b] = n.split(':'); (g[a] = g[a] || []).push(b); });
  const nomiGruppo = { matrice: 'ingressi matrice', registra: 'canali verso il computer', uscita: 'sorgenti uscite', volume: 'volumi', muto: 'muti', nodo: 'nodi matrice', clock: 'clock', sync: 'aggancio' };
  return Object.entries(g).map(([a, v]) => `${nomiGruppo[a] || a}${v[0] ? ' (' + (v.length > 3 ? v[0] + '-' + v[v.length - 1] : v.join(' ')) + ')' : ''}`).join(', ');
}

// Invio dei cambi: per ogni controllo parte solo l'ultimo valore, uno alla volta.
const inAttesa = new Map(), inVolo = new Set();
function invia(chiave, cambio) {
  inAttesa.set(chiave, cambio);
  if (inVolo.has(chiave)) return;
  inVolo.add(chiave);
  (async () => {
    while (inAttesa.has(chiave)) {
      const c = inAttesa.get(chiave); inAttesa.delete(chiave);
      try { await api('imposta', { cambio: c }); ricorda(c); stato('Inviato: ' + descrivi(c)); }
      catch (e) { stato('Errore: ' + e, true); }
    }
    inVolo.delete(chiave);
  })();
}
function descrivi(c) {
  switch (c.tipo) {
    case 'uscita': return `uscita ${c.uscita} < ${nomeSorgente(c.sorgente)}`;
    case 'volume': return `volume uscita ${c.uscita} ${fmtDb(c.db)} dB`;
    case 'muto': return `uscita ${c.uscita} ${c.muto ? 'muta' : 'attiva'}`;
    case 'matrice': return `matrice ${c.ingresso} < ${nomeSorgente(c.sorgente)}`;
    case 'nodo': return `ingresso ${c.ingresso} > Mix ${MIX[c.mix]} ${fmtDb(c.db)} dB`;
    case 'registra': return `canale ${c.canale} verso il computer < ${nomeSorgente(c.sorgente)}`;
    case 'clock': return 'clock ' + ['', 'interno', 'S/PDIF', 'ADAT'][c.clock];
  }
  return '';
}
function stato(t, errore) { const e = $('#txt-stato'); e.textContent = t; e.classList.toggle('errore', !!errore); }

// ---------- Fader verticale ----------
function creaFader(onCambio) {
  const el = document.createElement('div');
  el.className = 'fader'; el.tabIndex = 0; el.setAttribute('role', 'slider');
  el.setAttribute('aria-valuemin', DB_MIN); el.setAttribute('aria-valuemax', DB_MAX);
  el.innerHTML = '<div class="scala"></div><div class="solco"></div><div class="cappuccio"></div>';
  let valore = 0;
  const posDa = db => db <= DB_MIN ? 0 : (Math.max(db, FADER_MIN) - (FADER_MIN - 1)) / (DB_MAX - (FADER_MIN - 1));
  const dbDa = p => { const v = Math.round(FADER_MIN - 1 + p * (DB_MAX - (FADER_MIN - 1))); return v < FADER_MIN ? DB_MIN : Math.min(v, DB_MAX); };
  function disegna() {
    const h = el.clientHeight - 20;
    el.lastChild.style.top = (10 + (1 - posDa(valore)) * h) + 'px';
    el.setAttribute('aria-valuenow', valore); el.setAttribute('aria-valuetext', fmtDb(valore) + ' dB');
  }
  function imposta(v, avvisa) {
    v = Math.max(DB_MIN, Math.min(DB_MAX, v));
    if (v === valore && !avvisa) return disegna();
    valore = v; disegna(); if (avvisa) onCambio(v);
  }
  el.addEventListener('pointerdown', e => {
    el.focus(); el.setPointerCapture(e.pointerId);
    const muovi = ev => { const r = el.getBoundingClientRect(); imposta(dbDa(1 - (ev.clientY - r.top - 10) / (r.height - 20)), true); };
    muovi(e);
    el.onpointermove = muovi;
    el.onpointerup = () => { el.onpointermove = null; };
  });
  el.addEventListener('dblclick', () => imposta(0, true));
  el.addEventListener('wheel', e => { e.preventDefault(); imposta((valore <= DB_MIN ? FADER_MIN - 1 : valore) + (e.deltaY < 0 ? 1 : -1), true); }, { passive: false });
  el.addEventListener('keydown', e => {
    const passo = e.shiftKey ? 6 : 1;
    if (e.key === 'ArrowUp' || e.key === 'ArrowRight') imposta((valore <= DB_MIN ? FADER_MIN - 1 : valore) + passo, true);
    else if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') imposta(valore - passo < FADER_MIN ? DB_MIN : valore - passo, true);
    else return;
    e.preventDefault();
  });
  new ResizeObserver(disegna).observe(el);
  return { el, imposta: v => imposta(v, false) };
}

// ---------- Manopola ----------
function creaManopola(diametro, nome, onCambio) {
  const el = document.createElement('div');
  el.className = 'manopola'; el.style.setProperty('--d', diametro + 'px');
  el.tabIndex = 0; el.setAttribute('role', 'slider'); el.setAttribute('aria-label', nome);
  el.innerHTML = '<div class="tacche"></div><div class="corpo"></div><div class="indice"></div>';
  const lettura = document.createElement('div'); lettura.className = 'valore-man mbs-recess';
  let valore = 0;
  const pos = db => db <= DB_MIN ? 0 : (Math.max(db, FADER_MIN) - (FADER_MIN - 1)) / (DB_MAX - (FADER_MIN - 1));
  function disegna() {
    el.lastChild.style.transform = `rotate(${-135 + 270 * pos(valore)}deg)`;
    lettura.textContent = fmtDb(valore);
    el.setAttribute('aria-valuenow', valore); el.setAttribute('aria-valuetext', fmtDb(valore) + ' dB');
  }
  function imposta(v, avvisa) {
    v = v < FADER_MIN ? DB_MIN : Math.min(DB_MAX, v);
    if (v === valore) return disegna();
    valore = v; disegna(); if (avvisa) onCambio(v);
  }
  const su = n => imposta((valore <= DB_MIN ? FADER_MIN - 1 : valore) + n, true);
  el.addEventListener('pointerdown', e => {
    el.focus(); el.setPointerCapture(e.pointerId);
    const y0 = e.clientY, v0 = valore <= DB_MIN ? FADER_MIN - 1 : valore;
    el.onpointermove = ev => imposta(Math.round(v0 + (y0 - ev.clientY) / 2.5), true);
    el.onpointerup = () => { el.onpointermove = null; };
  });
  el.addEventListener('dblclick', () => imposta(0, true));
  el.addEventListener('wheel', e => { e.preventDefault(); su(e.deltaY < 0 ? 1 : -1); }, { passive: false });
  el.addEventListener('keydown', e => {
    const passo = e.shiftKey ? 6 : 1;
    if (e.key === 'ArrowUp' || e.key === 'ArrowRight') su(passo);
    else if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') imposta(valore - passo, true);
    else return;
    e.preventDefault();
  });
  disegna();
  return { el, lettura, imposta: v => imposta(v, false) };
}

// ---------- Pannello frontale e retro ----------
const h = (tag, cls, html) => { const e = document.createElement(tag); if (cls) e.className = cls; if (html != null) e.innerHTML = html; return e; };
function rack(id) {
  const r = document.getElementById(id);
  const faccia = h('div', 'faccia', '<div class="bordo-rosso su"></div><div class="bordo-rosso giu"></div>');
  r.append(h('div', 'orecchia'), faccia, h('div', 'orecchia'));
  return faccia;
}
function blocco(figlio, sigla, dim) {
  const b = h('div', 'blocco');
  (Array.isArray(figlio) ? figlio : [figlio]).forEach(f => b.append(f));
  if (sigla) b.append(h('span', 'sigla' + (dim ? ' dim' : ''), sigla));
  return b;
}
const vsep = () => h('div', 'vsep');

function costruisciFronte() {
  const f = rack('fronte');
  const marchio = h('div', 'blocco marchio-rack',
    '<i class="mbs-logo"></i><span class="sigla-modello"><b>18</b><i>i</i><b>20</b></span><span class="sigla dim">18 in · 20 out · 1a gen</span>');
  f.append(marchio, vsep());
  const combo = () => h('div', 'combo piccola', '<i></i><i></i><i></i>');
  f.append(blocco(h('div', 'fila', '').appendChild(combo()).parentNode, 'In 1', true));
  f.lastChild.firstChild.append(combo());
  f.lastChild.lastChild.textContent = 'In 1 · In 2';
  f.append(vsep());
  const anelli = h('div', 'fila');
  for (let i = 0; i < 8; i++) {
    const a = h('div', 'anello'); a.title = `Livello ingresso analogico ${i + 1} (il guadagno si regola sulla scheda)`;
    anelli.append(blocco(a, 'In ' + (i + 1))); ui.anelli.push(a);
  }
  f.append(anelli, vsep());

  const disp = h('div', 'display-misure mbs-recess');
  const col = h('div', 'colonne');
  for (let c = 0; c < 18; c++) {
    const k = h('div', 'colonna' + (c === 8 || c === 10 ? ' gap' : ''));
    for (let s = 0; s < 12; s++) k.append(h('b', s >= 11 ? 'r' : s >= 9 ? 'g' : ''));
    k.title = ['Analog', 'Analog', 'Analog', 'Analog', 'Analog', 'Analog', 'Analog', 'Analog', 'S/PDIF', 'S/PDIF'][c] ? nomeSorgente(20 + c) : nomeSorgente(20 + c);
    col.append(k); ui.colonne.push(k);
  }
  disp.append(col, h('div', 'sotto-misure', '<span>Analog 1-8</span><span>S/PDIF</span><span>ADAT 1-8</span>'));
  const spie = h('div', 'spie', '<span class="spia"><span id="spia-usb" class="mbs-led"></span>USB</span><span class="spia"><span id="spia-sync" class="mbs-led"></span>Agganciato</span><span class="spia"><span id="spia-accesa" class="mbs-led"></span>Acceso</span>');
  f.append(blocco([disp, spie]), vsep());

  const man = (k, d, nome, sigla, jack) => {
    const m = creaManopola(d, nome, db => volumeCoppia(k, db, m));
    m.el.title = nome;
    const muto = h('button', 'led', 'Muto'); muto.classList.add('rosso');
    muto.onclick = () => mutoCoppia(k, !muto.classList.contains('on'), true);
    m.muto = muto; ui.manopole[k] = m;
    const parti = [m.el, m.lettura, muto];
    const b = blocco(parti, sigla);
    return b;
  };
  f.append(man(0, 62, 'Volume Monitor, uscite 1 e 2', 'Monitor 1/2'));
  f.append(man(3, 52, 'Volume Cuffia 1, uscite 7 e 8', 'Cuffia 1 · 7/8'));
  f.append(man(4, 52, 'Volume Cuffia 2, uscite 9 e 10', 'Cuffia 2 · 9/10'));
  ui.spiaAccesa = f.querySelector('#spia-accesa');
}

function costruisciRetro() {
  const r = rack('retro');
  const sel = (u, cls) => { const s = h('select', cls || ''); s.innerHTML = opzioni(true); s.setAttribute('aria-label', 'Uscita ' + u + ' ' + nomeUscita(u)); registraUscita(u, s); return s; };
  // S/PDIF (uscite 11-12)
  const spdif = h('div', 'fila');
  [11, 12].forEach((u, i) => { const p = h('div', 'presa'); p.append(h('div', 'rca'), h('span', 'n', i ? 'R' : 'L'), sel(u)); spdif.append(p); });
  r.append(blocco(spdif, 'S/PDIF out'), vsep());
  r.append(blocco(h('div', 'usb'), 'USB 2.0', true), vsep());
  // ADAT (uscite 13-20)
  const adat = h('div', 'griglia-adat');
  for (let u = 13; u <= 20; u++) { const c = h('div', 'cella'); c.append(h('span', '', 'ADAT ' + (u - 12)), sel(u)); adat.append(c); }
  r.append(blocco([h('div', 'fila', '<div class="ottica"></div><div class="ottica"></div>'), adat], 'Optical out · ADAT 1-8'), vsep());
  // Line out 1-10
  const linee = h('div', 'griglia-uscite');
  for (let u = 1; u <= 10; u++) {
    const p = h('div', 'presa'); p.append(h('div', 'jack'), h('span', 'n', String(u)), sel(u));
    p.title = nomeUscita(u); linee.append(p);
  }
  r.append(blocco(linee, 'Line outputs · 1-2 monitor · 7/8 e 9/10 cuffie'), vsep());
  const ingressi = h('div', 'griglia-uscite');
  ingressi.style.gridTemplateColumns = 'repeat(3, 46px)';
  for (let i = 3; i <= 8; i++) ingressi.append(blocco(h('div', 'combo piccola', '<i></i><i></i><i></i>'), 'In ' + i, true));
  r.append(blocco(ingressi, 'Mic / line inputs', true));
}
function nomeUscita(u) { return COPPIE[(u - 1) >> 1] + (u % 2 ? ' L' : ' R'); }

// livello grezzo u16 -> 0..1 su una scala di 60 dB (formato da verificare sulla scheda)
const livello = v => v <= 0 ? 0 : Math.max(0, Math.min(1, (20 * Math.log10(v / 65535) + 60) / 60));
function mostraMisure(v) {
  v.forEach((x, c) => {
    const l = livello(x);
    if (c < 8) {
      const a = ui.anelli[c];
      a.style.setProperty('--l', l.toFixed(3));
      a.style.setProperty('--c', l > 0.95 ? 'var(--led-red)' : l > 0.8 ? 'var(--led-amber)' : 'var(--led-green)');
      a.classList.toggle('picco', l > 0.95);
    }
    const k = ui.colonne[c]; if (!k) return;
    const n = Math.round(l * 12);
    Array.from(k.children).forEach((b, s) => b.classList.toggle('on', s < n));
  });
}

// ---------- Nodo della matrice ----------
function creaNodo(nome, onCambio) {
  const el = document.createElement('div');
  el.className = 'nodo mbs-recess'; el.tabIndex = 0; el.setAttribute('role', 'slider'); el.setAttribute('aria-label', nome);
  el.innerHTML = '<div class="barra"></div><span class="mbs-led"></span><span class="db"></span>';
  let valore = DB_MIN;
  function disegna() {
    const acceso = valore > DB_MIN;
    el.classList.toggle('spento', !acceso);
    el.children[0].style.width = acceso ? (Math.max(0, valore - FADER_MIN) / (DB_MAX - FADER_MIN) * 100) + '%' : '0';
    el.children[1].classList.toggle('on', acceso);
    el.children[2].textContent = fmtDb(valore);
    el.setAttribute('aria-valuenow', valore); el.setAttribute('aria-valuetext', fmtDb(valore) + ' dB');
  }
  function imposta(v, avvisa) {
    v = v < FADER_MIN ? DB_MIN : Math.min(DB_MAX, v);
    if (v === valore) return;
    valore = v; disegna(); if (avvisa) onCambio(v);
  }
  const su = (v, n) => imposta((v <= DB_MIN ? FADER_MIN - 1 : v) + n, true);
  el.addEventListener('pointerdown', e => {
    if (e.altKey) { imposta(DB_MIN, true); return; }
    el.focus(); el.setPointerCapture(e.pointerId);
    const y0 = e.clientY, v0 = valore <= DB_MIN ? FADER_MIN - 1 : valore;
    el.onpointermove = ev => imposta(Math.round(v0 + (y0 - ev.clientY) / 3), true);
    el.onpointerup = () => { el.onpointermove = null; };
  });
  el.addEventListener('dblclick', e => { if (!e.altKey) imposta(0, true); });
  el.addEventListener('wheel', e => { e.preventDefault(); su(valore, e.deltaY < 0 ? 1 : -1); }, { passive: false });
  el.addEventListener('keydown', e => {
    const passo = e.shiftKey ? 6 : 1;
    if (e.key === 'ArrowUp' || e.key === 'ArrowRight') su(valore, passo);
    else if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') imposta(valore - passo, true);
    else if (e.key === '0') imposta(0, true);
    else if (e.key === 'Backspace' || e.key === 'Delete') imposta(DB_MIN, true);
    else return;
    e.preventDefault();
  });
  disegna();
  return { el, imposta: v => imposta(v, false) };
}

// ---------- Costruzione delle pagine ----------
const ui = { strisce: [], nodi: [], matIng: [], reg: [], testeMix: [], selUscita: {}, manopole: {}, anelli: [], colonne: [] };

// Ogni uscita puo' avere piu' selettori (pagina Uscite e retro): restano allineati.
function registraUscita(u, sel) {
  (ui.selUscita[u] = ui.selUscita[u] || []).push(sel);
  sel.onchange = () => {
    ui.selUscita[u].forEach(x => { if (x !== sel) x.value = sel.value; });
    invia('u' + u, { tipo: 'uscita', uscita: u, sorgente: +sel.value });
  };
}
// Volume e muto di una coppia: aggiorna fader, manopola e invia.
function volumeCoppia(k, db, origine) {
  const st = ui.strisce[k];
  if (origine !== st.fader) st.fader.imposta(db);
  st.valore.textContent = fmtDb(db);
  const m = ui.manopole[k]; if (m && origine !== m) m.imposta(db);
  if (origine) { invia('v' + (2 * k + 1), { tipo: 'volume', uscita: 2 * k + 1, db }); invia('v' + (2 * k + 2), { tipo: 'volume', uscita: 2 * k + 2, db }); }
}
function mutoCoppia(k, muto, invio) {
  ui.strisce[k].muto.classList.toggle('on', muto);
  const m = ui.manopole[k]; if (m) m.muto.classList.toggle('on', muto);
  if (invio) { invia('m' + (2 * k + 1), { tipo: 'muto', uscita: 2 * k + 1, muto }); invia('m' + (2 * k + 2), { tipo: 'muto', uscita: 2 * k + 2, muto }); }
}

function costruisci() {
  const strisce = $('#strisce');
  COPPIE.forEach((nome, k) => {
    const L = 2 * k + 1, R = L + 1;
    const d = document.createElement('div');
    d.className = 'striscia';
    d.innerHTML = `<span class="mbs-chip">${nome}</span>
      <label class="lato"><span>L</span><select aria-label="${nome} sinistra">${opzioni(true)}</select></label>
      <label class="lato"><span>R</span><select aria-label="${nome} destra">${opzioni(true)}</select></label>
      <div class="usa"></div>`;
    const [selL, selR] = d.querySelectorAll('select');
    registraUscita(L, selL); registraUscita(R, selR);
    const valore = document.createElement('div'); valore.className = 'valore mbs-recess';
    const fader = creaFader(db => volumeCoppia(k, db, fader));
    fader.el.setAttribute('aria-label', 'Volume ' + nome);
    const muto = document.createElement('button'); muto.className = 'muto led'; muto.textContent = 'Muto';
    muto.onclick = () => mutoCoppia(k, !muto.classList.contains('on'), true);
    d.append(fader.el, valore, muto);
    strisce.append(d);
    ui.strisce.push({ selL, selR, fader, valore, muto });
  });

  const mat = $('#matrice');
  mat.insertAdjacentHTML('beforeend', '<div></div><div class="testa"><span class="mbs-print mbs-dim">Sorgente</span></div>');
  for (let m = 0; m < 8; m++) {
    const t = document.createElement('div'); t.className = 'testa';
    t.innerHTML = `<span class="mbs-chip">Mix ${MIX[m]}</span><span class="usa">—</span>`;
    mat.append(t); ui.testeMix.push(t.lastChild);
  }
  for (let i = 0; i < 18; i++) {
    mat.insertAdjacentHTML('beforeend', `<span class="num">In ${i + 1}</span>`);
    const sel = document.createElement('select');
    sel.innerHTML = opzioni(false); sel.setAttribute('aria-label', 'Sorgente ingresso matrice ' + (i + 1));
    sel.onchange = () => invia('mi' + i, { tipo: 'matrice', ingresso: i + 1, sorgente: +sel.value });
    mat.append(sel); ui.matIng.push(sel);
    const riga = [];
    for (let m = 0; m < 8; m++) {
      const n = creaNodo(`Ingresso ${i + 1} verso Mix ${MIX[m]}`, db => invia(`n${i}.${m}`, { tipo: 'nodo', ingresso: i + 1, mix: m, db }));
      mat.append(n.el); riga.push(n);
    }
    ui.nodi.push(riga);
  }

  costruisciFronte();
  costruisciRetro();

  const reg = $('#registra');
  for (let c = 0; c < 18; c++) {
    const d = document.createElement('div'); d.className = 'canale';
    d.innerHTML = `<span class="mbs-chip">DAW ${c + 1}</span><select aria-label="Canale ${c + 1} verso il computer">${opzioni(true)}</select>`;
    const sel = d.lastChild;
    sel.onchange = () => invia('r' + c, { tipo: 'registra', canale: c + 1, sorgente: +sel.value });
    reg.append(d); ui.reg.push(sel);
  }

  // dopo ogni cambio di instradamento aggiorna le scritte "usato da"
  document.addEventListener('change', e => { if (e.target.tagName === 'SELECT') aggiornaUsi(); });
}

function aggiornaUsi() {
  const usi = Array.from({ length: 8 }, () => []);
  ui.strisce.forEach((s, k) => {
    [[s.selL, 'L'], [s.selR, 'R']].forEach(([sel, lato]) => {
      const c = +sel.value; if (c >= 38) usi[c - 38].push(COPPIE[k] + ' ' + lato);
    });
    const a = +s.selL.value, b = +s.selR.value;
    s.selL.closest('.striscia').querySelector('.usa').textContent =
      (a >= 38 && b === a + 1) ? `Mix ${MIX[a - 38]}+${MIX[b - 38]}` : '';
  });
  ui.testeMix.forEach((t, m) => {
    t.textContent = usi[m].length ? usi[m].join(', ') : 'non usato';
    t.title = t.textContent;
  });
}

function mostra(s) {
  $('#sel-clock').value = s.clock;
  mostraSync(s);
  s.uscite.forEach((u, n) => {
        (ui.selUscita[n + 1] || []).forEach(x => { x.value = u.sorgente; });
    if (n % 2 === 0) { volumeCoppia(n >> 1, u.volume, null); mutoCoppia(n >> 1, u.muto, false); }
  });
  s.matrice_ingressi.forEach((c, i) => { ui.matIng[i].value = c; });
  s.matrice_guadagni.forEach((riga, i) => riga.forEach((db, m) => ui.nodi[i][m].imposta(db)));
  s.registrazione.forEach((c, i) => { ui.reg[i].value = c; });
  aggiornaUsi();
}

function mostraSync(s) {
  const sp = $('#spia-sync'); if (sp) sp.className = 'mbs-led ' + (s.agganciato ? 'on' : '');
  $('#led-sync').className = 'mbs-led on ' + (s.agganciato ? '' : 'red');
  $('#txt-sync').textContent = s.agganciato ? 'Agganciato' : 'Non agganciato';
  $('#txt-freq').textContent = s.frequenza || '—';
}

// ---------- Avvio ----------
let modo = null;

async function rileggi() {
  stato('Lettura dalla scheda…');
  try {
    const s = await api('leggi_stato');
    const senza = completaDaMemo(s);
    mostra(s);
    segnaNonLetti(senza);
    if (!s.errori) stato('Tutti i valori letti dalla scheda');
    else stato(`La scheda non rilegge ${s.errori} valori: ${riassunto(s.non_letti)}. ` +
      (senza.length < s.errori ? 'Uso gli ultimi impostati da qui. ' : '') +
      (senza.length ? 'Sceglili una volta e l\'app li ricorderà.' : ''), true);
  } catch (e) { stato('Errore: ' + e, true); }
}

async function collega(demo) {
  try {
    const r = await api('collega', { demo });
    modo = r.modo;
    $('#avviso').hidden = true;
    $('#led-colleg').className = 'mbs-led on ' + (modo === 'demo' ? 'amber' : '');
    $('#txt-colleg').textContent = modo === 'demo' ? 'Modalità demo' : 'Scheda collegata';
    $('#spia-usb').className = 'mbs-led on ' + (modo === 'demo' ? 'amber' : '');
    ui.spiaAccesa.className = 'mbs-led on';
    await rileggi();
  } catch (e) {
    modo = null;
    $('#led-colleg').className = 'mbs-led on red';
    $('#txt-colleg').textContent = 'Nessuna scheda';
    $('#avviso-testo').textContent = String(e);
    $('#avviso').hidden = false;
  }
}

function inizia() {
  costruisci();
  document.querySelectorAll('.schede button').forEach(b => b.onclick = () => {
    document.querySelectorAll('.schede button').forEach(x => { x.classList.toggle('sel', x === b); x.setAttribute('aria-selected', x === b); });
    document.querySelectorAll('.pagina').forEach(p => p.classList.toggle('attiva', p.id === 'pag-' + b.dataset.pag));
  });
  $('#sel-clock').onchange = e => invia('clock', { tipo: 'clock', clock: +e.target.value });
  $('#btn-rileggi').onclick = rileggi;
  $('#btn-riprova').onclick = () => collega(false);
  $('#btn-demo').onclick = () => collega(true);
  $('#btn-salva').onclick = async () => {
    const b = $('#btn-salva');
    try {
      await api('salva');
      b.classList.add('lampo'); setTimeout(() => b.classList.remove('lampo'), 600);
      stato(modo === 'demo' ? 'Demo: niente da salvare' : 'Impostazioni salvate nella scheda');
    } catch (e) { stato('Errore nel salvataggio: ' + e, true); }
  };
  setInterval(async () => {
    if (!modo) return;
    try { mostraSync(await api('leggi_sync')); } catch (_) { /* scheda staccata: lo dirà il prossimo comando */ }
  }, 2000);
  let misureInVolo = false;
  setInterval(async () => {
    if (!modo || misureInVolo || !$('#pag-pannello').classList.contains('attiva') || document.hidden) return;
    misureInVolo = true;
    try { mostraMisure(await api('leggi_misure')); } catch (_) { /* misuratori non disponibili */ }
    misureInVolo = false;
  }, 80);
  collega(false);
}

inizia();
