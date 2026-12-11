# Lightweight Blue Iris Viewer MultiOS

**v0.0.4 — dark desktop UI and automatic sign-in.** Windows 11 is the primary target; macOS and Linux builds are also configured. This replaces the original v0.0.1 Node/browser architecture. No Java, Node.js, Electron, webview, external browser, local HTTP server or loopback URL is required. The application connects directly to the Blue Iris web server over HTTP(S).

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

Python and Pillow are bundled; no separate runtime installation is needed. Packages are unsigned and not notarized, so operating-system security warnings may appear. Verify the SHA-256 hashes in SHA256SUMS.txt. Linux requires compatible glibc (Ubuntu 22.04 build baseline), a desktop environment and, for AppImage, FUSE support; use the tar.gz if FUSE is unavailable. Portable packages still store preferences in the usual per-user configuration directory, not beside the executable. Uninstalling the Windows app preserves those preferences.

For development, install Python 3.11+ with Tk support, then:

    python -m pip install -r requirements.txt
    python viewer.py

On Linux, install your distribution's Python Tk package if missing (e.g. python3-tk on Ubuntu, python3-tkinter on Fedora/RHEL). On Windows use the Python installer with Tcl/Tk support. The included scripts are source launchers.

In Settings, enter your actual Blue Iris web server address (e.g. http://192.168.1.10:81/), username and password. Choose Connect / Reconnect. HTTPS and standard certificate validation are supported; provide a private CA PEM file if necessary. Redirects and ambient HTTP proxies are disabled. Remember credentials is enabled by default. After a successful connection, the password is saved in Windows Credential Manager, macOS Keychain, or Linux Secret Service (not settings.json). Subsequent launches connect automatically when a matching saved credential is available. Leave the password blank on reconnect to reuse it for the exact same server and username. To forget it and disable automatic login, uncheck Remember credentials and Connect / Reconnect. If the credential store is unavailable, manual sign-in remains available; no plaintext fallback is used. Linux requires an unlocked Secret Service provider (e.g. GNOME Keyring or a compatible KWallet service). Prefer HTTPS or a trusted LAN.

## Features

- Direct Blue Iris challenge login, camera discovery and automatic authentication recovery.
- JPEG polling or multipart MJPEG; resolution and quality controls for JPEG.
- Native multi-camera wall, click-to-enlarge, automatic/manual grid, server-provided layout, fill mode, camera visibility.
- Dark grayscale desktop controls and Windows 11 title bar, single camera header with right-aligned feed status.
- Full screen, borderless window, remembered window geometry and preferences.
- Optional globally bounded compressed RAM replay; live, seek, pause/resume, and keyboard stepping.
- Day/night red filters, scheduled image brightness, heartbeat, stalled-feed labels and frame counts.
- O Settings, F full screen, L live, Space pause/resume, Left/Right replay, Escape return from focus/fullscreen/borderless.

Replay is disabled by default. When enabled, defaults are 128 MiB and five minutes; oldest frames are evicted first. History is not a total memory limit. Up to 64 cameras, 8 MiB per compressed frame, 32 million source pixels and 1920x1080 display rendering per tile. MJPEG consumes incoming bandwidth continuously and requires Content-Length multipart parts. Hidden camera streams stop on the next frame or timeout; focus slows other feeds. Connection and capture changes require reconnect. No recording is written to disk.

Settings are saved in the OS user configuration directory, excluding passwords. History and active credentials are cleared on disconnect; remembered credentials remain in the OS credential store until disabled or replaced. Disconnect does not auto-reconnect during the same session; worker network calls may take up to their socket timeout to finish. The viewer does not listen on any local port.

## Test and build

    python -m unittest discover -s tests -v
    python -m pip install -r requirements-build.txt
    python -m PyInstaller --noconfirm --clean --windowed --onedir --name BlueIrisViewer --collect-submodules keyring.backends --copy-metadata keyring viewer.py

Build separately on each target OS. GitHub Actions runs the tests and builds all packages. A push to main or a matching version tag automatically publishes a new GitHub Release only after all four build jobs succeed; published versions are never overwritten. To release a new version, update VERSION in viewer.py and add a corresponding changelog section headed `## vX.Y.Z`, then commit to main (or push the matching tag). The release job creates a tag at the tested commit if it does not already exist. A workflow-dispatch run can retry a failed build. Pull requests do not publish.

To build the Windows installer locally, install Inno Setup 6, build the PyInstaller onedir bundle, copy LICENSE, README.md and THIRD_PARTY_NOTICES.md into dist/BlueIrisViewer, then run ISCC.exe /DAppVersion=0.0.4 packaging/windows.iss. The installer appears in release-assets.

The desktop interface is not yet validated against a real Blue Iris server or benchmarked against Java. Native GUI interaction, high camera count performance, installer installation/uninstallation, and macOS/Linux compatibility require acceptance testing.

## Historical versions and gaps

The first implementation is designated **v0.0.1** (its original package metadata said 0.1.0). Its Node/browser source remains in Git history. The historical upstream feature audit in docs/FEATURE_AUDIT.md describes that original implementation, not verified parity for this version.

Current gaps include disk replay, physical monitor brightness, libjpeg-turbo switch, drag-anywhere window movement, and error-log export. Audio, PTZ, H.264/H.265 and recorded-clip browsing are not implemented. The desktop rewrite does not claim full upstream feature parity. See CHANGELOG.md and docs/VALIDATION.md.

MIT; independent third-party viewer. Original upstream audit: https://github.com/bp2008/blueirisviewer. See THIRD_PARTY_NOTICES.md.
