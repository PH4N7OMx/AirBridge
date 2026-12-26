# AirBridge Rust

The deployed `../../AirBridge.exe` contains both the Rust tray supervisor and the Rust
AirPlay receiver. The supervisor starts the same executable with `--receiver`. No legacy launcher or
separate receiver engine is required.

AirPlay discovery, pairing, FairPlay setup, stream decryption and media transport use a
locally patched GPL-3.0-or-later copy of rust-airplay 0.3.2 in `crates/rust-airplay`.
Playback, settings, the Windows interface and supervision are Rust code in
`src`. FFmpeg remains a native codec/muxer dependency, and Windows provides the native
window and sound APIs. This is not a claim that every third-party dependency is Rust.

## Run

Run `../../AirBridge.exe` on Windows 10 1809+ or Windows 11 x64. Keep the five codec DLLs
beside that executable. Neither the old `engine` folder nor .NET is required by this build.

Connect the phone and PC to the same local network, then select **AirBridge** under
Control Center → Screen Mirroring. The receiver prefers TCP 7000, automatically chooses
another available port if another app owns it, and advertises
`_airplay._tcp` and `_raop._tcp`. Bonjour is not required.
The same discovery records are refreshed every 30 seconds without interrupting playback.
Logs include actual mDNS announcements, interface changes, errors and name conflicts.

Use the gear in the toolbar for name, resolution, FPS, video processing and HEVC. Changes save
atomically and restart the receiver. **Auto resolution is on by default**: it initially advertises
4096 × 4096. When SETUP identifies a known iPhone or iPad, the next /info
on that connection uses the panel's long side for both limits, so the sender
can rotate. Unknown models keep the initial bound. The sender chooses the actual stream. Disable Auto to use the manual
width/height limits; new manual defaults are 1920 × 1080. Explicit manual limits are
preserved; the legacy automatic 2622 × 2622 default is replaced in the form.
The advertised maximum is capped at 60 FPS, including older profiles.
Auto prefers D3D11VA on the rendering adapter when texture sharing is available
and the current scaling and rotation allow it. GPU requests D3D11VA even when
conversion requires a download. CPU uses software decoding and scaling.
The window itself always uses wgpu.
The sender chooses the actual cadence and may stay at 30 or 60 FPS.
Numeric fields accept digits only, with 1–60 FPS and 320–8192 pixels per dimension.
**F11** toggles fullscreen and **R** rotates the picture. During mirroring,
**P** switches to a borderless, always-on-top Picture in Picture window.
Drag to move, scroll to resize and press **Esc** to restore the previous window.
The receiver also restores the window when the stream ends.

The receiver window is drawn on the GPU (wgpu: DirectX 12 or Vulkan, with the WARP
software adapter as a fallback) by a locally patched copy of rust-glass 0.5.0 in
`crates/rust-glass`, a Liquid Glass style UI framework. The page background is the plain
macOS window color; glass is kept on the controls that float over content: one toolbar
group (View, Settings, More), its menus and the settings sheet. Over video the controls
use clear glass and fade, together with the cursor, after 2.6 s without pointer movement;
moving the pointer or hovering the top edge brings them back. Double-clicking the video
toggles fullscreen. While audio plays, the blurred cover art is the page background.
Text uses privately embedded Geist 1.9 (SIL OFL 1.1, Latin and Cyrillic); no font installation is required. Icons are rust-glass's original vectors;
no Apple fonts or SF Symbols are bundled.
The presentation worker supplies shared GPU surfaces or uploads RGBA pixels on the CPU path.
Theme defaults to Windows app personalization and is polled twice a second. The
System / Light / Dark choice is saved immediately without restarting the receiver.

**Language** is chosen from the Windows display language on first launch; an unsupported
language falls back to English. The saved language overrides subsequent Windows changes.
Settings offer English, Russian, German, French, Spanish, Portuguese, Italian, Polish,
Ukrainian, Turkish and Simplified Chinese (embedded AirBridge Han Sans); changes apply immediately to the receiver, menus and tray.
The UTF-8 catalog is embedded from `locales/ui.tsv`, with complete-catalog tests.
The More menu contains reconnect/network/log/quit actions.

