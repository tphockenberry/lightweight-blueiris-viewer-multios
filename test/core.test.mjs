import test from 'node:test';
import assert from 'node:assert/strict';
import { ReplayBuffer, MjpegParser, serverURL, camerasFrom, checkJpeg } from '../lib/core.mjs';
import { isNight, redFilter, requestWidth } from '../public/model.mjs';
const jpeg = Buffer.from([255, 216, 1, 2, 255, 217]);

test('server URLs preserve reverse proxy prefixes and reject embedded credentials', () => {
  assert.equal(serverURL('https://host/blueiris').href, 'https://host/blueiris/');
  for (const url of ['file:///etc/passwd', 'http://u:p@host', 'http://host/?pw=secret', 'http://host/#x']) assert.throws(() => serverURL(url));
});
test('camera discovery retains first group order and rectangle mapping', () => {
  const { cameras, aspect } = camerasFrom([{ group: ['b', 'a'], width: 200, height: 100, rects: [[100, 0, 200, 100], [0, 0, 100, 100]] }, { optionValue: 'a', width: 1920, height: 1080 }, { optionValue: 'b', optionDisplay: '<script>', width: 640, height: 480 }]);
  assert.deepEqual(cameras.map(c => c.id), ['b', 'a']); assert.deepEqual(cameras[0].rect, [.5, 0, .5, 1]); assert.equal(aspect, 2);
});
test('ungrouped discovery includes all cameras and deduplicates IDs', () => {
  assert.equal(camerasFrom([{ optionValue: 'a' }, { optionValue: 'a' }, { optionValue: 'b' }]).cameras.length, 2);
  assert.throws(() => camerasFrom(null));
});
test('replay evicts globally by byte budget and never returns a future frame', () => {
  const cache = new ReplayBuffer(12, 1000);
  cache.add('a', jpeg, 10); cache.add('b', jpeg, 20); cache.add('a', jpeg, 30);
  assert.equal(cache.bytes, 12); assert.equal(cache.at('a', 25), null); assert.equal(cache.at('b', 25).time, 20);
  assert.equal(cache.at('a', 35).time, 30);
});
test('replay expires by age while idle and disabled replay retains nothing', () => {
  const cache = new ReplayBuffer(100, 1000); cache.add('a', jpeg, 10); cache.prune(1011);
  assert.equal(cache.bytes, 0); assert.equal(cache.oldest, null);
  const off = new ReplayBuffer(100, 0); off.add('a', jpeg, 1); assert.equal(off.bytes, 0);
});
test('oversize replay frames do not displace retained history', () => {
  const cache = new ReplayBuffer(6, 1000); cache.add('a', jpeg, 10); cache.add('a', Buffer.alloc(7), 20);
  assert.equal(cache.at('a', 20).time, 10);
});
test('MJPEG parses every possible split boundary and multiple frames', () => {
  const part = Buffer.concat([Buffer.from('--frame\r\nContent-Type: image/jpeg\r\nContent-Length: 6\r\n\r\n'), jpeg, Buffer.from('\r\n')]);
  const all = Buffer.concat([part, part]);
  for (let split = 1; split < all.length; split++) {
    const frames = []; const parser = new MjpegParser(f => frames.push(f)); parser.push(all.subarray(0, split)); parser.push(all.subarray(split));
    assert.equal(frames.length, 2); assert.deepEqual(frames[0], jpeg);
  }
});
test('MJPEG rejects missing/oversized lengths and corrupt JPEG', () => {
  for (const header of ['Content-Type: image/jpeg', 'Content-Length: 999999999', 'Content-Length: 0']) assert.throws(() => new MjpegParser(() => {}).push(Buffer.from(header + '\r\n\r\n')));
  assert.throws(() => new MjpegParser(() => {}).push(Buffer.alloc(16385)));
  assert.throws(() => checkJpeg(Buffer.from('HTML login page')));
});
test('night schedule crosses midnight and uses half-open boundaries', () => {
  const time = (h, m = 0) => new Date(2026, 0, 1, h, m);
  assert.equal(isNight(time(23), '20:00', '08:00'), true); assert.equal(isNight(time(7), '20:00', '08:00'), true);
  assert.equal(isNight(time(8), '20:00', '08:00'), false); assert.equal(isNight(time(15), '20:00', '08:00'), false);
  assert.equal(isNight(time(12), '10:00', '14:00'), true); assert.equal(isNight(time(12), '10:00', '10:00'), false);
});
test('red filters implement channel, maximum and mean without changing alpha', () => {
  assert.deepEqual([...redFilter(new Uint8ClampedArray([30, 90, 60, 255]), 1)], [30, 0, 0, 255]);
  assert.deepEqual([...redFilter(new Uint8ClampedArray([30, 90, 60, 255]), 2)], [90, 0, 0, 255]);
  assert.deepEqual([...redFilter(new Uint8ClampedArray([30, 90, 60, 255]), 3)], [60, 0, 0, 255]);
});
test('resolution policies distinguish tile, focus, maximum and server default', () => {
  const c = { width: 1920, height: 1080 }, tile = [320, 180], wall = [1280, 720];
  assert.equal(requestWidth('efficient', c, tile, wall, false), 320);
  assert.equal(requestWidth('balanced', c, tile, wall, false), 640);
  assert.equal(requestWidth('high', c, tile, wall, true), 2560);
  assert.equal(requestWidth('maximum', c, tile, wall, false), 2560);
  assert.equal(requestWidth('native', c, tile, wall, false), 0);
});
