# AlphaScope

Offline Rust microscope viewer by Alpha Workroom. Build from this directory with stable Rust (edition 2024, tested with Rust 1.99 on Windows).

```sh
cargo check --locked --workspace
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo run --locked -p alphascope
```

With FFmpeg available, run the automated suite including encode/decode verification. To test the specific 05e3:f12b USB camera separately, close other viewers and run cargo test -p scope-capture --test device -- --ignored --nocapture. This checks for a frame without writing it to disk.

```sh
cargo test --locked --workspace -- --include-ignored --skip usb_camera
cargo build --locked --release -p alphascope
```

See [packaging](README.md) for runtime dependencies. No server, account or network is used. Windows uses native MediaCapture for USB video devices. FFmpeg is required for recording, DirectShow fallback, macOS and Linux video inputs.

## Operation

AlphaScope checks for device changes every four seconds during preview. A saved camera takes priority, then recognised microscope names and external USB names. If only an integrated camera is present, select it manually. Refresh retries access. If Windows reports 0x80070005, open Camera privacy settings and check desktop camera access. On disconnect the preview clears and recording finalises.

Freeze holds the displayed frame for inspection and still capture. Resume to record. Grid and Crosshair are viewing aids only. With Ruler selected, drag across the image to measure source pixels. The measurement follows rotation, mirroring and digital zoom. For an estimated distance in millimetres, open Inspect and draw across a reference of known length at the same working distance. Set its length and choose Calibrate from length. Recalibrate whenever the physical optics, focus, distance or specimen plane change. Calibration is temporary. The FPS figure counts newly displayed input frames per second. Digital zoom always works on a received image.

## Capture, Adjust, Inspect and Gallery

Capture offers single frames or bursts of 3, 5 or 10 shots. The timer delays the first frame. Each subsequent shot waits for the previous write to finish and then for a fresh frame after 350 ms. Cancel with Escape or the shutter button. Frozen previews always save one frame.

On Windows a stalled native stream can try DirectShow once, using FFmpeg and the driver's default input. Each attempt has a six-second no-frame limit. Compatibility output is scaled to the displayed dimensions and may have padding. Switch back to native mode for device controls. Access denied (0x80070005) requires camera permission and is not retried through another backend.

Adjust changes brightness, contrast, exposure gain and white balance in software for both preview and new exports. Exposure gain cannot recover clipped highlights. When available, the separate driver controls adjust the camera itself. Reset adjustments restores neutral processing.

Inspect offers a pixel or calibrated scale bar. For angles click three points, placing the vertex second. For area click a simple, non-crossing outline, then click its first point or Close shape. Right-click removes a point or reopens the outline. Length uses a drag gesture. Square millimetres require a calibrated length. Measure on a flat subject, at the calibration distance, with square pixels and unchanged optics. Grid, crosshair, ruler, scale bar and colour readout are preview overlays and are excluded from exports. Pin current frame to compare it with the live feed using a split view.

Gallery displays up to 24 recent AlphaScope photos and video posters from the chosen folder. Select a thumbnail for a larger preview. Open original launches the system viewer or player. FFmpeg is needed for video thumbnails.

## Camera controls

The name matcher recognises Dino-Lite, Dino-Eye, Andonstar, Celestron, Jiusion, AmScope, ToupTek, Hayear and Plugable labels as discovery hints. The 05e3:f12b ID identifies a generic USB camera interface. All devices, including 05e3:f12b, use the same driver capability checks. Windows also checks the newer ZoomControl interface if the legacy zoom control is missing. These labels do not certify a model or grant hardware features.

Windows queries the active driver's zoom, focus, exposure, brightness, contrast and white balance controls. Only readable supported ranges with a positive step qualify. Where available turn off Auto before manual adjustment. The camera may implement zoom digitally. Linux uses optional v4l2-ctl for active writable controls. macOS and legacy DirectShow are preview-only for these controls. Proprietary vendor functions are not included.

The UI uses the AlphaDocs palette, widget metrics and system font preferences (Arial, Arimo, Liberation Sans, bundled Noto Sans).

Drag the top bar to move the window. Double-click its empty space to maximise or restore. Tab toggles the inspector while keeping Snap and Record available. Press F11 or double-click the live preview for fullscreen. Move the pointer to reveal the floating controls and press Escape to return. The recording timer remains visible while recording. Scroll to zoom and drag to pan. Fit resets pan and zoom. Mirror applies before clockwise rotation. Zoom is a display factor relative to fit, not calibrated optical magnification. Exports preserve the original camera orientation and full input dimensions.

Capture has a 2, 5 or 10 second shutter timer. Press Snap again or Escape to cancel. Frozen frames save immediately. Adjust shows camera controls, a sampled brightness histogram and a relative focus score for comparing the same area under constant lighting. The score can also rise with noise or changes in detail. Inspect includes a 3× pointer magnifier. Space saves a still. R toggles silent recording. Stop before changing camera or mode. Wait for the saved filename message before unplugging storage. The default destination is Pictures/AlphaScope. The language selector switches inspector labels between English and French. Status messages and the licence remain English.

Settings are written on exit to settings.json using directories::ProjectDirs (com, Alpha Workroom, AlphaScope). Look under %APPDATA%/Alpha Workroom/AlphaScope/config on Windows, ~/Library/Application Support/com.Alpha-Workroom.AlphaScope on macOS or $XDG_CONFIG_HOME/alphascope (normally ~/.config/alphascope) on Linux. Edit the shortcuts array while closed using egui Key names in snap, record, zoom in, zoom out, reset order. Defaults are ["Space","R","Plus","Minus","Num0"].

## Design

* crates/core owns persisted preferences, collision-safe file creation, transforms, recording transitions and the bounded latest-frame ring.
* crates/capture implements the Camera interface with Windows MediaCapture, FFmpeg DirectShow, AVFoundation and V4L2 inputs, image encoders and an FFmpeg writer. DirectShow mode choices use listed min/max endpoints rounded to whole fps. Other platforms and unrecognised lists offer common requests. Drivers can reject them. Auto delegates pixel format to FFmpeg.
* crates/ui uses eframe/egui with wgpu. This keeps the same Rust widget family as AlphaDocs while using one persistent video texture and a textured GPU quad. Panning, rotation, scaling and mirroring only change vertices. A 16 ms repaint request targets smooth interaction. Actual throughput depends on the driver, camera, display and encoder.

Windows reads BGRA software bitmaps and converts them to RGBA. FFmpeg inputs copy decoded RGBA into CPU memory. Arc shares each frame between preview and export. There is a CPU copy into egui and a GPU upload per presented frame. There is no native zero-copy decoder interop. Preview discards stale frames. Video uses a separate three-slot queue sampled at the requested constant rate. Missing frames repeat and sustained encoder overload may shorten recordings. JPG and PNG use a single background still job. AVI uses MJPEG and MP4 uses MPEG-4 Part 2.

## Release checks

Test unplug/reconnect, denied access, busy camera, high DPI, both themes, fullscreen exit, read-only folders and playback duration on each target. Check device frame rate and latency with the actual microscope. The Windows development build is unsigned. The licence is adapted from AlphaDocs v1.1. The Alpha Workroom artwork and Noto Sans files come from the local AlphaDocs project. See LICENSE and assets/FONT-LICENSE.txt.


