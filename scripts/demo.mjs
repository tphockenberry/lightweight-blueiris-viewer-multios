// Synthetic local server for manual UI tests. No real camera or credentials used.
import http from 'node:http';
import { readFile } from 'node:fs/promises';
import { createViewer } from '../server.mjs';
const frames = JSON.parse(await readFile(new URL('../test/fixtures/demo-frames.json', import.meta.url), 'utf8')).map(s => Buffer.from(s, 'base64'));
const mock = http.createServer(async (req, res) => {
  if (req.url === '/json') {
    req.resume(); res.setHeader('Content-Type', 'application/json');
    return res.end(JSON.stringify({ result: 'success', data: [
      { group: ['front', 'garden'], width: 1280, height: 360, rects: [[0, 0, 640, 360], [640, 0, 1280, 360]] },
      { optionValue: 'front', optionDisplay: 'Front · DEMO', width: 640, height: 360 },
      { optionValue: 'garden', optionDisplay: 'Garden · DEMO', width: 640, height: 360 }
    ] }));
  }
  const frame = () => frames[Math.floor(Date.now() / 1000) % frames.length];
  if (req.url.startsWith('/image/')) { res.setHeader('Content-Type', 'image/jpeg'); return res.end(frame()); }
  if (req.url.startsWith('/mjpg/')) {
    res.setHeader('Content-Type', 'multipart/x-mixed-replace; boundary=frame');
    const timer = setInterval(() => { const b = frame(); res.write(Buffer.concat([Buffer.from(`--frame\r\nContent-Type: image/jpeg\r\nContent-Length: ${b.length}\r\n\r\n`), b, Buffer.from('\r\n')])); }, 100);
    req.on('close', () => clearInterval(timer)); return;
  }
  res.writeHead(404); res.end();
});
const viewer = createViewer();
mock.listen(47832, '127.0.0.1', () => console.log('Synthetic Blue Iris URL: http://127.0.0.1:47832/ (no credentials)'));
viewer.server.listen(47831, '127.0.0.1', () => console.log(`Viewer: http://127.0.0.1:47831/#${viewer.token}`));
for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => { mock.closeAllConnections(); mock.close(); void viewer.stop(); });
