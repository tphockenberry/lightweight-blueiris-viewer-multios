import { createHash } from 'node:crypto';
import { MAX_FRAME, serverURL, checkJpeg, camerasFrom } from './core.mjs';

export class BlueIrisClient {
  constructor(url, username = '', password = '') {
    this.base = serverURL(url); this.username = username; this.password = password;
    this.session = ''; this.authenticating = null; this.controller = new AbortController();
  }
  close() { this.controller.abort(); this.password = ''; this.session = ''; }
  async request(path, { json, stream = false } = {}) {
    const response = await fetch(new URL(path, this.base), {
      method: json ? 'POST' : 'GET', redirect: 'manual',
      headers: { ...(json ? { 'Content-Type': 'application/json' } : {}), ...(this.session ? { Cookie: `session=${this.session}` } : {}) },
      body: json ? JSON.stringify(json) : undefined,
      signal: AbortSignal.any([this.controller.signal, AbortSignal.timeout(stream ? 300000 : 15000)])
    });
    if (!response.ok) {
      await response.body?.cancel();
      const error = new Error(`Blue Iris HTTP ${response.status}.`);
      error.auth = response.status === 401 || response.status === 403 || (response.status >= 300 && response.status < 400);
      throw error;
    }
    return response;
  }
  async bytes(response, limit = MAX_FRAME) {
    const chunks = []; let size = 0;
    for await (const chunk of response.body) {
      size += chunk.length;
      if (size > limit) throw new Error('Blue Iris response exceeds size limit.');
      chunks.push(chunk);
    }
    return Buffer.concat(chunks);
  }
  async json(body) {
    return JSON.parse((await this.bytes(await this.request('json', { json: body }), 1024 * 1024)).toString());
  }
  async login() {
    if (this.authenticating) return this.authenticating;
    this.authenticating = (async () => {
      this.session = '';
      const challenge = await this.json({ cmd: 'login' });
      if (typeof challenge.session !== 'string' || !/^[\w-]{1,256}$/.test(challenge.session)) throw new Error('Invalid login challenge.');
      const response = createHash('md5').update(`${this.username}:${challenge.session}:${this.password}`).digest('hex');
      const answer = await this.json({ cmd: 'login', session: challenge.session, response });
      if (answer.result !== 'success') throw new Error('Blue Iris login failed. Check account and web access.');
      const session = answer.session || challenge.session;
      if (!/^[\w-]{1,256}$/.test(session)) throw new Error('Invalid session.');
      this.session = session;
    })();
    try { await this.authenticating; } finally { this.authenticating = null; }
  }
  async cameras() {
    let result;
    try { result = await this.json({ cmd: 'camlist', session: this.session }); }
    catch (e) { if (!e.auth) throw e; }
    if (!result || result.result === 'fail') {
      await this.login(); result = await this.json({ cmd: 'camlist', session: this.session });
    }
    if (result.result === 'fail') throw new Error('Camera access denied.');
    return camerasFrom(result.data);
  }
  async image(id, width, quality) {
    const query = new URLSearchParams();
    if (width) query.set('w', width);
    if (quality) query.set('q', quality);
    const bytes = await this.bytes(await this.request(`image/${encodeURIComponent(id)}?${query}`));
    checkJpeg(bytes); return bytes;
  }
}
