# Native Rust architecture

- config.rs: prior JSON preferences, migration/defaults, validated URLs and atomic writes.
- credentials.rs: OS keyring access with matching server/user credential payloads and Windows legacy-target attempt.
- blueiris.rs: direct HTTPS, MD5 challenge protocol (required by Blue Iris), discovery and bounded JPEG/MJPEG parsing.
- engine.rs: Tokio tasks, shared camera state, cancellation, reconnect backoff and view-sensitive capture.
- replay.rs: compressed global FIFO with byte/time limits; no live substitution for missing history.
- decoder.rs: fixed native worker pool, bounded queues, per-camera outstanding job and decoded-resolution caps.
- app.rs: egui dark UI, GPU textures and tint, settings, replay and layout.
- main.rs: native wgpu application entry.

Network I/O and JPEG decoding are off the UI thread; only texture upload/painting occurs in the GUI. Replay retains compressed Bytes. Queues cap outstanding decode buffers. GPU tint is an approximation of the prior CPU brightness/red filter and should be compared visually. JPEG decoding currently uses image's JPEG backend, not an explicit libjpeg-turbo comparison. Cargo.lock must be generated and committed once a Cargo environment is available; the workflow resolves it before the locked release build. No performance claim without benchmarks.
