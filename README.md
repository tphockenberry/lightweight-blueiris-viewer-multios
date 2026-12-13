# Lightweight Blue Iris Viewer MultiOS

**v0.1.2 — advanced layouts, second monitor, JPEG benchmarking and desktop integration.** Windows 11 is the primary target; macOS and Linux builds are also configured. This replaces the original v0.0.1 Node/browser architecture. No Java, Node.js, Electron, webview, external browser, local HTTP server or loopback URL is required. The application connects directly to the Blue Iris web server over HTTP(S).

## Run

Download from [GitHub Releases](https://github.com/tphockenberry/lightweight-blueiris-viewer-multios/releases/latest).

| Platform | Package | How to run |
| --- | --- | --- |
| Windows 11 x64 | `*-Windows-x64-Setup.exe` | Run the installer. It installs for the current user without requiring administrator access, creates a Start menu shortcut, and offers an optional desktop shortcut. |
| Windows 11 x64 | `*-Windows-x64-Portable.zip` | Extract the entire ZIP, then run BlueIrisViewer.exe inside the extracted folder. |
| macOS Apple Silicon | `*-macos-arm64.dmg` | Open the DMG and drag BlueIrisViewer.app into Applications. |
| macOS Intel | `*-macos-x64.dmg` | Open the DMG and drag BlueIrisViewer.app into Applications. |
| Linux x64 | `*-Linux-x64.AppImage` | Make executable (chmod +x filename.AppImage) and launch. |
| Linux x64 | `*-Linux-x64-Portable.tar.gz` | Extract and launch BlueIrisViewer/BlueIrisViewer. |

The application is compiled to native code using Cargo, egui/eframe and wgpu. No Python, Java, Node.js or browser runtime is installed. A compatible graphics driver is required. Packages are unsigned and not notarized, so operating-system security warnings may appear. Verify the SHA-256 hashes in SHA256SUMS.txt. Linux requires compatible glibc (Ubuntu 22.04 build baseline), a desktop environment and, for AppImage, FUSE support; use the tar.gz if FUSE is unavailable. Portable packages still store preferences in the usual per-user configuration directory, not beside the executable. Uninstalling the Windows app preserves those preferences.

For development, install Rust stable and Cargo. Linux requires build libraries for X11/Wayland, graphics and D-Bus (see the workflow). Run `cargo run --release`. On Windows the source launcher uses Cargo; the installer does not require it.

In Settings, enter your actual Blue Iris web server address (e.g. http://192.168.1.10:81/), username and password. Choose Connect / Reconnect. HTTPS and standard certificate validation are supported; provide a private CA PEM file if necessary. Redirects and ambient HTTP proxies are disabled. Remember credentials is enabled by default. After a successful connection, the password is saved in Windows Credential Manager, macOS Keychain, or Linux Secret Service (not settings.json). Subsequent launches connect automatically when a matching saved credential is available. The existing settings.json schema and credential payload are retained; older vault entries may not be accessible to the Rust keyring implementation, in which case re-enter the password once. Leave the password blank on reconnect to reuse it for the exact same server and username. To forget it and disable automatic login, uncheck Remember credentials and Connect / Reconnect. If the credential store is unavailable, manual sign-in remains available; no plaintext fallback is used. Linux requires an unlocked Secret Service provider (e.g. GNOME Keyring or a compatible KWallet service). Prefer HTTPS or a trusted LAN.

## Features

- Direct Blue Iris challenge login, camera discovery and automatic authentication recovery.
- JPEG polling or multipart MJPEG; resolution and quality controls for JPEG.
- Native multi-camera wall, click-to-enlarge, automatic/manual grid, server-provided layout, fill mode, camera visibility.
- Dark grayscale desktop controls and Windows 11 title bar, single camera header with right-aligned feed status.
- Full screen, borderless window, remembered window geometry and preferences.
- Optional globally bounded compressed RAM replay; live, seek, pause/resume, and keyboard stepping.
- GPU texture tint for day/night red filters, scheduled image brightness, heartbeat, stalled-feed labels and frame counts.
- O Settings, F full screen, L live, Space pause/resume, Left/Right replay, Escape return from focus/fullscreen/borderless.

Replay is disabled by default. When enabled, defaults are 128 MiB and five minutes; oldest frames are evicted first. History is not a total memory limit. Up to 64 cameras, 8 MiB per compressed frame, 32 million source pixels and 1920x1080 display rendering per tile. MJPEG consumes incoming bandwidth continuously and requires Content-Length multipart parts. Hidden camera streams are cancelled on visibility change; focus slows other feeds. JPEG decoding and resizing use a bounded native worker pool, with GPU texture reuse. Decoding uses the image crate's JPEG backend. Connection and capture changes require reconnect. No recording is written to disk.

Settings are saved in the OS user configuration directory, excluding passwords. History and active credentials are cleared on disconnect; remembered credentials remain in the OS credential store until disabled or replaced. Disconnect does not auto-reconnect during the same session; network work is cancellable. The viewer does not listen on any local port.

## Performance and desktop options

Choose Legacy (preserves the earlier capture interval), Eco (2/10/1 FPS grid/focus/background), Balanced (5/15/2), Performance (15/30/5), or Custom. These are target rates; actual rates depend on the server and transport. MJPEG continues receiving its stream at server speed. Display-size requests account for DPI; native resolution mode requests the original source. When minimized, rendering stops and capture pauses unless replay is enabled or the option is disabled.

Right-click a camera to focus, hide or refresh its displayed image. Display settings provide adjustable spacing/header height, optional control auto-hide, always-on-top, startup fullscreen and Windows per-user startup registration. Move the mouse or press O to reveal controls. Performance settings can display process CPU, RAM, aggregate camera capture/texture rate, JPEG payload throughput, average decode time, superseded jobs and uptime. GPU utilization is not estimated. Export diagnostics from the statistics bar; the bounded event log contains only fixed status labels, no server URLs, credentials or session tokens. The default renderer is wgpu; launch with --glow to use OpenGL, or the app attempts a separate OpenGL process if wgpu returns an error.

Credential-store access is performed on a serialized background worker. An already executing OS vault operation cannot be interrupted, but obsolete queued operations are skipped. Stored credentials may need one-time re-entry after migration. Uncheck remember credentials to forget them; manual connection remains available. Failed startup network connections retry with backoff until disconnected.

## Advanced layouts and desktop integration

- Select Grid, Featured (large first camera), Horizontal or Vertical in Display. The server layout remains available with Grid. Reorder cameras using the arrows in Cameras; save, load and delete up to 32 named layout presets.
- Assign cameras to Monitor 2 using Settings or a camera's context menu. Open Monitor 2 from the toolbar or M, then drag the independent native window to the desired display and use its Fullscreen button. Both windows share the same server connection, replay clock and credential state. Closing the second window returns its cameras to the main wall. Window placement remains subject to the window manager, especially Wayland. This release supports two camera windows, not arbitrary per-monitor independent sessions.
- Windows notification-area menu offers show, minimize and exit (the minimized viewer retains its taskbar entry). macOS retains normal Dock integration. Linux portable packages include an optional per-user install-desktop.sh launcher script; AppImage contains the desktop metadata.
- The supplied blue eye artwork is embedded in the application and used for the Windows executable and installer, macOS ICNS and Linux PNG desktop icon. The source icon is a 96px indexed PNG conversion of the supplied artwork, enlarged for higher-resolution package formats.
- In Performance select Standard or Scaled JPEG decoding. The scaled decoder uses reduced-resolution IDCT when supported; unsupported pixel formats fall back to Standard. Run JPEG benchmark to compare median decode+resize time for synthetic 720p, 1080p and 4K samples on your hardware. CI also records a release-mode benchmark artifact. No measured speedup is assumed.
- GPU upload budgets, quantized texture sizes during resizing, RGB conversion and configurable linear/nearest sampling reduce unnecessary texture churn. Existing GPU tint and persistent textures remain. GPU profiling and custom shaders are not part of this release.
- The Files tab exports current settings to a new JSON file, or imports settings into a reviewable draft. Passwords, sessions and replay frames are excluded; server URL, username and preferences are included. Imported configurations disable automatic login and Windows startup until you opt in again. Choose Connect / Reconnect to apply connection changes. Keep backups private.

## Test and build

    cargo test --all-targets
    cargo build --release --locked

CI resolves one Cargo.lock per run and shares it across the platform jobs; the lock is downloadable as a workflow artifact. The repository does not yet contain a committed lockfile, so separate workflow runs may resolve newer compatible dependencies.

Build separately on each target OS. GitHub Actions runs the tests and builds all packages. A push to main or a matching version tag automatically publishes a new GitHub Release only after all four build jobs succeed; published versions are never overwritten. To release a new version, update the package version in Cargo.toml and add a corresponding changelog section headed `## vX.Y.Z`, then commit to main (or push the matching tag). The release job creates a tag at the tested commit if it does not already exist. A workflow-dispatch run can retry a failed build. Pull requests do not publish.

To build the Windows installer locally, generate icons with python packaging/generate_icons.py (requires Pillow only at build time), install Inno Setup 6, build the Cargo release executable, place BlueIrisViewer.exe in dist/BlueIrisViewer, copy LICENSE, README.md and THIRD_PARTY_NOTICES.md into dist/BlueIrisViewer, then run ISCC.exe /DAppVersion=0.1.2 packaging/windows.iss. The installer appears in release-assets.

The Rust migration requires real-server and platform acceptance testing. No CPU, memory or performance improvement over Python or Java is claimed until measured. Native GUI interaction, high camera count performance, installer installation/uninstallation, and macOS/Linux compatibility require acceptance testing.

## Historical versions and gaps

The first implementation is designated **v0.0.1** (its original package metadata said 0.1.0). Its Node/browser source remains in Git history. The historical upstream feature audit in docs/FEATURE_AUDIT.md describes that original implementation, not verified parity for this version.

Current gaps include disk replay, physical monitor brightness, libjpeg-turbo switch, drag-anywhere window movement, and error-log export. Audio, PTZ, H.264/H.265 and recorded-clip browsing are not implemented. The desktop rewrite does not claim full upstream feature parity. See CHANGELOG.md and docs/VALIDATION.md.

MIT; independent third-party viewer. Original upstream audit: https://github.com/bp2008/blueirisviewer. See THIRD_PARTY_NOTICES.md.
