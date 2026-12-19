# Development instructions

- Use current main, retrieve only relevant modules, preserve functionality, use one atomic commit when practical.
- Rust native viewer: src/app.rs UI, config.rs settings, engine.rs acquisition, blueiris.rs protocol, decoder.rs worker pool, replay.rs history, credentials.rs OS vault, vault_worker.rs serialized credential work, diagnostics.rs metrics.
- Do not introduce Python, Java, Node.js, browser runtime, webview or localhost service.
- Keep credentials out of config/logs, preserve TLS verification and response limits.
- Set Cargo.toml package version, add matching ## vX.Y.Z changelog section, update README current version and build instructions.
- Test and lint; let .github/workflows/test.yml build the Windows installer/ZIP, both macOS DMGs, Linux AppImage/TAR.GZ and SHA256SUMS, then publish immutable releases only after all builds pass.
- Avoid unnecessary dependencies, repeated GitHub queries or polling. Report verified status and any untested gaps. Do not claim performance gains without a baseline.

- Advanced layout and presets: src/layout.rs; second native viewport and configuration file UI: src/app.rs; benchmark: src/benchmark.rs; tray: src/desktop.rs. Keep the supplied icon in packaging/blueirisviewer.png; generate native package icons using packaging/generate_icons.py (build-time only).

- v0.2.0 preview: src/servers.rs scopes camera IDs and profiles; engine.rs shares capture/history across independently cancellable server tasks; monitor.rs/alerts.rs handle status/alerts; security.rs permits only authorized discrete PTZ; scheduler.rs/transforms.rs/logging.rs/notifications.rs contain optional features. Keep read-only default and preserve server/account TLS and permissions. Do not publish a stable release until preview acceptance gaps are resolved.

- H.264 preview: src/video.rs is the optional hardware FFmpeg pipe decoder; all HTTP/TLS/authentication remains in blueiris.rs. No credentials, network URLs or shell invocation in decoder subprocesses. Preserve JPEG fallback, global stream cap and bounded raw replay. No stable release until hardware and live server acceptance.
