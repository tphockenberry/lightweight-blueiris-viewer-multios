# v0.2.1 H.264 preview validation

The corrected v0.2.0 CI build succeeded. v0.2.1 adds tests for hardware-only FFmpeg arguments, bounded dimensions and raw RGB frame handling. Existing platform builds, lint, tests, installers and benchmarks remain unchanged. CI without a GPU cannot verify hardware decoding. Test with FFmpeg and a real Blue Iris server on Windows D3D11VA, Apple Silicon/Intel VideoToolbox and Linux VA-API:

- Confirm JPEG/MJPEG remain unchanged without FFmpeg; enable h264 per global/server/camera override and check real hardware surfaces produce H264 HW frames.
- Confirm TLS/private CA/session handling and rejection of redirects; verify decoder arguments and logs contain no credentials or server URLs.
- Try unavailable FFmpeg/driver, H.265 source, server outage, 403/session renewal, interrupted stream and a fifth H.264 camera; verify explicit JPEG fallback and retry.
- Check hidden cameras, reconnect, manual disconnect, minimized mode, two windows, zoom/rotation, replay memory cap and no persistent decoder subprocesses after exit.
- Compare CPU (including decoder processes), GPU decode activity, memory and bandwidth against JPEG/MJPEG; raw RGB replay retains less history. Hardware decode performance is not established by CI.
- Verify FFmpeg installed separately, platform packaging, all existing tests and configuration migration. This is not a stable acceptance claim.

## Previous validation

# v0.2.0 preview validation

This is a development preview, not full specification acceptance. The v0.1.2 release is the last verified successful build baseline. CI compiles/tests/packages all four existing targets and runs the existing JPEG benchmark. The change adds tests for namespace isolation, alert deduplication, security authorization, mock read-only camera discovery, overnight scheduling, zoom bounds and file rotation. No local Rust toolchain or live Blue Iris instance was available.

Before stable deployment:
1. Test migration of v0.1.2 settings, backup failure, old vault reuse, profile identity isolation, settings import and no secret serialization.
2. Test several real servers, identical camera short names, one inaccessible server, independent disconnect/reconnect, server-level limits, mixed layouts, both monitor windows, shared replay and all performance override combinations.
3. Verify camlist metadata and alertlist schema on each supported Blue Iris version. Check permission denial, missing values, thumbnail retrieval, deduplication, startup/reconnection suppression, cooldown, quiet hours and native notifications.
4. Test PTZ only on a safe compatible camera: account permission absent/false, read-only on/off, profile opt-in, camera capability, discrete step/stop/preset, queued-command expiry and reconnect. Continuous motor movement is not shipped in this preview.
5. Test focus precedence, schedules including midnight/DST, camera cycling, manual overrides, transformations and health metrics.
6. Test log rotation and clearing, check logs and diagnostic files for secrets, and measure CPU/RAM/GPU/network across 4/8/16/32 cameras.
7. Verify installer upgrade and all distribution icons and platform desktop features.

Outstanding scope: full structured AI classification and confidence, richer notification actions/sounds/thumbnails, full per-camera alert filtering, independent layout cycling/schedules by window, health graphs/individual dropped frame statistics, comprehensive secret-redaction/integration tests, complete log level coverage, and a repository-pinned Cargo.lock. The current log records only fixed operational status messages. No performance claim is made.

## Previous validation

# v0.1.2 validation

Check two-monitor camera partitioning, independent focus, fullscreen, window positioning and close/return behavior, including minimize and replay. Check camera order/preset round trips and import/export, with legacy settings, malformed files and embedded password fields. Confirm no exported password or session, and that imports do not silently enable automatic login or Windows startup. Test Windows tray restoration, installer/executable icon, Mac Dock/Finder icon and Linux AppImage/desktop icon. Run the synthetic JPEG benchmark on each target and compare against real camera frames; CI results are not live camera measurements. Compare GPU texture upload cadence and memory against v0.1.1, including high DPI and window resizing. No live-server or desktop acceptance tests have been run locally.

## Previous validation

# v0.1.1 validation

