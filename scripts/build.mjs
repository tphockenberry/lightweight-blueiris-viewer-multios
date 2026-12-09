import { cp, mkdir, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
const output = resolve('dist/lightweight-blueiris-viewer');
await mkdir(output, { recursive: true });
for (const file of ['server.mjs', 'lib', 'public', 'scripts', 'test', 'package.json', 'README.md', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'docs', 'start-windows.cmd', 'start-unix.sh']) {
  await cp(new URL(`../${file}`, import.meta.url), resolve(output, file), { recursive: true });
}
await writeFile(resolve(output, 'BUILD.txt'), 'Source distribution. Requires Node.js 22+ and a current browser. No dependencies or compilation.\n');
console.log(`Built portable source distribution: ${output}`);
