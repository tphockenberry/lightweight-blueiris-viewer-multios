# Changelog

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