The application icon and version metadata are compiled by `build.rs` using Windows SDK
`rc.exe` (or `RC` override). The ICO is embedded; external image files are not needed
for the portable runtime. Source artwork and license notes are in `../../assets/icons`.
The receiver remembers position, normal size and maximized state. Placement is restored within an available monitor's work area.
Neither fullscreen nor Picture in Picture overwrites the saved normal placement. Layout state is separate
from receiver preferences in `%LOCALAPPDATA%/AirBridge/window-state.ini`.

The tray menu provides focus, reconnect, logs and exit. Closing the receiver normally
also exits the supervisor. A crash or three failed `/info` checks triggers recovery;
after two automatic recoveries per minute, use the tray's manual reconnect action.
The UI remains responsive while the worker checks or stops the receiver. The child is
assigned to a kill-on-close Windows job atomically during creation, preventing orphans.

**••• → Allow on local network…** requests Windows administrator approval to add an
application firewall rule for **local-subnet traffic on Private/Domain profiles**. No
firewall changes are made merely by starting or testing the app. Existing block rules or
administrator policies may still prevent access.

## Local data

- Existing preferences: `%APPDATA%/AirPlay-Windows/settings.ini`; unknown keys are retained.
- New receiver identity: `%LOCALAPPDATA%/AirBridge/rust-identity.key`. Invalid identity files
  are reported instead of silently replaced. Existing identity data is not replaced during release preparation.
- Rotating diagnostics: `../../logs/rust-supervisor.log` and `rust-receiver.log`.
- Legacy C#/C++ applications and backups have been removed from this repository.
- The retained handshake test and its upstream attribution are in `tests/support/`.

## Compatibility and remaining limits

This is a new Rust implementation with the core receiver functionality; it does not
duplicate every advanced option of the previous C++ UI.

- H.264 and HEVC use D3D11VA when available, with software decoding when device creation
  fails. On Windows the window prefers a high-performance DX12 adapter. With
  compatible D3D11VA surfaces the video processor writes to a shared texture on
  that adapter. A shared fence orders writes and sampling without a CPU readback.
  Manual rotation, nearest scaling and unsupported surfaces use CPU conversion.
  The conversion honors the YUV matrix and full/limited range declared by the decoder.
  Compressed frames now use a bounded, ordered queue with asynchronous TCP backpressure.
  A separate presentation worker keeps just the latest decoded image, so slow GPU
  readback/color conversion cannot discard HEVC reference pictures and freeze the stream.
  **View → Standard scaling** uses hardware video scaling on the shared GPU path
  and Lanczos reduction with filtered GPU enlargement on the CPU path. **Unfiltered pixels** uses nearest-neighbor sampling in both
  paths. The old Smooth setting maps to Standard. The worker keeps one source frame
  for resizing and switching filters while the sender is idle.
  **Show statistics** displays the source dimensions, decoded FPS → distinct frames submitted to the UI per second
  and compressed video bitrate. These are receiver counters, not monitor refresh
  rate. PC time is the median interval from local video queue entry to the
  presentation call, excluding capture, network transmission and scanout.
- Audio supports the FairPlay/AES stream path with AAC-ELD and ALAC through FFmpeg and
  Windows output. Resampling allocates for the output rate and internal delay. A 25 ms
  preroll absorbs jitter. Sustained backlog triggers up to 0.5% resampling
  correction, with a 90 ms emergency cap before returning to 25 ms.
  Device hot-unplug may require reconnecting the receiver.
- Legacy ANNOUNCE/UDP control framing is implemented. RSA-wrapped AirPlay 1 audio-key
  decryption is not implemented; a successful legacy setup test is not an audio proof.
- The old recording implementation remains in source for media regression tests only.
- Metadata and bounded PNG/JPEG artwork decoding are supported. Manual rotation affects
  display, not recorded video. Rotation/display scaling are not a device-orientation sensor.
- Direct HLS/video playback and DRM are not advertised or implemented. The app cannot
  display video that the sender does not transmit.
- Test each release on physical devices. Automated fixtures cannot verify live A/V sync,
  Wi-Fi performance or app-specific playback restrictions.

## Build

Install Rust for `x86_64-pc-windows-msvc`, Visual Studio C++ build tools/Windows SDK,
PowerShell 7, Git for Windows, Python 3 and Windows `tar`. On a fresh checkout:

```powershell
pwsh -ExecutionPolicy Bypass -File source/rust/Setup-Dependencies.ps1
pwsh -ExecutionPolicy Bypass -File source/build.ps1
```

