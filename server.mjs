import http from 'node:http';
import { randomBytes, timingSafeEqual } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';
import { Engine } from './lib/engine.mjs';
import { integer } from './lib/core.mjs';

const assets = new Map([['/', ['index.html', 'text/html']], ['/app.mjs', ['app.mjs', 'text/javascript']], ['/model.mjs', ['model.mjs', 'text/javascript']], ['/style.css', ['style.css', 'text/css']]]);

async function body(req) {
  let size = 0; const parts = [];
  for await (const part of req) {
    size += part.length;
    if (size > 16384) throw new Error('Request too large.');
    parts.push(part);
  }
  return JSON.parse(Buffer.concat(parts).toString());
}

export function createViewer() {
  const token = randomBytes(32).toString('hex');
  let engine = null, connecting = false;
  const send = (res, status, value) => { res.writeHead(status, { 'Content-Type': 'application/json' }); res.end(JSON.stringify(value)); };
  const server = http.createServer(async (req, res) => {
    res.setHeader('Cache-Control', 'no-store');
    res.setHeader('X-Content-Type-Options', 'nosniff');
    res.setHeader('Referrer-Policy', 'no-referrer');
    res.setHeader('Content-Security-Policy', "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'");
    const host = `127.0.0.1:${server.address()?.port}`;
    if (req.headers.host !== host || (req.headers.origin && req.headers.origin !== `http://${host}`)) return send(res, 403, { error: 'Origin rejected.' });
    const url = new URL(req.url, `http://${host}`);
    if (url.pathname.startsWith('/api/')) {
      const supplied = Buffer.from(String(req.headers['x-viewer-token'] || ''));
      if (supplied.length !== token.length || !timingSafeEqual(supplied, Buffer.from(token))) return send(res, 403, { error: 'Open the launch link from your terminal.' });
    }
    try {
      if (req.method === 'GET' && assets.has(url.pathname)) {
        const [name, type] = assets.get(url.pathname);
        const content = await readFile(new URL(`./public/${name}`, import.meta.url));
        res.writeHead(200, { 'Content-Type': `${type}; charset=utf-8` }); res.end(content); return;
      }
      if (url.pathname === '/api/connect' && req.method === 'POST') {
        if (connecting) return send(res, 409, { error: 'A connection attempt is already running.' });
        connecting = true;
        try {
          const config = await body(req);
          const next = new Engine(config);
          try { await next.start(); } catch (error) { next.stop(); throw error; }
          engine?.stop(); engine = next;
          return send(res, 200, engine.status());
        } finally { connecting = false; }
      }
      if (url.pathname === '/api/disconnect' && req.method === 'POST') {
        if (connecting) return send(res, 409, { error: 'Wait for the connection attempt to finish.' });
        engine?.stop(); engine = null; return send(res, 200, { ok: true });
      }
      if (url.pathname === '/api/status' && req.method === 'GET') return send(res, 200, engine?.status() || { cameras: [] });
      if (!engine) return send(res, 409, { error: 'Connect to a server first.' });
      if (url.pathname === '/api/view' && req.method === 'POST') {
        const data = await body(req);
        const ids = new Set(engine.cameras.map(c => c.id));
        engine.hidden = new Set((Array.isArray(data.hidden) ? data.hidden : []).filter(id => ids.has(id)));
        engine.focus = ids.has(data.focus) ? data.focus : '';
        for (const id of engine.hidden) engine.latest.delete(id);
        for (const [id, w] of Object.entries(data.widths || {})) if (ids.has(id)) engine.widths.set(id, integer(w, 0, 8192, 0));
        return send(res, 200, { ok: true });
      }
      if (url.pathname === '/api/frame' && req.method === 'GET') {
        const id = url.searchParams.get('id');
        engine.history.prune(Date.now());
        const time = Number(url.searchParams.get('time'));
        const frame = url.searchParams.has('time') && Number.isFinite(time) ? engine.history.at(id, time) : engine.latest.get(id);
        if (!frame) return send(res, 404, { error: 'No frame at this time.' });
        res.writeHead(200, { 'Content-Type': 'image/jpeg', 'X-Frame-Time': String(frame.time) }); res.end(frame.data); return;
      }
      send(res, 404, { error: 'Not found.' });
    } catch (error) {
      // Do not reflect server responses, URLs, credentials, or internal stack traces.
      send(res, 400, { error: error.message.startsWith('Blue Iris') || error.message.startsWith('Use an http') ? error.message : 'Request failed. Check the server URL, TLS certificate, and web-access credentials.' });
    }
  });
  server.requestTimeout = 20000;
  server.headersTimeout = 10000;
  server.on('close', () => engine?.stop());
  return { server, token, stop: () => { engine?.stop(); server.closeAllConnections(); return new Promise(r => server.close(r)); } };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const viewer = createViewer();
  const port = integer(process.env.PORT ?? 47831, 0, 65535, 47831);
  viewer.server.on('error', error => { console.error(`Unable to start viewer (${error.code}). Try another PORT.`); process.exitCode = 1; });
  viewer.server.listen(port, '127.0.0.1', () => {
    console.log(`Open this private launch link in your browser:\nhttp://127.0.0.1:${viewer.server.address().port}/#${viewer.token}\nKeep this terminal open. Ctrl+C stops the viewer and clears credentials and replay.`);
  });
  for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => { void viewer.stop(); });
}
