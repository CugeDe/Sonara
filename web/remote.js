'use strict';
const el = id => document.getElementById(id);
let invite = new URLSearchParams(location.hash.slice(1)).get('pair');
history.replaceState(null, '', '/');
let token = sessionStorage.getItem('sonara');
let generation = 0;
let socket, retry, watchdog, data, busy = false, dragging = false;
const source = () => data.sources.find(s => s.id === el('source').value);
const following = () => data.following?.source === el('source').value &&
  data.following.output === el('output').value;

for (let i = 0; i < 32; ++i) {
  const bar = document.createElement('i');
  const height = 6 + Math.sin(i * Math.PI / 31) * (31 + 24 * Math.sin(i * 1.8));
  bar.style.setProperty('--height', height + 'px');
  bar.style.setProperty('--delay', -i * .23 + 's');
  el('wave').append(bar);
}

function options(id, items, preferred) {
  const select = el(id);
  const old = select.value;
  const signature = JSON.stringify(items.map(item => [item.id, item.name]));
  if (signature !== select.dataset.list) {
    select.dataset.list = signature;
    select.replaceChildren(...items.map(item => new Option(item.name, item.id)));
    if (!items.length) select.add(new Option('Aucun appareil', ''));
    select.value = [old, preferred, items[0]?.id].find(v => items.some(item => item.id === v)) || '';
  }
}
function level(value) {
  el('percent').textContent = value == null ? '—' : value + ' %';
  el('volume').value = value ?? 0;
  el('volume').style.setProperty('--vol', el('volume').value + '%');
}
function render(state) {
  data = state;
  el('panel').hidden = !data.sources;
  el('logout').hidden = false;
  if (!data.sources) {
    el('notice').textContent = data.error || 'Lecture des appareils…';
    return;
  }
  el('mode').textContent = data.demo ? 'Mode démo' : 'Réseau local';
  el('host').textContent = data.host;
  options('source', data.sources, data.following?.source || data.sources.find(s => s.output)?.id);
  const s = source();
  options('output', data.outputs, data.following?.output || s?.output);
  const profile = data.profiles?.[s?.id];
  const saved = data.outputs.find(o => o.id === profile?.output);
  const modes = el('profileMode');
  const signature = JSON.stringify([s?.id, profile]);
  if (modes.dataset.profile !== signature) {
    modes.dataset.profile = signature;
    modes.value = profile?.mode || 'favorite';
  }
  const title = [...modes.options].find(o => o.value === profile?.mode)?.text;
  el('favorite').textContent = profile ? title + ' · ' + (saved?.name || 'Sortie absente') : 'Aucun favori pour cette source';
  el('recall').hidden = el('forget').hidden = !profile;
  el('recall').disabled = !saved || !data.ready;
  el('save').disabled = !s || !el('output').value;
  const out = data.outputs.find(o => o.id === s?.output);
  const muted = s?.muted || out?.muted;
  const playing = !!out?.running && !s.paused && !muted && s.state === 'active';
  el('status').textContent = playing ? 'Lecture en cours' : muted ? 'Son coupé' :
    s?.paused || (out && !out.running) ? 'En pause' : s?.state ? 'En attente de lecture' : 'Source déconnectée';
  el('wave').classList.toggle('playing', playing);
  el('path').textContent = [s?.name, out && '→ ' + out.name, out && s.codec && '· ' + s.codec].filter(Boolean).join(' ');
  el('warning').textContent = data.warning || (!data.ready ? 'Activez la réception Bluetooth A2DP sur le PC.' :
    !s ? 'Associez une source Bluetooth au PC.' : !data.outputs.length ? 'Aucune sortie sur le PC.' :
    out?.muted ? 'La sortie audio est en sourdine sur le PC.' :
    data.following && !following() ? 'Relier remplacera le suivi actuel.' : '');
  if (!dragging) level(s?.volume);
  el('volume').disabled = s?.volume == null;
  el('mute').disabled = !out;
  el('mute').setAttribute('aria-label', s?.muted ? 'Rétablir le son' : 'Couper le son');
  el('sound').setAttribute('d', s?.muted ? 'M16 9l6 6m0-6-6 6' : 'M16 8q4 4 0 8m3-11q7 7 0 14');
  el('unlink').hidden = !data.following || following();
  el('route').textContent = following() ? 'Arrêter le suivi' : 'Relier';
  el('route').disabled = !following() && (!s || !data.ready || !el('output').value);
  el('connect').textContent = s?.state ? 'Déconnecter la source' : 'Connecter la source';
  el('connect').disabled = !s || (!s.state && !data.ready);
}
function stop() {
  generation++;
  clearTimeout(retry);
  clearTimeout(watchdog);
  if (socket) {
    socket.onclose = socket.onmessage = socket.onopen = null;
    socket.close();
    socket = null;
  }
}
function login(message = '') {
  stop();
  dragging = false;
  el('logout').disabled = false;
  sessionStorage.removeItem('sonara');
  token = data = null;
  el('login').hidden = false;
  el('logout').hidden = el('panel').hidden = true;
  el('servers').replaceChildren();
  el('host').textContent = el('mode').textContent = '';
  el('notice').textContent = message;
}
async function request(path, body) {
  const headers = {};
  if (token && path !== 'pair') headers.Authorization = 'Bearer ' + token;
  if (body) headers['Content-Type'] = 'application/json';
  const res = await fetch('/api/' + path, {
    method: body ? 'POST' : 'GET', headers, body: JSON.stringify(body),
    signal: AbortSignal.timeout(path === 'control' ? 38000 : 8000)
  });
  if (!res.ok) throw new Error(String(res.status));
  return res.json();
}
function reconnect() {
  stop();
  el('panel').hidden = true;
  el('notice').textContent = 'PC inaccessible. Reconnexion…';
  retry = setTimeout(start, 2500);
}
async function start() {
  stop();
  const attempt = generation;
  const current = token;
  try {
    const state = await request('state');
    if (generation !== attempt || !token || token !== current) return;
    el('notice').textContent = '';
    el('login').hidden = true;
    render(state);
    socket = new WebSocket(location.origin.replace(/^http/, 'ws') + '/api/events');
    socket.onopen = () => socket.send(token);
    socket.onclose = reconnect;
    watchdog = setTimeout(reconnect, 10000);
    socket.onmessage = event => {
      clearTimeout(watchdog);
      watchdog = setTimeout(reconnect, 10000);
      if (!busy) {
        if (!data?.sources) el('notice').textContent = '';
        render(JSON.parse(event.data));
      }
    };
  } catch (e) {
    if (generation === attempt && token === current) {
      if (e.message === '401') login('Session terminée. Utilisez un nouveau QR code.');
      else reconnect();
    }
  }
}
async function pair(value) {
  const code = value.trim().replace(location.origin + '/#pair=', '');
  el('code').value = '';
  if (!/^[a-f0-9]{32}$/.test(code)) return login('Lien invalide pour ce PC.');
  try {
    token = (await request('pair', {code})).token;
    sessionStorage.setItem('sonara', token);
    start();
  } catch (e) {
    login(e.message === '401' ? 'Code expiré ou déjà utilisé.' : 'Impossible de joindre le PC.');
  }
}
async function send(action, extra = {}) {
  if (busy) return;
  const current = token;
  busy = el('controls').disabled = true;
  el('notice').textContent = 'Commande en cours…';
  try {
    const cmd = action === 'unlink' ? {action} : {action, source: source().id, ...extra};
    const result = await request('control', cmd);
    if (token === current) {
      el('notice').textContent = '';
      render(result);
    }
  } catch (e) {
    if (e.message === '401') login('Session terminée.');
    else if (data) {
      render(data);
      el('notice').textContent = 'Commande refusée ou interrompue. Vérifiez le terminal Sonara.';
    }
  } finally {
    busy = el('controls').disabled = false;
  }
}
el('source').onchange = el('output').onchange = () => render(data);
el('volume').oninput = e => { dragging = true; level(e.target.value); };
el('volume').onchange = e => { dragging = false; send('volume', {percent: Number(e.target.value)}); };
el('volume').onpointercancel = () => { dragging = false; };
el('mute').onclick = () => send('mute', {muted: !source().muted});
el('save').onclick = () => send('save', {output: el('output').value, mode: el('profileMode').value});
el('recall').onclick = () => {
  el('output').value = data.profiles[source().id].output;
  send('route', {output: el('output').value});
};
el('forget').onclick = () => send('forget');
el('discover').onclick = async () => {
  const box = el('servers');
  const current = token;
  el('discover').disabled = true;
  box.textContent = 'Recherche…';
  try {
    const urls = await request('discover', {});
    if (token !== current) return;
    box.textContent = urls.length ? '' : 'Aucun serveur détecté';
    for (const url of urls) {
      const link = document.createElement('a');
      link.href = link.textContent = url;
      link.rel = 'noopener noreferrer';
      link.target = '_blank';
      box.append(link);
    }
  } catch (e) {
    if (e.message === '401') login('Session terminée.');
    else box.textContent = 'Recherche indisponible. Vérifiez Avahi sur le PC.';
  } finally { el('discover').disabled = false; }
};
el('unlink').onclick = () => send('unlink');
el('route').onclick = () => following() ? send('unlink') : send('route', {output: el('output').value});
el('connect').onclick = () => send(source().state ? 'disconnect' : 'connect');
el('logout').onclick = async () => {
  el('logout').disabled = true;
  stop();
  try { await request('logout', {}); login(); }
  catch { login('Session oubliée ici. Appuyez sur Entrée sur le PC pour révoquer l’accès.'); }
};
document.querySelector('form').onsubmit = e => { e.preventDefault(); pair(el('code').value); };
function resume() {
  if (token && !busy && !el('logout').disabled) {
    dragging = false;
    start();
  }
}
window.addEventListener('online', resume);
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible') resume();
});
window.addEventListener('hashchange', () => { if (location.hash.startsWith('#pair=')) location.reload(); });
if (invite) { pair(invite); invite = null; }
else if (token) start();
else login();
if (window.isSecureContext && 'serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js');
