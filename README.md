<img src="assets/alphascope-256.png" width="76" alt="">

# AlphaScope

**A desktop workbench for USB microscopes, built by Alpha Workroom.**

Bring a hallmark into focus, check the spacing between solder joints or trace the outline of a butterfly scale. AlphaScope keeps the live image, measuring tools and recent captures in one window. Everything stays on your computer. No account or internet connection required.

[Download for Windows x64](https://github.com/AlphaWorkroom/AlphaScope/releases/download/v1.0.0/AlphaScope-1.0.0-x64.msi) · [Releases](https://github.com/AlphaWorkroom/AlphaScope/releases) · [User and developer guide](packaging/guide.md)

![AlphaScope’s Capture panel beside a frozen micrograph of vitamin C crystals](assets/crystal.png)

## From first look to measurement

**Frame the detail.** Choose your camera and resolution, then scroll to zoom and drag to pan. Mirror or rotate the view to match the specimen. Press F11 to go fullscreen or Tab to tuck away the inspector.

**Hold the image steady.** Freeze a frame before you move the specimen. Adjust brightness, contrast, exposure gain and white balance. On Windows, compatible drivers also expose hardware controls such as focus and remote zoom. Digital zoom works independently.

**Measure what you see.** Place a reference of known length in the same plane as the specimen. Draw along it, enter its length in Inspect and calibrate. Measure distance, angle or polygon area with a scale bar, grid or crosshair for guidance. Recalibrate whenever the optics or working distance change.

![Butterfly wing detail with the inspection tools open](assets/wing.png)

**Keep a record.** Press Space for a JPG or PNG, use a delay to let vibrations settle, or shoot a burst. Press R to record AVI or MP4. Browse recent photos and video thumbnails in Gallery without leaving the app.

## Releases

### [AlphaScope 1.0.0](https://github.com/AlphaWorkroom/AlphaScope/releases/tag/v1.0.0)

The first release includes a per-user **Windows x64 installer**. Run the unsigned MSI, open AlphaScope from Start and select your USB camera. To remove it, use Windows Settings → Apps → Installed apps.

Windows uses native camera capture. Install [FFmpeg](https://ffmpeg.org/download.html) for recording and DirectShow compatibility. Add it to PATH or set ALPHASCOPE_FFMPEG to the full executable path and restart AlphaScope. If the camera stays unavailable, close other camera apps and allow desktop camera access under Windows Privacy & security → Camera.

macOS and Linux require FFmpeg for camera input. Both are source builds and have yet to be verified on hardware. See the [platform build notes](packaging/README.md) and [Rust workspace and test instructions](packaging/guide.md).

## Credits and licence

The screenshots show illustrative stills rendered in AlphaScope, cropped and scaled for the preview. They are not bundled camera feeds.

[Ascorbic acid crystals](https://commons.wikimedia.org/wiki/File:Kwas_askorbinowy.jpg) by Marek Miś, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). [Butterfly wing at 100×](https://commons.wikimedia.org/wiki/File:Microscopic_image_of_butterfly_wing_structure_at_100X.jpg) by WemWeb, [CC0](https://creativecommons.org/publicdomain/zero/1.0/).

© 2026 Alpha Workroom · [AlphaScope Free Use & Non-Monetisation Licence](LICENSE) · [Font licence](assets/FONT-LICENSE.txt)
