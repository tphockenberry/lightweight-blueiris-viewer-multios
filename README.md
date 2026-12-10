# Lightweight Blue Iris Viewer MultiOS

**v0.0.2 — native desktop preview.** Windows 11 is the primary target; macOS and Linux builds are also configured. This replaces the original v0.0.1 Node/browser architecture. No Java, Node.js, Electron, webview, external browser, local HTTP server or loopback URL is required. The application connects directly to the Blue Iris web server over HTTP(S).

## Run

Download the platform-specific artifact from the GitHub Actions workflow after a successful build. Extract it and launch BlueIrisViewer.exe (Windows), BlueIrisViewer.app (macOS), or BlueIrisViewer/BlueIrisViewer (Linux). Keep the packaged directory intact. Artifacts are unsigned; platform security warnings may apply. Python and Pillow are included in packaged builds. Linux builds require a compatible glibc and desktop environment.

For development, install Python 3.11+ with Tk support, then:

    python -m pip install -r requirements.txt
    python viewer.py

On Linux, install your distribution's Python Tk package if missing (e.g. python3-tk on Ubuntu, python3-tkinter on Fedora/RHEL). On Windows use the Python installer with Tcl/Tk support. The included scripts are source launchers.

In Settings, enter your actual Blue Iris web server address (e.g. http://192.168.1.10:81/), username and password. Choose Connect / Reconnect. HTTPS and standard certificate validation are supported; provide a private CA PEM file if necessary. Redirects and ambient HTTP proxies are disabled. Passwords are not persisted; reconnect requires re-entry. Prefer HTTPS or a trusted LAN.

## Features

- Direct Blue Iris challenge login, camera discovery and automatic authentication recovery.
- JPEG polling or multipart MJPEG; resolution and quality controls for JPEG.
- Native multi-camera wall, click-to-enlarge, automatic/manual grid, server-provided layout, fill mode, camera visibility.
- Full screen, borderless window, remembered window geometry and preferences.
- Optional globally bounded compressed RAM replay; live, seek, pause/resume, and keyboard stepping.
- Day/night red filters, scheduled image brightness, heartbeat, stalled-feed labels and frame counts.
- O Settings, F full screen, L live, Space pause/resume, Left/Right replay, Escape return from focus/fullscreen/borderless.

Replay is disabled by default. When enabled, defaults are 128 MiB and five minutes; oldest frames are evicted first. History is not a total memory limit. Up to 64 cameras, 8 MiB per compressed frame, 32 million source pixels and 1920x1080 display rendering per tile. MJPEG consumes incoming bandwidth continuously and requires Content-Length multipart parts. Hidden camera streams stop on the next frame or timeout; focus slows other feeds. Connection and capture changes require reconnect. No recording is written to disk.

Settings are saved in the OS user configuration directory, excluding passwords. History and active credentials are cleared on disconnect; worker network calls may take up to their socket timeout to finish. The viewer does not listen on any local port.

## Test and build

    python -m unittest discover -s tests -v
    python -m pip install -r requirements-build.txt
    python -m PyInstaller --noconfirm --clean --windowed --onedir --name BlueIrisViewer viewer.py

Build separately on each target OS. The GitHub Actions matrix tests and packages Windows, macOS and Linux. The new desktop interface is not yet validated against a real Blue Iris server or benchmarked against Java. No signed installers are provided. Native GUI interaction, high camera count performance, and macOS/Linux compatibility require acceptance testing.

## Historical versions and gaps

The first implementation is designated **v0.0.1** (its original package metadata said 0.1.0). Its Node/browser source remains in Git history. The historical upstream feature audit in docs/FEATURE_AUDIT.md describes that original implementation, not verified parity for this version.

Current gaps include disk replay, physical monitor brightness, libjpeg-turbo switch, drag-anywhere window movement, and error-log export. Audio, PTZ, H.264/H.265 and recorded-clip browsing are not implemented. The desktop rewrite does not claim full upstream feature parity. See CHANGELOG.md and docs/VALIDATION.md.

MIT; independent third-party viewer. Original upstream audit: https://github.com/bp2008/blueirisviewer. See THIRD_PARTY_NOTICES.md.
