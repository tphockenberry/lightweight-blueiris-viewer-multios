export function isNight(now, start, end) {
  const minutes = text => { const [h, m] = text.split(':').map(Number); return h * 60 + m; };
  const n = now.getHours() * 60 + now.getMinutes(), s = minutes(start), e = minutes(end);
  return s === e ? false : s < e ? n >= s && n < e : n >= s || n < e;
}
export function redFilter(pixels, mode) {
  if (!mode) return pixels;
  for (let i = 0; i < pixels.length; i += 4) {
    pixels[i] = mode === 1 ? pixels[i] : mode === 2 ? Math.max(pixels[i], pixels[i + 1], pixels[i + 2]) : Math.floor((pixels[i] + pixels[i + 1] + pixels[i + 2]) / 3);
    pixels[i + 1] = pixels[i + 2] = 0;
  }
  return pixels;
}
export function requestWidth(mode, camera, tile, wall, focused) {
  if (mode === 'native') return 0;
  let [w, h] = focused ? wall : tile;
  if (mode === 'balanced' && !focused) { w = Math.min(w * 2, wall[0]); h = Math.min(h * 2, wall[1]); }
  if (mode === 'high') { w *= 2; h *= 2; }
  if (mode === 'maximum') { w = wall[0] * 2; h = wall[1] * 2; }
  return Math.max(1, Math.min(8192, Math.floor(Math.min(w, h * camera.width / camera.height))));
}
