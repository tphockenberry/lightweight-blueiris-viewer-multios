# Changelog

## v0.0.2 — native desktop preview
- Replace Node.js/browser/loopback service with a direct Python/Tk desktop client and Pillow image decoding.
- Port Blue Iris challenge authentication, camera discovery, JPEG/MJPEG, camera wall, focus, layouts, RAM replay, night filters, and feed health.
- Add native fullscreen, borderless mode, geometry persistence, OS-native launchers, and standalone build automation for Windows, macOS, and Linux.
- Store settings without passwords; enforce certificate verification, bounded responses and replay.
- New implementation needs real-server, native GUI, platform packaging, and resource-use acceptance testing.

## v0.0.1 — initial implementation (historical)
- Node.js service with browser camera wall, local loopback access, challenge authentication, JPEG/MJPEG, replay, filters, and layouts.
- Original repository package metadata used 0.1.0; this changelog designates that existing implementation v0.0.1.