Automated checks: Rust unit tests, clippy and release build on four platform targets. Shared dependency lock artifact is generated per workflow; no locally generated lock was available. Validate on Windows 11 with real cameras:
- Exercise Legacy/Eco/Balanced/Performance/Custom; compare FPS, CPU, RAM, network and decode metrics under identical 4/8/16/32-camera workloads; measure idle and minimized behavior with replay on/off.
- Rapid focus, hide, replay seek, return live, reconnect, and disconnect; verify no stale frame is painted.
- Simulate Blue Iris restart, server unavailability, authentication expiry, bad JPEG and sleep/resume. Check manual disconnect halts retries.
- Verify remembered credentials, vault unavailable, rapid reconnect, and opt-out/forget; a running OS credential operation cannot be cancelled.
- Exercise dark UI, context menus, spacing, controls auto-hide, fullscreen, always-on-top and Windows startup registration; test OpenGL fallback explicitly with --glow.
- Check diagnostic export contains no secret, URL, username or session token; metrics are aggregate payload/texture counters, not wire bandwidth or actual GPU utilization.
- Install/upgrade/uninstall on Windows and launch macOS/Linux packages. Verify existing settings remain intact.

No local Cargo toolchain or real Blue Iris server was available. Native scaled JPEG decoding, comprehensive monitor placement validation, live GPU utilization, persistent rotating logs and full benchmark suite remain follow-up work.

## Prior validation

# v0.1.0 validation

Rust migration: `cargo test --all-targets` and release compilation run on all four CI targets. Real-server acceptance is separate. Compare v0.0.4 and v0.1.0 using the same 4/8/16/32 cameras, resolution, JPEG/MJPEG mode, replay budget and interval; record CPU, resident memory, GPU memory/utilization, frame cadence, startup time and installed size. Verify TLS/private CA, session recovery, cancellation on hide/disconnect, focus, replay, geometry, dark headers, shortcuts, filters, saved credentials and Python-version upgrades. Verify Windows installer removes old `_internal` runtime without deleting user preferences. Check real vault migration separately on every OS; re-enter passwords if the earlier credential namespace is inaccessible. No local Rust compilation, live Blue Iris tests or benchmark were performed during initial migration.

## Previous validation

# v0.0.4 validation

Verify dark Windows 11 title bars, settings controls, single camera headers, focus, full screen and readable feed statuses. Test a successful remembered connection, restart without entering credentials, a different server/user, incorrect password, disable remembering, unavailable/locked credential store, and upgrade from v0.0.3. Confirm settings.json contains no password. The credential tests use a mocked OS backend; actual vault and GUI behavior require manual validation.

## v0.0.3 packaging validation

Packaging-only update: verify the release workflow succeeds, all six packages and SHA256SUMS.txt appear on the tagged release, and reruns do not overwrite it. On a clean Windows 11 machine, install as a standard user, launch from Start, upgrade, and uninstall; verify preferences are preserved and no Python or browser is needed. Test both macOS DMGs and Linux AppImage/portable archive on their target architectures. Unsigned packages may display OS warnings. These manual checks have not yet been performed.

The native rewrite has automated core unit tests and a three-OS build workflow. The workflow must complete successfully before its artifacts are considered built. Test results from the previous Node.js implementation do not validate this rewrite.

Acceptance checklist:
1. Launch the packaged program without Python, Java, Node.js or a browser installed.
2. Confirm no local listening socket is created; enter the actual Blue Iris address.
3. Test anonymous and authenticated camera discovery, wrong credentials, TLS validation, and expired sessions.
4. Test JPEG and MJPEG with a real Blue Iris server, multiple cameras, focus, hide/show, layout, interrupted feeds, and recovery.
5. Test replay timing, seek/pause/live, memory eviction, night settings, persistence and window controls.
6. Compare CPU, memory, bandwidth and frame cadence against the upstream Java viewer on the same hardware.
7. Repeat on Windows 11, macOS and Linux. Record OS version, Blue Iris version and results.

No live Blue Iris server or interactive cross-platform desktop has been used to validate this change.
