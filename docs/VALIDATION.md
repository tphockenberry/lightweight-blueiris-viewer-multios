# Validation record and acceptance checklist

Date: 2026-12-09.

## Executed locally

- Windows development host, Node.js v24.22.3: `node --test test/*.test.mjs` passed 18 tests after correcting a test that attempted to override Host using fetch (the runtime ignored that override). The final Host rejection test uses a raw HTTP request.
- Protocol tests use synthetic HTTP servers. They cover challenge digest authentication, anonymous mode, bad credentials, shared concurrent login, session expiry/recovery, URL prefixes, camera-ID escaping, JPEG width/quality, MJPEG acquisition and cancellation, and failed connection replacement without losing the previous connection.
- Unit tests cover camera normalization, replay age and byte eviction, missing-history behavior, multipart fragmentation, malformed/oversized stream headers, URL validation, night schedule boundaries, red filters, and resolution policies.
- Local HTTP tests cover launch-token enforcement, foreign-Origin rejection, DNS-rebinding Host rejection, restricted static assets, API connect/frame/replay/disconnect, and credential omission from status.
- In-app Chromium browser against the synthetic demo: observed two changing JPEG camera images, enlarged camera view, paused replay, return-to-live action, MJPEG reconnect with changing frames, red filter rendering, and successful disconnect. Browser testing required running the local service outside the restricted command environment; the initial restricted server was unreachable from the browser.
- JavaScript syntax checks and source-distribution build were executed. The test suite checks protocol framing with small synthetic JPEG-like byte sequences; the browser demo uses actual generated JPEG files.

## Not executed / not claimed

- No real Blue Iris connection, credential validation, actual session-duration behavior, or server-version compatibility matrix.
- No local macOS/Linux runs. The CI matrix is supplied for future verification; its presence alone is not evidence that it passed.
- No native installer, signing, notarization, app-store package, or bundled runtime build.
- No complete visual regression or keyboard/accessibility audit. Full-screen behavior, every layout/filter option, background-tab operation, browser reload, and long-duration unattended operation remain acceptance items.
- No measured minimum RAM, CPU, bandwidth, or parity percentage. No comparison benchmark against Java.

## Real-server acceptance

1. Start with JPEG, replay off, one camera, and the server's normal web account. Confirm login and image content. Verify invalid credentials produce a useful error.
2. Enable all intended cameras. Test hide/show, grid and Blue Iris layout, focus, resolution, quality, full screen, and changing window size.
3. Enable replay with 16 MiB / one minute. Watch actual history grow and evict. Seek, pause, resume, and return live. Confirm unavailable history is labeled. Leave live acquisition running while viewing replay.
4. Disconnect the network or stop the Blue Iris web service briefly. Confirm stalled warnings, capped retries, recovery, and session reauthentication. Check that no old frame is labeled as a current live frame during the outage.
5. Repeat using MJPEG. Confirm the server emits Content-Length on each JPEG part. Check planned five-minute reconnection and 15-second idle timeout.
6. Test HTTPS with a trusted certificate; if needed supply a private CA via Node's normal trust configuration. Confirm an untrusted certificate fails.
7. Test overnight schedule boundaries, each red filter, and image brightness. Confirm OS brightness is unchanged.
8. Run for at least an hour and inspect both Node and browser memory, CPU, and network use. Test minimizing/backgrounding and resuming. Record OS, browser, Node, Blue Iris version, camera count/resolution, transport, interval, quality, and replay budget.
9. Repeat on Windows 11 Edge/Chrome, macOS, and Linux before marking those environments verified. Never treat mock tests as a substitute for server acceptance.
