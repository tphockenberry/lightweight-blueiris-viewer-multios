import { setTimeout as sleep } from 'node:timers/promises';
import { BlueIrisClient } from './client.mjs';
import { ReplayBuffer, MjpegParser, integer } from './core.mjs';

export class Engine {
  constructor(config) {
    this.client = new BlueIrisClient(config.url, String(config.username || ''), String(config.password || ''));
    this.interval = integer(config.interval, 50, 60000, 450);
    this.quality = integer(config.quality, 0, 100, 0);
    this.mode = config.mode === 'mjpeg' ? 'mjpeg' : 'jpeg';
    this.history = new ReplayBuffer(integer(config.memory, 16, 512, 128) * 1024 * 1024, config.replay ? integer(config.minutes, 1, 60, 5) * 60000 : 0);
    this.latest = new Map(); this.errors = new Map(); this.widths = new Map();
    this.hidden = new Set(); this.focus = ''; this.stopped = false; this.bytes = 0; this.frames = 0; this.started = Date.now();
    this.tasks = [];
  }
  async start() {
    const data = await this.client.cameras();
    if (this.stopped) return;
    this.cameras = data.cameras; this.aspect = data.aspect;
    this.tasks = this.cameras.map(camera => this.loop(camera));
  }
  stop() { this.stopped = true; this.client.close(); this.latest.clear(); this.history = new ReplayBuffer(0, 0); }
  save(id, data) {
    if (this.stopped || this.hidden.has(id)) return;
    const time = Date.now();
    this.latest.set(id, { id, data, time }); this.history.add(id, data, time);
    this.errors.delete(id); this.bytes += data.length; this.frames++;
  }
  delay(id) { return this.focus && this.focus !== id ? this.interval + 1000 : this.interval; }
  async loop(camera) {
    let failures = 0;
    while (!this.stopped) {
      let delay = this.delay(camera.id);
      try {
        if (this.hidden.has(camera.id)) { await sleep(500, undefined, { signal: this.client.controller.signal }); continue; }
        if (this.mode === 'jpeg') this.save(camera.id, await this.client.image(camera.id, this.widths.get(camera.id) || 0, this.quality));
        else {
          const response = await this.client.request(`mjpg/${encodeURIComponent(camera.id)}/video.mjpg`, { stream: true });
          let last = 0;
          const parser = new MjpegParser(frame => {
            if (Date.now() - last >= this.delay(camera.id)) { this.save(camera.id, frame); last = Date.now(); }
          });
          const reader = response.body.getReader();
          try {
            while (!this.stopped && !this.hidden.has(camera.id)) {
              let timer;
              const part = await Promise.race([reader.read(), new Promise((_, reject) => { timer = setTimeout(() => reject(new Error('MJPEG stream stalled.')), 15000); })]).finally(() => clearTimeout(timer));
              if (part.done) throw new Error('MJPEG stream ended.');
              parser.push(part.value);
            }
          } finally { await reader.cancel().catch(() => {}); }
        }
        failures = 0;
      } catch (error) {
        if (this.stopped) break;
        this.errors.set(camera.id, error.auth ? 'Session expired; reconnecting.' : 'Feed unavailable; retrying.');
        if (error.auth) { try { await this.client.login(); } catch { this.errors.set(camera.id, 'Login failed; retrying.'); } }
        delay = Math.min(30000, 500 * 2 ** Math.min(++failures, 6));
      }
      try { await sleep(delay, undefined, { signal: this.client.controller.signal }); } catch { break; }
    }
  }
  status() {
    this.history.prune(Date.now());
    return { cameras: this.cameras || [], aspect: this.aspect, mode: this.mode, replay: this.history.duration > 0,
      historyBytes: this.history.bytes, historyLimit: this.history.maxBytes, oldest: this.history.oldest,
      frames: this.frames, bytes: this.bytes, started: this.started,
      feeds: Object.fromEntries((this.cameras || []).map(c => [c.id, { time: this.latest.get(c.id)?.time || 0, error: this.errors.get(c.id) || '' }])) };
  }
}
