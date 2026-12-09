# Upstream feature and license audit

Audit date: 2026-12-09. Source: `bp2008/blueirisviewer`, default branch `master`, commit `3b63389a6147a223771810496b8c8dd6ff97338a`. A shallow clone was read locally. The destination initially contained only a short README. This is a new implementation, not a Java-to-JavaScript mechanical port.

Paths below are relative to `BlueIrisViewer/src/org/brian/blueirisviewer/` unless otherwise noted. “Implemented” describes source behavior; it does **not** assert real Blue Iris or cross-platform verification. See VALIDATION.md for actual evidence.

| Upstream capability and source evidence | Replacement | Difference / verification boundary |
|---|---|---|
| URL, username/password setup (`ui/ServerSetupWnd.java`, `BIVSettings.java`) | Implemented | URL validation, reverse-proxy prefix support. Password held only in process memory; no saved encrypted password. Mock integration tested. |
| Anonymous camlist, MD5 login challenge, session cookie, reauthentication (`images/Images.java`, `util/HttpHelper.java`) | Implemented | Matches `MD5(username:session:password)` JSON login. Certificate validation retained, redirects rejected. Anonymous/authenticated/expiry fixtures tested; actual server unverified. |
| First group camera order and `rects` coordinates (`images/Images.java`) | Implemented | Preserves first group order, grid fallback on invalid rectangles. Without groups, shows all listed cameras rather than upstream's first-camera fallback. Normalization tested. |
| Concurrent live high-resolution JPEG wall (`images/Images.java`) | Implemented, constrained | Independent acquisition loop per camera, bounded responses and retries. Display decode/canvas capped at 1920 wide / 1920×1080. Upstream may render higher-resolution textures. Synthetic browser tested. |
| Optional MJPEG stream (`ui/PerformanceWnd.java`, `images/Images.java`) | Implemented, constrained | Content-Length multipart parser; display/caching interval drops excess frames without throttling stream bandwidth. Five-minute connection rotation, 15-second idle read timeout. Fragmentation and acquisition tested. |
| Refresh delay and focus acceleration / background slowdown (`images/Images.java`) | Partial | Configurable 50–60000 ms; non-focused feeds add 1000 ms. Focus keeps configured delay, unlike upstream's no-delay focus mode. UI approximately 10 Hz maximum. |
| Five resolution modes and JPEG quality override (`ui/WhatIsResolutionModeWnd.java`, `images/Images.java`) | Implemented, approximate | Efficiency = tile; balanced = double tile capped by wall; high = double tile/focus; maximum = double wall; default omits width. Layout-derived requests tested. Display cap and replay focus behavior differ. |
| Automatic grid and X/Y override (`ui/CameraLayoutWnd.java`) | Implemented | Minimum rows expand to include all cameras; no clipping from an undersized override. |
| Preserve aspect, stretch, Blue Iris layout (`ui/CameraLayoutWnd.java`, `images/Images.java`) | Implemented | Server layout aspect fitted to wall; if any visible rectangle missing, uses grid. Synthetic wall observed; every layout variation not visually tested. |
| Hide/show cameras (`ui/CameraLayoutWnd.java`) | Implemented | Hidden cameras stop downloads. Existing history remains until age/size eviction; latest frame released. Browser preference persistence. |
| Click to enlarge camera (`BlueIrisViewer.java`) | Implemented | Click/keyboard accessible tile. Synthetic browser focus observed. |
| Instant replay while live acquisition continues (`instantreplay/*`, `ui/InstantReplayWnd.java`) | Implemented with different storage | Global compressed RAM FIFO, time and byte bounds, synchronized delayed/pause playback. Upstream disk cache supports up to 1440 minutes; replacement supports up to 60 minutes subject to RAM budget. Synthetic pause observed; eviction tested. |
| Replay drag seek and return live (`instantreplay/InstantReplayManager.java`) | Implemented | Explicit slider and Live button instead of hover-activated overlay; pause and one-second keyboard stepping added. No frame-perfect synchronization implied. |
| Replay cache size estimate (`ui/InstantReplayWnd.java`) | Partial | Shows actual retained MiB and exposes a hard history byte budget. No forecast from current image rate. |
| Night schedule, day/night filters (`util/NightModeManager.java`, `images/PixelManipulator.java`) | Implemented | Local-time overnight schedule; exact red/maximum/mean channel operations on resized canvas pixels. Schedule and filter unit tests; red filter visually observed. Equal start/end disables scheduled night mode. |
| Physical monitor brightness (`util/ScreenBrightness.java`, Windows executable asset) | Not implemented | Image brightness only. No native executable copied or launched. |
| Freeze animation and stalled-image warning (`FreezeDetector.java`, `ui/FreezeDetectionWnd.java`) | Partial | Interface heartbeat and per-camera last-frame age warning. No customizable animation type/speed/size/opacity. Identical JPEG content is not considered a stalled transport. |
| Window title, borderless, drag-anywhere, exact geometry restore (`ui/WindowOptionsWnd.java`, desktop window helper) | Partial | Title and browser full screen implemented; browser controls window movement/geometry. No arbitrary borderless native window or geometry persistence. |
| Modal option windows (`ui/WindowOptionsWnd.java`, `ui/UI.java`) | Partial | Single modal HTML settings dialog, not configurable modal/nonmodal windows. |
| O/Escape options, exit (`BlueIrisViewer.java`, `ui/MainOptionsWnd.java`) | Partial | O opens settings; Escape closes dialog or focus; terminal Ctrl+C exits service. Closing the browser does not stop capture. |
| Settings serialization (`BIVSettings.java`, desktop `XStreamSerializer.java`) | Partial | Browser local storage for non-secret preferences, no legacy XML import. |
| Error logging and bandwidth diagnostics (`util/Logger.java`, `util/Utilities.java`, `ui/AboutWnd.java`) | Partial | Safe per-feed errors, API frame/byte counters, replay MiB display. No disk error log or GUI bandwidth graph. |
| Optional Windows libjpeg-turbo (`images/Images.java`, `ui/PerformanceWnd.java`) | Replaced | Browser JPEG decoder; no user-selectable native decoder. Performance advantage unmeasured. |
| Android module; nonworking HTML/GWT module (repository structure and README) | Out of requested desktop scope | Browser layout is responsive, but mobile support is not claimed. |

## Features not identified upstream

No implemented PTZ, camera audio, recorded-clip search/playback, server recording control, hardware video decoding selection, or H.264/H.265 player was found in the audited UI and acquisition code. These are not claimed as replacement features. Rotation fields exist in the imaging engine, initialized to zero; no exposed camera-rotation control was found in the audited settings UI.

## License findings

The root upstream LICENSE is MIT, copyright 2017 bp2008. The complete upstream MIT notice is retained in THIRD_PARTY_NOTICES.md. Protocol and display behavior informed this implementation; the project contains no copied Java runtime or upstream binary assets. The upstream About UI separately identifies libGDX, XStream, json-simple, and libjpeg-turbo-related notices. Those dependencies are not included in this distribution. Node.js and the user's browser are separately installed and carry their own licenses. Any future runtime bundling must include the relevant runtime notices.

## Architecture tradeoff

The small service plus existing browser avoids Java and a second bundled browser engine. Its cost is a browser process/tab, localhost HTTP transfers, browser lifecycle limitations, and lack of native desktop integrations. There is no claim that it uses less total RAM or CPU than the Java app until both are benchmarked under the same workload.
