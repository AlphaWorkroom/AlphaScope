# Native builds

Build on each target with a stable Rust host toolchain and cargo build --locked --release. Include LICENSE, assets/FONT-LICENSE.txt and notices for the exact dependency builds you distribute. FFmpeg is an external program. Install a build with the target input device, rawvideo, scale, MJPEG and MPEG-4 Part 2 support. Set ALPHASCOPE_FFMPEG to its absolute path, put it beside the executable, or put it on PATH, in that priority order. Separate distribution avoids silently bundling a differently licensed FFmpeg build. Review its build configuration and redistribution terms before including it.

## Windows

Install Visual Studio Build Tools with Desktop development with C++ and Windows SDK. Use the x86_64-pc-windows-msvc host. From the workspace root run py -3.10 packaging/windows.py with Python 3.10 and msilib to build the per-user MSI. Refresh packaging/ThirdParty.txt if dependencies change. Allow desktop camera access in Windows Privacy & security > Camera. Native Windows MediaCapture uses video-only access. Close other camera apps if the device is busy. The DirectShow path handles legacy enumeration and compatibility capture after a stalled native stream. Include the FFmpeg PNG encoder for video thumbnails. Run ffmpeg -hide_banner -list_devices true -f dshow -i dummy to check device names. This listing exits with an error by design.

## macOS

Install Xcode Command Line Tools. Build natively for aarch64-apple-darwin or x86_64-apple-darwin. For a universal app build both targets and combine executables with lipo -create. From the workspace root stage a native app as follows.

```sh
mkdir -p AlphaScope.app/Contents/{MacOS,Resources}
cp target/release/alphascope AlphaScope.app/Contents/MacOS/
cp packaging/Info.plist AlphaScope.app/Contents/
cp LICENSE assets/FONT-LICENSE.txt AlphaScope.app/Contents/Resources/
```

Finder does not normally inherit your shell PATH. Supply a compatible signed ffmpeg helper in Contents/MacOS for Finder launches. Sign nested helpers and their libraries first, then codesign the app with your Developer ID, hardened runtime and packaging/camera.entitlements. Notarise and staple before distribution. The supplied configuration targets direct distribution outside App Sandbox. Grant camera access in Privacy & Security for the requesting app or helper. Verify the privacy prompt on a clean Mac before shipping.

## Linux

On Debian-like systems install build-essential, pkg-config, libwayland-dev, libxkbcommon-dev, libx11-dev, libxcb1-dev, libvulkan1, a Vulkan driver, ffmpeg, v4l-utils for hardware settings and xdg-desktop-portal with a desktop backend. Use a desktop session with Wayland or X11. Stage target/release/alphascope in /usr/bin and packaging/alphascope.desktop in /usr/share/applications within your package root. Put notices in /usr/share/doc/alphascope. Declare FFmpeg and runtime libraries as package dependencies.

Check /dev/video* permissions and use v4l2-ctl --list-formats-ext -d /dev/video0 to inspect a node. Prefer desktop logind seat access. Where needed an administrator can add a rule in /etc/udev/rules.d/70-alphascope.rules using the device's actual vendor and product IDs in place of VVVV and PPPP.

```
SUBSYSTEM=="video4linux", ATTRS{idVendor}=="VVVV", ATTRS{idProduct}=="PPPP", TAG+="uaccess"
```

Reload udev rules and reconnect. Avoid world-writable permissions. Select the capture node, as some cameras expose metadata nodes too.


