<p align="center">
  <img src="assets/icons/AirBridge.png" width="100" height="100" alt="AirBridge">
</p>

<h1 align="center">AirBridge — AirPlay Receiver for Windows</h1>

<p align="center">
  Mirror your iPhone or iPad screen and audio to a Windows PC over Wi-Fi.<br>
  Free and open source. No app to install on your phone.
</p>

<p align="center">
  <strong><a href="https://github.com/PH4N7OMx/AirBridge/releases">Download for Windows</a></strong>
  &nbsp; · &nbsp; <a href="docs/releases/v0.2.0.md">What’s new in v0.2.0</a>
  &nbsp; · &nbsp; <a href="#troubleshooting">Troubleshooting</a>
</p>

<p align="center">
  <img src="docs/images/airbridge-light.png" width="49%" alt="AirBridge waiting for an iPhone or iPad to start Screen Mirroring">
  <img src="docs/images/settings-dark.png" width="49%" alt="AirBridge dark mode with automatic resolution, 60 FPS and GPU or CPU video processing">
</p>

## How to mirror an iPhone or iPad to Windows

1. On **Windows 11 or Windows 10 (1809 or later), x64**, run the [installer or portable version](https://github.com/PH4N7OMx/AirBridge/releases). For the ZIP, extract the entire folder and open `AirBridge.exe`.
2. Connect both devices to the same local network. Your PC can use Ethernet.
3. Open **Control Center → Screen Mirroring → AirBridge** on your iPhone or iPad.

To disconnect, open **Screen Mirroring** again and tap **Stop Mirroring**.

## Watch in a window or fullscreen

Press **P** to keep a floating video above your other windows. Drag the picture to move it, scroll to resize it, and press **Esc** to return. The window follows the video’s proportions when you rotate your phone.

| Control | Action |
| --- | --- |
| **P** | Toggle Picture in Picture |
| **F11** or double-click | Toggle fullscreen in the main window |
| **R** | Rotate the picture clockwise |
| **View → Show statistics** | See resolution, frame rate, bitrate and local processing time |

## Video quality and performance

Leave **Automatic resolution** on to match the display of a recognized iPhone or iPad. AirBridge accepts H.264 and HEVC video and advertises up to **60 FPS**. The device chooses the actual resolution and frame rate.

**Video processing → Auto** uses hardware decoding when the GPU can pass frames directly to the renderer. You can also choose **GPU** or **CPU**. For pixel art, try **View → Unfiltered pixels**. For text and video, keep **Standard scaling**.

## Troubleshooting

<details>
<summary><strong>AirBridge doesn’t appear in Screen Mirroring</strong></summary>

Check for guest Wi-Fi, device isolation or a VPN. On a trusted private network, choose **••• → Allow on local network…**, approve the Windows prompt and reopen Screen Mirroring.
</details>

<details>
<summary><strong>Video stutters or audio falls behind</strong></summary>

Try a lower frame rate or turn off automatic resolution and set a smaller size. Select **Save and reconnect**. If the problem persists, try CPU processing or turn off HEVC.
</details>

<details>
<summary><strong>The screen is black but audio plays</strong></summary>

Start mirroring from Control Center. Some apps block capture of protected video. AirBridge does not support DRM playback or direct HLS streaming.
</details>

[Report a problem](https://github.com/PH4N7OMx/AirBridge/issues) · [Build from source](source/rust/README.md) · [Contributing](CONTRIBUTING.md) · [GPL-3.0-or-later](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES_RUST.md)
