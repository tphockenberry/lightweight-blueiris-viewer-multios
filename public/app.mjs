import { isNight, redFilter, requestWidth } from './model.mjs';
const $ = id => document.getElementById(id);
const form = $('config');
let token = location.hash.slice(1) || sessionStorage.getItem('viewer-token') || '';
if (token) sessionStorage.setItem('viewer-token', token);
history.replaceState(null, '', '/');
let state = { cameras: [] }, tiles = new Map(), hidden = new Set(), focused = '', delay = 0, pausedAt = null, lastView = '', lastStatus = 0;
let generation = 0, updating = false;
const value = name => form.elements.namedItem(name).value;
const checked = name => form.elements.namedItem(name).checked;
const numeric = name => Number(value(name));
function message(text) { $('message').textContent = text; }
function readConfig() {
  const data = Object.fromEntries(new FormData(form));
  for (const name of ['replay', 'night', 'heartbeat']) data[name] = checked(name);
  return data;
}
try {
  const saved = JSON.parse(localStorage.getItem('viewer-settings') || '{}');
  for (const element of form.elements) {
    if (!element.name || element.name === 'password' || !(element.name in saved)) continue;
    if (element.type === 'checkbox') element.checked = Boolean(saved[element.name]); else element.value = saved[element.name];
  }
  hidden = new Set(Array.isArray(saved.hidden) ? saved.hidden : []);
} catch { /* Corrupt preferences must not prevent startup. */ }
function persist() {
  const data = readConfig(); delete data.password; data.hidden = [...hidden];
  try { localStorage.setItem('viewer-settings', JSON.stringify(data)); } catch { message('Browser storage unavailable; settings will last for this session only.'); }
  document.title = value('title');
}
async function api(path, data) {
  const response = await fetch(`/api/${path}`, { method: data === undefined ? 'GET' : 'POST',
    headers: { 'X-Viewer-Token': token, ...(data === undefined ? {} : { 'Content-Type': 'application/json' }) },
    body: data === undefined ? undefined : JSON.stringify(data), signal: AbortSignal.timeout(20000) });
  if (!response.ok) {
    const problem = await response.json().catch(() => ({}));
    throw new Error(problem.error || `Request failed (${response.status}).`);
  }
  return response;
}
function live() { delay = 0; pausedAt = null; $('seek').value = 0; $('position').textContent = 'LIVE'; $('pause').textContent = 'Pause replay'; }
function clearTiles() { for (const tile of tiles.values()) tile.bitmap?.close(); tiles.clear(); $('wall').replaceChildren(); }
function buildWall() {
  generation++; clearTiles(); $('cameraChoices').replaceChildren();
  for (const camera of state.cameras) {
    const label = document.createElement('label'); label.className = 'check';
    const check = document.createElement('input'); check.type = 'checkbox'; check.checked = !hidden.has(camera.id);
    check.addEventListener('change', () => { if (check.checked) hidden.delete(camera.id); else hidden.add(camera.id); focused = ''; persist(); buildWall(); });
    label.append(check, document.createTextNode(camera.name)); $('cameraChoices').append(label);
    if (hidden.has(camera.id)) continue;
    const node = document.createElement('button'); node.className = 'camera'; node.setAttribute('aria-label', `Enlarge ${camera.name}`);
    const canvas = document.createElement('canvas'), title = document.createElement('span'), health = document.createElement('span');
    title.className = 'label'; title.textContent = camera.name; health.className = 'health'; health.textContent = 'Waiting for frame';
    node.append(canvas, title, health); $('wall').append(node);
    node.addEventListener('click', () => { focused = focused === camera.id ? '' : camera.id; layout(); });
    tiles.set(camera.id, { node, canvas, health, camera, bitmap: null, stamp: '', filter: -1, frameTime: 0 });
  }
  if (!tiles.size) { const empty = document.createElement('div'); empty.id = 'empty'; empty.textContent = state.cameras.length ? 'All cameras are hidden. Enable cameras in Settings.' : 'No cameras available. Open Settings to connect.'; $('wall').append(empty); }
  layout();
}
function layout() {
  const wall = $('wall'), cols = Math.max(1, numeric('columns') || Math.ceil(Math.sqrt(tiles.size))), rows = Math.max(numeric('rows'), Math.ceil(tiles.size / cols));
  wall.style.gridTemplateColumns = `repeat(${cols},minmax(0,1fr))`;
  wall.style.gridTemplateRows = `repeat(${Math.max(1, rows)},minmax(100px,1fr))`;
  const serverLayout = value('fit') === 'server' && [...tiles.values()].every(t => t.camera.rect);
  wall.classList.toggle('serverLayout', serverLayout);
  const scale = Math.min(wall.clientWidth / (state.aspect || 16 / 9), wall.clientHeight);
  const width = scale * (state.aspect || 16 / 9), height = scale;
  for (const [id, tile] of tiles) {
    tile.node.classList.toggle('focused', focused === id);
    if (serverLayout) {
      const [x, y, w, h] = tile.camera.rect;
      Object.assign(tile.node.style, { left: `${(wall.clientWidth - width) / 2 + x * width}px`, top: `${(wall.clientHeight - height) / 2 + y * height}px`, width: `${w * width}px`, height: `${h * height}px` });
    } else tile.node.removeAttribute('style');
    tile.stamp = ''; // Redraw after resize or layout change.
  }
}
async function sendView() {
  const wall = [$('wall').clientWidth, $('wall').clientHeight];
  const widths = Object.fromEntries([...tiles].map(([id, t]) => [id, requestWidth(value('resolution'), t.camera, [t.node.clientWidth, t.node.clientHeight], wall, id === focused)]));
  const data = { hidden: [...hidden], focus: focused, widths };
  const signature = JSON.stringify(data);
  if (signature !== lastView) { await api('view', data); lastView = signature; }
}
function draw(tile, filter) {
  const { canvas, bitmap } = tile;
  if (!bitmap) return;
  // Bound canvas size separately from source JPEG size and replay byte budget.
  const ratio = Math.min(1, 1920 / tile.node.clientWidth, 1080 / tile.node.clientHeight);
  canvas.width = Math.max(1, Math.floor(tile.node.clientWidth * ratio)); canvas.height = Math.max(1, Math.floor(tile.node.clientHeight * ratio));
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  let w = canvas.width, h = canvas.height;
  if (value('fit') !== 'fill') { const scale = Math.min(w / bitmap.width, h / bitmap.height); w = bitmap.width * scale; h = bitmap.height * scale; }
  ctx.drawImage(bitmap, (canvas.width - w) / 2, (canvas.height - h) / 2, w, h);
  if (filter) { const image = ctx.getImageData(0, 0, canvas.width, canvas.height); redFilter(image.data, filter); ctx.putImageData(image, 0, 0); }
}
async function updateFrame(id, tile, target, filter, epoch) {
  const feed = state.feeds?.[id];
  const stale = !feed?.time || Date.now() - feed.time > numeric('stall') * 1000;
  tile.node.classList.toggle('stalled', stale);
  tile.health.textContent = target !== null ? 'REPLAY' : stale ? (feed?.error || 'Waiting / stalled feed') : `LIVE · ${new Date(feed.time).toLocaleTimeString()}`;
  if (focused && focused !== id) return;
  const stamp = target === null ? String(feed?.time) : String(Math.floor(target / 100));
  if (stamp === tile.stamp && filter === tile.filter) return;
  try {
    const response = await api(`frame?id=${encodeURIComponent(id)}${target === null ? '' : `&time=${target}`}`);
    const frameTime = Number(response.headers.get('X-Frame-Time'));
    const blob = await response.blob();
    if (epoch !== generation) return;
    const bitmap = await createImageBitmap(blob, { resizeWidth: Math.min(tile.camera.width, 1920), resizeQuality: 'low' });
    if (epoch !== generation) { bitmap.close(); return; }
    tile.bitmap?.close(); tile.bitmap = bitmap; tile.frameTime = frameTime;
    draw(tile, filter); tile.stamp = stamp; tile.filter = filter;
    if (target !== null) tile.health.textContent = `REPLAY · ${new Date(frameTime).toLocaleTimeString()}`;
  } catch {
    if (epoch !== generation) return;
    tile.health.textContent = target === null ? 'Waiting / feed unavailable' : 'No retained frame at this time';
    tile.canvas.getContext('2d').clearRect(0, 0, tile.canvas.width, tile.canvas.height);
    tile.stamp = ''; tile.node.classList.add('stalled');
  }
}
async function tick() {
  try {
    if (!updating && Date.now() - lastStatus > 100) {
      const epoch = generation;
      const next = await (await api('status')).json(); lastStatus = Date.now();
      if (updating || epoch !== generation) return;
      const changed = JSON.stringify(next.cameras) !== JSON.stringify(state.cameras);
      state = next; if (changed) { focused = ''; live(); lastView = ''; buildWall(); }
    }
    if (!updating && state.cameras.length) {
      await sendView();
      const night = checked('night') && isNight(new Date(), value('start'), value('end'));
      const filter = numeric(night ? 'nightFilter' : 'dayFilter');
      $('wall').style.filter = night ? `brightness(${numeric('brightness')}%)` : '';
      const available = state.oldest ? Math.max(0, (Date.now() - state.oldest) / 1000) : 0;
      $('seek').disabled = !state.replay || !available; $('pause').disabled = !state.replay || !available;
      $('seek').max = Math.max(.1, available);
      if (!state.replay) live();
      const target = pausedAt ?? (delay > 0 ? Date.now() - delay * 1000 : null);
      $('position').textContent = pausedAt ? 'PAUSED' : delay ? `−${delay.toFixed(1)}s` : 'LIVE';
      $('stats').textContent = `${state.cameras.length} cameras · ${(state.historyBytes / 1048576).toFixed(1)} MiB replay`;
      await Promise.all([...tiles].map(([id, tile]) => updateFrame(id, tile, target, filter, generation)));
    }
  } catch (error) { message(error.message); }
  finally { setTimeout(tick, 100); }
}
form.addEventListener('submit', async event => {
  event.preventDefault(); updating = true; generation++; $('connect').disabled = true; $('connectError').textContent = '';
  try {
    persist(); const config = readConfig();
    state = await (await api('connect', config)).json();
    form.elements.password.value = ''; focused = ''; live(); lastView = ''; buildWall();
    $('settings').close(); message(`Connected · ${state.mode.toUpperCase()} · click a camera to enlarge`);
  } catch (error) { $('connectError').textContent = error.message; }
  finally { updating = false; $('connect').disabled = false; }
});
$('save').onclick = () => { if (form.checkValidity()) { persist(); layout(); $('settings').close(); } else form.reportValidity(); };
$('options').onclick = () => $('settings').showModal();
$('close').onclick = () => $('settings').close();
async function fullscreen() { try { if (document.fullscreenElement) await document.exitFullscreen(); else await document.documentElement.requestFullscreen(); } catch { message('Full screen is unavailable in this browser.'); } }
$('fullscreen').onclick = fullscreen;
$('disconnect').onclick = async () => {
  try { await api('disconnect', {}); generation++; state = { cameras: [] }; focused = ''; live(); buildWall(); $('seek').disabled = true; $('pause').disabled = true; $('stats').textContent = 'Disconnected'; message('Disconnected. Replay and credentials cleared.'); } catch (error) { message(error.message); }
};
$('live').onclick = live;
$('seek').oninput = () => { delay = Number($('seek').value); pausedAt = null; $('pause').textContent = 'Pause replay'; };
function pause() {
  if (!state.replay || !state.oldest) return;
  if (pausedAt !== null) { delay = Math.max(0, (Date.now() - pausedAt) / 1000); pausedAt = null; $('pause').textContent = 'Pause replay'; }
  else { pausedAt = Date.now() - delay * 1000; $('pause').textContent = 'Resume replay'; }
}
$('pause').onclick = pause;
window.addEventListener('resize', layout);
document.addEventListener('keydown', event => {
  if (['INPUT', 'SELECT', 'TEXTAREA'].includes(event.target.tagName) || event.ctrlKey || event.metaKey || event.altKey) return;
  if ($('settings').open) return;
  if (event.key.toLowerCase() === 'o') $('settings').showModal();
  if (event.key.toLowerCase() === 'f') void fullscreen();
  if (event.key.toLowerCase() === 'l') live();
  if (event.key === 'Escape') { focused = ''; layout(); }
  if (event.key === ' ') { event.preventDefault(); pause(); }
  if (state.replay && ['ArrowLeft', 'ArrowRight'].includes(event.key)) {
    event.preventDefault(); delay = Math.max(0, Math.min(Number($('seek').max), (pausedAt ? (Date.now() - pausedAt) / 1000 : delay) + (event.key === 'ArrowLeft' ? 1 : -1))); pausedAt = null; $('seek').value = delay;
  }
});
setInterval(() => { $('pulse').hidden = !checked('heartbeat'); $('pulse').style.opacity = Date.now() % 2000 < 1000 ? '1' : '.25'; }, 500);
document.title = value('title');
if (!token) message('Open the private launch link printed by the viewer terminal.');
else { $('settings').showModal(); void tick(); }
