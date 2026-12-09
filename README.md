# Lightweight Blue Iris Viewer

A non-Java, local camera wall for Windows 11, with portable source for macOS and Linux. A small Node.js service talks to Blue Iris; your existing browser displays the cameras. No npm packages, bundled Chromium, cloud service, telemetry, or Java runtime are required.

**Status: initial implementation, not verified feature parity.** Automated protocol tests and synthetic-camera browser checks pass on the development Windows host. A real Blue Iris server, macOS, and Linux have not yet been tested. See [feature audit](docs/FEATURE_AUDIT.md) and [validation record](docs/VALIDATION.md).

## Run on Windows 11

1. Install Node.js 22 or newer from [nodejs.org](https://nodejs.org/). Use a supported LTS version.
2. Download/extract this repository, then double-click `start-windows.cmd`, or run `node server.mjs` in its directory.
3. Open the **complete private launch link** printed in the terminal in Edge, Chrome, Firefox, or another modern browser. Keep the terminal open. The link includes a temporary access token; do not share it.
4. Enter your Blue Iris **web server** URL (for example `http://192.168.1.10:81/`), username, and password. Enable replay if desired, then Connect.
5. Ctrl+C in the terminal stops the service. Disconnect also clears active credentials and replay. Closing the browser alone does not stop capture.

No `npm install` is needed. Passwords are not saved by the application. You must re-enter the password on reconnect; your browser's password manager is separate. Server address, username, and display preferences are stored in browser local storage. One viewer process controls one server; use one browser tab per process.

## macOS and Linux

Install Node.js 22+, extract the repository, and run:

```sh
sh start-unix.sh
```

Open the printed link in a current browser. No platform-specific code is used by the service; these platforms are **targets, not locally verified platforms**. The included CI definition tests the core on all three operating systems when run.

## Controls

- Click a camera to enlarge; click again or Escape to return to the wall.
- Settings / **O**: connection, camera visibility, grid, resolution, filters, and replay budget.
- **F** / Full screen: browser full screen. **L** / Live: exit replay.
- Replay slider selects a delay behind the current time. Cameras share the requested wall-clock time; each uses its last retained frame at or before that time.
- Space / Pause replay freezes that time; Resume continues with the accumulated delay. Left/right arrows move by one second. Missing/evicted history is labeled, never silently replaced with live video.
- Red filters and a local-time night schedule are available. Brightness changes the images only, not the physical monitor.
- Hidden cameras stop acquisition. Focus slows other cameras but continues capturing their replay.

Display settings take effect when saved; capture/replay/transport changes require reconnecting. Reconnecting clears old history. Server layout uses the first camera group's rectangles; invalid or unavailable rectangles fall back to a grid. Custom row counts expand when necessary to keep all visible cameras accessible.

## Resource use and limits

Replay defaults to **off**. When enabled, its default compressed history budget is 128 MiB and five minutes; the first limit reached evicts the oldest frames across all cameras. This is RAM replay, not a disk cache or recorder. History, credentials, and server sessions disappear on stop. OS paging/crash dumps are outside the application's control.

The history budget is **not a total process memory limit**: the service also holds one latest JPEG per active camera, in-flight responses, metadata, and parser buffers; the browser holds decoded images and canvases. Maximum 64 cameras and 8 MiB per JPEG. The UI caps decoded width at 1920 and each canvas at 1920×1080 to limit memory. Original compressed frames are retained at the requested acquisition resolution. The UI refreshes at up to approximately 10 Hz; network/decode time and browser background throttling lower this rate. No measured memory/CPU advantage over Java is claimed.

JPEG is the default and usually the better bandwidth choice. MJPEG consumes the incoming stream continuously, retaining frames at the configured interval; it does **not** throttle network bandwidth and requires multipart parts with `Content-Length`. It ignores JPEG width/quality settings and reconnects at least every five minutes. Use a trusted LAN or HTTPS. This app validates TLS certificates; for a private CA, launch Node with `NODE_EXTRA_CA_CERTS` pointing to its PEM certificate. There is no insecure TLS switch.

## Test and build

```sh
node --test test/*.test.mjs
node scripts/build.mjs
```

The build copies runnable source, launchers, licenses, and documentation into `dist/lightweight-blueiris-viewer/`. It is a portable **source distribution**, not an `.exe`, `.app`, installer, or runtime bundle. Copy that folder to another computer with Node installed. To zip it on Windows:

```powershell
Compress-Archive -Path dist/lightweight-blueiris-viewer -DestinationPath dist/lightweight-blueiris-viewer.zip -Force
```

For a synthetic UI demo without a Blue Iris server, run `node scripts/demo.mjs`, open the printed viewer link, and connect to `http://127.0.0.1:47832/` with empty credentials. The demo shows moving colored blocks, not surveillance footage. Ctrl+C stops both services. Stop any other viewer on the default port first.

Set `PORT` to choose another viewer port (default 47831). For example in PowerShell: `$env:PORT = '47840'` followed by `node server.mjs`. Use the printed `127.0.0.1` URL; `localhost` is intentionally not accepted by the Host check. The service binds only to loopback. Do not proxy it onto the network.

## Known gaps

No native window geometry persistence, arbitrary borderless-window mode, drag-anywhere window movement, physical monitor brightness control, disk replay, error-log export, or libjpeg-turbo toggle. Browser full screen and browser-managed window placement provide partial alternatives. No camera audio, PTZ, recorded-clip browser, H.264/H.265 decoding, recording export, or multi-server profiles; these were not identified as implemented features of the audited upstream Java app. Real server acceptance and multi-OS validation remain required before relying on it for unattended monitoring.

## License

MIT. Upstream audit: [bp2008/blueirisviewer](https://github.com/bp2008/blueirisviewer), commit `3b63389a6147a223771810496b8c8dd6ff97338a`. Upstream's notice is retained in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). No Java binaries, fonts, skin assets, or native upstream libraries are bundled. This project is an independent third-party viewer, not Blue Iris software.
