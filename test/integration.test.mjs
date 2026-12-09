import test from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import { createHash } from 'node:crypto';
import { setTimeout as sleep } from 'node:timers/promises';
import { BlueIrisClient } from '../lib/client.mjs';
import { Engine } from '../lib/engine.mjs';
import { createViewer } from '../server.mjs';

const jpeg = Buffer.from([255, 216, 1, 2, 255, 217]);
async function mock(t, { anonymous = false } = {}) {
  const info = { logins: 0, expired: false, queries: [], streams: 0 };
  const server = http.createServer(async (req, res) => {
    if (req.url === '/prefix/json') {
      const parts = []; for await (const part of req) parts.push(part);
      const body = JSON.parse(Buffer.concat(parts)); res.setHeader('Content-Type', 'application/json');
      if (body.cmd === 'login') {
        if (!body.response) return res.end(JSON.stringify({ result: 'fail', session: 'session-123' }));
        info.logins++;
        const expected = createHash('md5').update('alice:session-123:secret').digest('hex');
        return res.end(JSON.stringify({ result: body.response === expected ? 'success' : 'fail', session: 'session-123' }));
      }
      if (!anonymous && body.session !== 'session-123') return res.end('{"result":"fail"}');
      return res.end(JSON.stringify({ result: 'success', data: [{ optionValue: 'front door', width: 640, height: 360 }] }));
    }
    if (info.expired) { info.expired = false; res.writeHead(401); return res.end(); }
    if (!anonymous && req.headers.cookie !== 'session=session-123') { res.writeHead(401); return res.end(); }
    if (req.url.startsWith('/prefix/image/')) { info.queries.push(req.url); res.setHeader('Content-Type', 'image/jpeg'); return res.end(jpeg); }
    if (req.url.startsWith('/prefix/mjpg/')) {
      info.streams++; res.setHeader('Content-Type', 'multipart/x-mixed-replace; boundary=frame');
      const part = Buffer.concat([Buffer.from('--frame\r\nContent-Length: 6\r\n\r\n'), jpeg, Buffer.from('\r\n')]);
      res.write(part); const timer = setInterval(() => res.write(part), 25); req.on('close', () => clearInterval(timer)); return;
    }
    res.writeHead(404); res.end();
  });
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  t.after(() => { server.closeAllConnections(); server.close(); });
  return { url: `http://127.0.0.1:${server.address().port}/prefix/`, info };
}
async function until(condition) {
  for (let i = 0; i < 120; i++) { if (condition()) return; await sleep(25); }
  assert.fail('Timed out waiting for expected state');
}
test('challenge login, URL prefix, encoded camera ID, and JPEG controls', async t => {
  const { url, info } = await mock(t); const client = new BlueIrisClient(url, 'alice', 'secret'); t.after(() => client.close());
  assert.equal((await client.cameras()).cameras[0].id, 'front door'); assert.equal(info.logins, 1);
  assert.deepEqual(await client.image('front door', 800, 65), jpeg);
  assert.equal(info.queries[0], '/prefix/image/front%20door?w=800&q=65');
});
test('anonymous server requires no challenge and invalid credentials fail', async t => {
  const open = await mock(t, { anonymous: true }); const client = new BlueIrisClient(open.url); t.after(() => client.close());
  assert.equal((await client.cameras()).cameras.length, 1); assert.equal(open.info.logins, 0);
  const locked = await mock(t); const bad = new BlueIrisClient(locked.url, 'alice', 'wrong'); t.after(() => bad.close());
  await assert.rejects(bad.cameras(), /login failed/);
});
test('concurrent login requests share one challenge', async t => {
  const { url, info } = await mock(t); const client = new BlueIrisClient(url, 'alice', 'secret'); t.after(() => client.close());
  await Promise.all([client.login(), client.login(), client.login()]); assert.equal(info.logins, 1);
});
test('engine reconnects after expiry, captures replay, and aborts on stop', async t => {
  const { url, info } = await mock(t); const engine = new Engine({ url, username: 'alice', password: 'secret', interval: 50, replay: true }); t.after(() => engine.stop());
  await engine.start(); await until(() => engine.frames > 0); info.expired = true;
  await until(() => info.logins === 2 && engine.frames > 1);
  assert.ok(engine.history.bytes > 0); engine.stop(); await Promise.all(engine.tasks);
  assert.equal(engine.latest.size, 0); assert.equal(engine.history.bytes, 0); assert.equal(engine.client.password, '');
});
test('MJPEG acquisition captures and stops without hanging', async t => {
  const { url } = await mock(t); const engine = new Engine({ url, username: 'alice', password: 'secret', mode: 'mjpeg', interval: 50 }); t.after(() => engine.stop());
  await engine.start(); await until(() => engine.frames >= 2); engine.stop(); await Promise.all(engine.tasks);
});
test('local API rejects missing token, foreign Origin and DNS rebinding Host', async t => {
  const viewer = createViewer(); await new Promise(r => viewer.server.listen(0, '127.0.0.1', r)); t.after(() => viewer.stop());
  const base = `http://127.0.0.1:${viewer.server.address().port}`;
  assert.equal((await fetch(base + '/api/status')).status, 403);
  assert.equal((await fetch(base + '/api/status', { headers: { 'X-Viewer-Token': viewer.token, Origin: 'https://evil.example' } })).status, 403);
  const rebindingStatus = await new Promise((resolve, reject) => {
    http.get(base + '/', { headers: { Host: 'evil.example' } }, response => { response.resume(); resolve(response.statusCode); }).on('error', reject);
  });
  assert.equal(rebindingStatus, 403);
  const page = await fetch(base); assert.equal(page.status, 200); assert.match(page.headers.get('Content-Security-Policy'), /frame-ancestors 'none'/);
  assert.equal((await fetch(base + '/server.mjs')).status, 409);
});
test('local API connects, serves replay, preserves connection on failed replacement, and disconnects', async t => {
  const { url } = await mock(t); const viewer = createViewer(); await new Promise(r => viewer.server.listen(0, '127.0.0.1', r)); t.after(() => viewer.stop());
  const base = `http://127.0.0.1:${viewer.server.address().port}/api/`;
  const api = (path, data) => fetch(base + path, { method: data === undefined ? 'GET' : 'POST', headers: { 'X-Viewer-Token': viewer.token, 'Content-Type': 'application/json' }, body: data === undefined ? undefined : JSON.stringify(data) });
  assert.equal((await api('connect', { url, username: 'alice', password: 'secret', replay: true, interval: 50 })).status, 200);
  await sleep(150);
  const status = await (await api('status')).json(); assert.ok(status.frames > 0); assert.equal(JSON.stringify(status).includes('secret'), false);
  const frame = await api('frame?id=front%20door'); assert.deepEqual(Buffer.from(await frame.arrayBuffer()), jpeg);
  assert.equal((await api(`frame?id=front%20door&time=${status.oldest - 1}`)).status, 404);
  assert.equal((await api('connect', { url, username: 'alice', password: 'wrong' })).status, 400);
  assert.equal((await (await api('status')).json()).cameras.length, 1);
  assert.equal((await api('disconnect', {})).status, 200);
  assert.deepEqual((await (await api('status')).json()).cameras, []);
});
