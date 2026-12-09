export const MAX_FRAME = 8 * 1024 * 1024;

export function serverURL(value) {
  const u = new URL(value);
  if (!['http:', 'https:'].includes(u.protocol) || u.username || u.password || u.search || u.hash)
    throw new Error('Use an http(s) server URL without credentials, query, or fragment.');
  if (!u.pathname.endsWith('/')) u.pathname += '/';
  return u;
}

export function integer(value, min, max, fallback) {
  const n = Number(value);
  return Number.isFinite(n) ? Math.max(min, Math.min(max, Math.round(n))) : fallback;
}

export function camerasFrom(data) {
  if (!Array.isArray(data)) throw new Error('Invalid camera list.');
  const groups = data.filter(c => Array.isArray(c.group));
  const first = groups[0];
  const definitions = data.filter(c => !Array.isArray(c.group) && typeof c.optionValue === 'string');
  const ids = first ? first.group : definitions.map(c => c.optionValue);
  const cameras = [...new Set(ids)].filter(id => typeof id === 'string' && id.length && id.length <= 256).slice(0, 64).map(id => {
    const d = definitions.find(c => c.optionValue === id) || {};
    const r = first?.rects?.[first.group.indexOf(id)];
    const rect = Array.isArray(r) && r.length === 4 && r.every(Number.isFinite) && first.width > 0 && first.height > 0 && r[2] > r[0] && r[3] > r[1]
      ? [r[0] / first.width, r[1] / first.height, (r[2] - r[0]) / first.width, (r[3] - r[1]) / first.height] : null;
    return { id, name: String(d.optionDisplay || d.display || id), width: integer(d.width, 1, 16384, 1920), height: integer(d.height, 1, 16384, 1080), rect };
  });
  return { cameras, aspect: first?.width > 0 && first?.height > 0 ? first.width / first.height : 16 / 9 };
}

// A global FIFO bounds compressed history, independent of camera count.
export class ReplayBuffer {
  constructor(maxBytes = 128 * 1024 * 1024, duration = 300000) {
    this.maxBytes = maxBytes; this.duration = duration; this.items = []; this.head = 0; this.bytes = 0;
  }
  add(id, data, time) {
    if (data.length <= this.maxBytes && this.duration > 0) {
      this.items.push({ id, data, time }); this.bytes += data.length;
    }
    this.prune(time);
  }
  prune(now) {
    while (this.head < this.items.length && (this.bytes > this.maxBytes || this.items[this.head].time < now - this.duration)) {
      this.bytes -= this.items[this.head].data.length;
      this.items[this.head++] = null; // Release evicted buffers before array compaction.
    }
    if (this.head > 1024 || this.head === this.items.length) { this.items = this.items.slice(this.head); this.head = 0; }
  }
  at(id, time) {
    for (let i = this.items.length - 1; i >= this.head; i--) {
      const frame = this.items[i];
      if (frame.id === id && frame.time <= time) return frame;
    }
    return null; // Never silently substitute a future/live frame for missing history.
  }
  get oldest() { return this.items[this.head]?.time ?? null; }
}

// Upstream sends multipart JPEG parts with Content-Length. Chunk boundaries are arbitrary.
export class MjpegParser {
  constructor(onFrame) { this.buffer = Buffer.alloc(0); this.length = null; this.onFrame = onFrame; }
  push(chunk) {
    this.buffer = Buffer.concat([this.buffer, chunk]);
    for (;;) {
      if (this.length === null) {
        const end = this.buffer.indexOf('\r\n\r\n');
        if (end < 0) { if (this.buffer.length > 16384) throw new Error('MJPEG header too large.'); return; }
        if (end > 16384) throw new Error('MJPEG header too large.');
        const match = /(?:^|\r\n)content-length:\s*(\d+)\s*(?:\r\n|$)/i.exec(this.buffer.subarray(0, end).toString('ascii'));
        this.length = Number(match?.[1]);
        if (!Number.isSafeInteger(this.length) || this.length < 4 || this.length > MAX_FRAME) throw new Error('Unsupported MJPEG part length.');
        this.buffer = this.buffer.subarray(end + 4);
      }
      if (this.buffer.length < this.length) return;
      const frame = Buffer.from(this.buffer.subarray(0, this.length));
      this.buffer = this.buffer.subarray(this.length); this.length = null;
      checkJpeg(frame); this.onFrame(frame);
    }
  }
}

export function checkJpeg(bytes) {
  if (bytes.length < 4 || bytes.length > MAX_FRAME || bytes[0] !== 255 || bytes[1] !== 216 || bytes.at(-2) !== 255 || bytes.at(-1) !== 217)
    throw new Error('Server did not return a complete JPEG.');
}
