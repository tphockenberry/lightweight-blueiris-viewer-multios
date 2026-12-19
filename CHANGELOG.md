# Changelog

## v0.2.1 — H.264 hardware-decoding preview
- Add optional H.264 MPEG-TS transport using authenticated direct Blue Iris requests and FFmpeg hardware decoding: D3D11VA on Windows, VideoToolbox on macOS and VA-API on Linux.
- Keep the native Rust GUI, secure session/TLS handling, shared decoder queue, camera transforms, multi-server layouts and JPEG/MJPEG fallback.
- Bound H.264 to four concurrent subprocesses, cap output to 1080p, cancel on hide/disconnect, and label actual hardware-produced frames or JPEG fallback.
- Add hardware argument, dimensions and RGB frame validation tests. FFmpeg is installed separately only for H.264; no new application runtime or bundled codec binary.
- H.264 replay retains bounded RGB frames, not compressed JPEGs; hardware, live server compatibility and performance require manual validation.

## v0.2.0 — multi-server surveillance monitoring preview
- Add primary migration and additional independent server profiles, scoped camera identifiers, secure profile credentials, connection testing, unified layouts and bounded shared resources.
- Add server metadata indicators, recent alert history and lazy thumbnails, native optional notifications, quiet hours/cooldowns and automatic focus.
- Add read-only default and permission-checked, rate-limited, discrete PTZ steps and preset recall.
- Add sortable server/camera health, weekday preset schedules, main-window camera cycling, GPU digital zoom and persistent orientation, performance overrides and bounded rotating status logs.
- Preserve the native Rust viewer and existing platform packaging. Publish this development milestone as a prerelease, not the latest stable release.
- Full specification parity, actual Blue Iris API behavior, physical PTZ safety, multi-monitor and notifications, platform GUI acceptance and performance benchmarks remain unverified; see README and validation notes.

## v0.1.2 — advanced layouts and desktop integration
- Add featured, horizontal and vertical layouts, camera reordering, named layout presets and a second independently focused camera window with shared connection and replay state.
- Add optional Windows notification-area menu and Linux desktop launcher; use supplied blue eye artwork for application and platform package icons.
- Add scaled JPEG decoder and synthetic standard-vs-scaled benchmark in the viewer and Linux CI.
- Limit per-update GPU texture uploads, bucket texture dimensions, avoid unnecessary RGBA conversion and expose texture sampling.
- Add JSON configuration import/export with a draft review step and no stored passwords or sessions.
- Preserve automated installer and release packaging. Native multi-monitor, tray behavior, decoder performance and real server acceptance remain to be validated.

## v0.1.1 — performance, reliability and interface refinement
- Add adaptive FPS profiles and custom capture rates, DPI-aware requests and texture sizing, minimized-window capture policy, and event-triggered frame updates.
- Replace queued decoder jobs with newer frames per camera, prioritize focus, and invalidate stale render state across replay, focus and disconnect.
- Add compact toolbar, optional control auto-hide, camera context menu, adjustable spacing and header height, always-on-top, startup fullscreen and Windows startup registration.
- Add optional low-frequency process and camera metrics, bounded status-event log and sanitized diagnostic export.
- Move credential operations to a serialized worker and retry transient initial connection failures; add OpenGL fallback and reduce redundant settings writes.
- Retain existing installer and platform releases; add Cargo caching, clippy and a shared per-workflow lockfile. Cross-platform/manual acceptance and benchmarks remain outstanding.

## v0.1.0 — native Rust migration
- Replace the Python/Tkinter/Pillow runtime with Rust, egui/eframe, wgpu, Tokio and reqwest.
- Port direct challenge login, camera discovery, JPEG/MJPEG, bounded RAM replay, dark camera headers, grid/server layouts, focus, settings, night tint, and OS credential storage.
- Use a bounded parallel decoder pool, GPU texture reuse and cancellable asynchronous camera acquisition.
- Preserve the prior settings path/schema, credential payload and installer identity; older vault entries may require one-time password re-entry.
- Switch the four-platform build matrix to Cargo; retain installer, portable archives, DMGs, AppImage, checksums and automatic release gating.
- Add Rust protocol/parser, replay, config migration, credential payload and decoding tests. Live-server behavior, UI parity and performance remain unverified until acceptance testing.

## v0.0.4 — dark UI and remembered sign-in
- Apply a dark grayscale theme to the viewer and settings, including Windows 11 native title bars and camera borders.
- Merge camera name and right-aligned live/replay/error status into a single top header; remove the bottom status bar.
- Remember credentials in the operating system's credential store after successful connection; automatically connect on startup when the saved server and username match.
- Provide an opt-out and credential removal; preserve manual connection if the OS credential store is unavailable. Never persist passwords in settings.json.
- Add credential handling unit tests; retain all existing platform packaging and release automation.

## v0.0.3 — automatic releases and installation
- Publish versioned GitHub Releases only after all build and test jobs succeed; skip existing published versions.
- Add a per-user Windows x64 Inno Setup installer with Start menu shortcut, optional desktop shortcut and uninstall support.
- Retain Windows portable ZIP; add macOS Intel/Apple Silicon DMGs and Linux x64 AppImage plus portable tar.gz.
- Publish SHA-256 checksums and update download instructions. Packages remain unsigned and installer/runtime acceptance testing is outstanding.
- No changes to camera capture or viewer behavior.

## v0.0.2 — native desktop preview
- Replace Node.js/browser/loopback service with a direct Python/Tk desktop client and Pillow image decoding.
- Port Blue Iris challenge authentication, camera discovery, JPEG/MJPEG, camera wall, focus, layouts, RAM replay, night filters, and feed health.
- Add native fullscreen, borderless mode, geometry persistence, OS-native launchers, and standalone build automation for Windows, macOS, and Linux.
- Store settings without passwords; enforce certificate verification, bounded responses and replay.
- New implementation needs real-server, native GUI, platform packaging, and resource-use acceptance testing.

## v0.0.1 — initial implementation (historical)
- Node.js service with browser camera wall, local loopback access, challenge authentication, JPEG/MJPEG, replay, filters, and layouts.
- Original repository package metadata used 0.1.0; this changelog designates that existing implementation v0.0.1.