`Setup-Dependencies.ps1` builds a project-specific FFmpeg 9.0.2 SDK from pinned
FFmpeg, x264 and zlib source archives. URLs, exact revisions and SHA-256 values are
recorded in `codec-sources.json`; build recipes are `Build-FFmpeg.ps1` and
`build-codecs.sh`. No Gyan full-build DLLs are used in new releases. Microsoft C++
tools and Git Bash are required; the helper downloads checksum-pinned make, NASM
and pkgconf build tools into the ignored `tools` directory. Subsequent setup runs
verify the cached SDK against its recipe fingerprint and DLL checksums.

libclang 18.1.1 is a build tool installed locally under `tools`; it is not shipped.
`source/build.ps1` runs Cargo with path remapping and places the five codec DLLs beside AirBridge.exe in both `target/release` and the package root.
Version tags trigger `../../.github/workflows/release.yml`, which builds packages
and creates a regular, unpublished release draft using `docs/releases/vX.Y.Z.md`. Add the matching notes before tagging. Local packaging uses
`../../scripts/Prepare-Release.ps1` (PowerShell 7; `-Installer` also needs Inno Setup).
The build remaps profile/workspace paths to neutral locations. Packaging rejects
files containing the current build machine's profile, workspace or hostname.

After setup, run `cargo build --release --locked` in `source/rust` to build
`target/release/AirBridge.exe`. The workspace configuration in `.cargo/config.toml`
provides the SDK and libclang paths. Cargo alone does not copy the codec DLLs. For a standalone build, use `source/build.ps1`. For direct Cargo builds and tests, add the codec DLLs to PATH.

```powershell
$env:PATH = "$PWD/vendor/ffmpeg-airbridge-9.0.2/bin;$env:PATH"
cargo test --workspace --lib --bins --tests --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

## Validation

Run the following automated checks from the package root:

```powershell
py -3 source/rust/test_protocol.py AirBridge.exe
py -3 source/rust/test_resolution.py
py -3 source/rust/test_packaging.py
py -3 source/rust/test_ui.py
pwsh -ExecutionPolicy Bypass -File source/rust/Test-Stability.ps1
```

`test_protocol.py` needs Python `cryptography`, and `test_ui.py` needs Pillow. The latter
opens the receiver on a generated test fixture, checks that the stream is on screen and
that Picture in Picture and window restoration work, capturing only AirBridge's own window with
PrintWindow; QA images are saved only under the ignored `tools/ui-qa`. Runtime logs and
preferences are isolated in a temporary profile. The pages without a stream (landing,
settings, menus, audio) are rendered offscreen for review with
`AIRBRIDGE_QA_DIR=<folder> cargo test render_pages -- --ignored`, which writes raw RGBA
images. The lifecycle script intentionally kills and suspends its own test receiver;
close AirBridge and stop any phone stream before running it.

## Dependency provenance

- rust-airplay 0.3.2: https://github.com/rust-airplay/rust-airplay — GPL-3.0-or-later;
  source, license and upstream notices included in `crates/rust-airplay`.
- ffmpeg-next 9.0.0: https://github.com/zmwangx/rust-ffmpeg — WTFPL wrapper.
- FFmpeg 9.0.2: source-built shared GPLv3 configuration; exact FFmpeg/x264/zlib
  inputs and checksums are in `codec-sources.json`. Matching source archives and
  recipes accompany release assets.
- CPAL 0.17.3: https://github.com/RustAudio/cpal — Apache-2.0.
- Tokio: https://github.com/tokio-rs/tokio — MIT.
- windows and windows-sys: https://github.com/microsoft/windows-rs — MIT OR Apache-2.0.
- rust-glass 0.5.0: https://github.com/MasterKPG/rust-glass — MIT OR Apache-2.0;
  source and licenses included in `crates/rust-glass`, with local fixes (function keys,
  AltGr text input, image updates in place, window class name, task bar icon,
  software adapter fallback, external GPU images and presentation timing).
- wgpu, winit, cosmic-text, AccessKit (through rust-glass): MIT OR Apache-2.0.
- Geist 1.9.2: https://github.com/vercel/geist-font — SIL OFL 1.1.

Full resolved crate versions and registry checksums are in `Cargo.lock`.
See `../../THIRD_PARTY_NOTICES_RUST.md` and the retained `tests/support/UPSTREAM_NOTICES.md`.
