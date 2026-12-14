# Windows Stats

**English** · [Türkçe](README.tr.md)

A lightweight, privacy-friendly system monitor that lives in the Windows 10 / 11 taskbar.
Inspired by [Stats](https://github.com/exelban/stats) for macOS and built on
[winstats](https://github.com/mgvs/winstats) by Oleksandr Zhabotynskyi (MIT).

<p align="center"><img src="docs/images/windows-stats.png" width="600" alt="Windows Stats in the taskbar: the CPU detail panel as a small analog device above the strip, where Tuş walks beside live CPU, RAM, network and disk widgets on LCD glass"></p>

- **A strip inside the taskbar**: CPU (a bar per core, P-core / E-core split, history chart), GPU,
  RAM, disk, network, battery and temperature widgets, and ring gauges for CPU, RAM and GPU. When Windows does not allow embedding, the
  strip floats over the taskbar in the same place.
- **A look of its own**: the strip, the panels, Settings and the notification cards look like a
  small analog device: dark LCD glass with dot digits, physical keys and LEDs, in light and dark
  themes. The LCD glows in the accent colour (orange by default).
- **Tuş** (optional): a little mascot on the strip that walks faster as the CPU works harder,
  naps when the computer is idle, overheats with the CPU temperature alarm and loses its signal
  when the internet goes. Click it for the CPU panel. Settings > Widgets.
- **Click a widget for a detail panel**: history charts, top processes (also the programs using the GPU, with their video memory), cores and clocks, memory
  modules, physical disks (SSD/HDD, temperature), drives, network adapters (Wi-Fi network, IP, MAC,
  link speed), battery, sensors.
- **Settings window** (right click > Settings…): widgets and their order, colours, theme
  (system / dark / light), text and chart sizes, chart style (dots or area), update interval (0.5 / 1 / 2 / 5 s), position,
  start with Windows, threshold notifications, sensors, privacy.
- **Bluetooth accessory batteries**: the Battery panel lists connected Bluetooth devices whose
  battery level Windows reports; pin up to two to the strip in Settings > Widgets. No vendor
  software or USB receivers. See [scope and limits](docs/accessory-batteries.md).
- **Notifications**, e.g. "warn when CPU usage stays above 90% for 60 seconds". Values
  the device cannot measure never raise a notification. A CPU or memory warning names the
  program using the most, and the card's button opens the matching panel, where it can be ended. Optional
  rules warn when one program has been using the microphone or the camera for longer than you set,
  when one program's memory keeps growing for hours (a slow leak that ends in a crawling PC), and
  when a local drive is almost full (cloud drives such as Google Drive are left out). After an
  update with something new, a card says so once.
- **Unexpected restarts**: after Windows restarted without shutting down cleanly (a blue screen,
  a power loss, a freeze), a card says when it happened, the stop code of a blue screen and how
  often it happened in the last 30 days; its button opens Windows Reliability Monitor. The CPU panel
  keeps the record. Read from Windows' own event log, on by default, off in Settings > Notifications.
- **The last 24 hours**: once a minute the averages of CPU, memory, GPU, network and disk (and the
  highest temperatures) go into a CSV file per day next to the settings, kept for 7 days; the panels
  switch between now and the last 24 hours, with the peak and its time. Settings > Privacy switches it off and opens the folder.
- **Internet outages**: the network panel shows whether the internet is reachable now and the
  outages of today and the last week, from Windows' own connectivity check (Windows Stats sends
  nothing for it); an optional rule warns when the internet has been gone for longer than you set.
- **Local AI sessions** (optional, asked the first time): while a model runs in Ollama, llama.cpp,
  KoboldCpp or LocalAI, Windows Stats notes the highest CPU, GPU, video memory, memory and
  temperatures, shows a summary when it ends and keeps the sessions in Settings > AI.
- **For AI apps (MCP):** LM Studio, Claude Desktop, VS Code and other MCP clients can read this
  computer's load and the AI sessions read-only, also with local models. See
  [docs/mcp.md](docs/mcp.md).
- **Interface in 32 languages**: English and Turkish, the 27 languages inherited from winstats,
  and Korean, Indonesian and Vietnamese. The Windows display language is picked automatically.
  Except for English and Turkish, the translations are machine-made and not yet reviewed by native
  speakers; corrections are welcome.

## Try Windows Stats

**[Download the latest Windows x64 release](https://github.com/husodrn46/windows-stats/releases/latest)** · [Installation steps](#install) · [Türkçe kurulum](README.tr.md#kurulum)

Unzip the release and run `WindowsStats.exe` to try it without installing, or use `Kur.cmd` to install for your account. The executable is unsigned; see [known limitations](#faq-and-known-limitations) before downloading.

## Screenshots

Real captures of the application's own canvas from an isolated Windows test instance, with the
Turkish interface and dark theme. Process names, IP/MAC addresses, adapter details and drive labels
are redacted in the detail panels; the covered areas are marked `[gizlendi]` (hidden).

**Taskbar strip**

![Windows Stats strip on LCD glass: Tuş, then CPU, memory, network and disk activity with dot charts](docs/images/strip.png)

With **Chart style: Area** (Settings > Appearance) the history charts are filled lines instead of dots:

![The same strip with the history charts drawn as filled lines](docs/images/strip-area.png)

| CPU | Memory |
|---|---|
| ![CPU detail panel, process names redacted](docs/images/popup-cpu.png) | ![Memory detail panel, process names redacted](docs/images/popup-mem.png) |
| **Network** | **Disk** |
| ![Network detail panel, addresses and adapter details redacted](docs/images/popup-net.png) | ![Disk detail panel, process names and drive labels redacted](docs/images/popup-disk.png) |

**General settings**

![General settings in Turkish](docs/images/settings-0.png)

<details>
<summary>More settings pages</summary>

**Appearance**

![Appearance settings](docs/images/settings-1.png)

**Widgets**

![Widget settings](docs/images/settings-2.png)

**Sensors**

![Sensor settings with advanced sensors disabled](docs/images/settings-3.png)

**Notifications**

![Notification settings: the microphone, camera, memory growth, disk space and internet outage rules](docs/images/settings-4.png)

**AI**

![AI settings: local AI sessions not asked yet, and the MCP setup](docs/images/settings-5.png)

**Privacy**

![Privacy settings: latency measurement and the update check, both off](docs/images/settings-6.png)

**About**

![About Windows Stats](docs/images/settings-7.png)

</details>

The sensor detail panel is not pictured: this test instance reported no temperature readings, so
its sensor widget was not visible. The sensor settings page above shows the available configuration.
See the [capture guide](docs/screenshots.md) to reproduce these images.

## Install

### WinGet

```powershell
winget install --id husodrn46.WindowsStats -e --source winget
```

If WinGet cannot find the package, run `winget source update` and try again.
The WinGet catalog can lag behind [GitHub Releases](https://github.com/husodrn46/windows-stats/releases/latest).

### Manual installation

No administrator rights needed; installs for your user account only.

1. Download `WindowsStats-<version>-x64.zip` from
   [Releases](https://github.com/husodrn46/windows-stats/releases) and unzip it.
2. Double-click `Kur.cmd` ("install"). The program is copied to
   `%LOCALAPPDATA%\Programs\Windows Stats`, added to the Start menu and, if you like, started with
   Windows.
3. **Uninstall:** Settings > Apps > Windows Stats > Uninstall. The taskbar is left as it was; you
   are asked whether to delete your settings as well.

You can also just run `WindowsStats.exe` without installing.

> The executable is not code-signed. Some antivirus products flag new unsigned programs by
> heuristics; the source is here, and you can build it yourself (see Build).

## Usage

- **Left click:** the widget's detail panel. **Right click:** quick settings menu (*Settings…* at
  the top).
- **Drag and drop:** reorder the widgets on the strip.
- **Double click:** Task Manager.
- On Windows 11 the strip never covers the task list buttons: if the chosen side has no room it
  moves to the other side, and if that is not enough either, the trailing widgets are hidden until
  there is space again.

## Sensors

| Value | Source | Admin rights / driver |
|---|---|---|
| Disk temperature, SSD/HDD | Windows storage queries | Not needed |
| GPU temperature, fan | Display driver (what Task Manager shows) | Not needed (dedicated GPUs) |
| GPU clock, voltage, extra values | LibreHardwareMonitor helper | Not needed |
| CPU temperature, power, fans, motherboard voltages | LibreHardwareMonitor + PawnIO driver | **Requires elevation, not available in this unsigned release** |

Advanced sensors are off by default (**Settings > Sensors**). When switched on, a separate process,
`sensors\WindowsStats.Sensors.exe`, runs as the current user (about 80–100 MB of memory).
Windows Stats **never installs a driver**. **Administrator launch is intentionally disabled:**
this unsigned, per-user installation stores the helper in a user-writable directory, so elevating
it would allow a modified helper to run with administrator privileges. PawnIO-only readings such
as CPU temperatures may therefore be unavailable, even if you separately install PawnIO from its
[official site](https://pawnio.eu). Unsupported readings show **"Not available on this device"**.

## Privacy and security

- **No** telemetry or analytics. No network ports, no internet connection needed.
- **Updates are optional.** Settings > About > Check for updates asks GitHub for the latest release
  only when you click. On its first start Windows Stats asks once whether it may check by itself
  (at most once a day); change the answer any time in Settings > Privacy. A check is one HTTPS
  request to api.github.com: GitHub sees your IP address and the Windows Stats version, nothing
  else is sent. Installing an update downloads the release archive from GitHub, requires the size
  and SHA-256 digest GitHub reports for it, unpacks it inside the installation folder and swaps
  it in without administrator rights (nothing runs from the temporary folder); if the new version
  does not start, the previous files go back and the running one stays. Releases are
  unsigned, so this is as trustworthy as downloading the archive yourself from the releases page.
- In addition to optional update checks and downloads, the network panel offers optional latency
  measurement. It is off by default. While the network panel is open, it sends ICMP echo requests only to the address you
  choose. Hostnames may require a DNS lookup. It never falls back to TCP or probes adapter DNS
  servers or gateways; if ICMP is blocked, latency is unavailable.
- **Microphone and camera warnings are off by default.** When switched on, Windows Stats looks, every
  few seconds, at which programs have a recording stream open on a microphone (Windows' audio
  sessions) and at the usage records Windows keeps for its own privacy page (which program uses the
  camera, since when). It never listens: no sound or image is read, recorded, stored or sent.
- **Local AI sessions are optional too.** The first time a model runs, Windows Stats asks whether
  to follow such sessions; Settings > AI changes the answer. To notice a model it looks at the
  names of running programs every three seconds, on this computer only. To show the model's name
  it asks the runtime at its own local address (`127.0.0.1`, e.g. Ollama's port 11434); nothing
  leaves the computer. Sessions are kept in `ai-sessions.jsonl` next to the settings and can be
  deleted in Settings > AI.
- **MCP** runs only when an AI app starts `WindowsStats.exe --mcp`; it talks through pipes, opens
  no port and is read-only. Names of running programs are given only by its `top_processes` tool:
  with a cloud model, the AI app sends them to that service.
- Never asks for administrator rights (`asInvoker`); uses only per-user keys (`HKCU`).
- Measuring runs on its own thread, so the window embedded in the taskbar never waits for it and
  cannot make Explorer hang. When Explorer restarts, the strip reattaches by itself.
- Settings live in `%APPDATA%\WindowsStats\config.toml`, the log in `WindowsStats.log`.

## Performance

Measured over five minutes on an Intel Core 7 240H (16 logical cores): **0.05% of the machine's
CPU** (0.8% of one core) and about **16 MB** of private memory. CPU load matches Task Manager within
2 points and RAM within 0.1 points (`scripts\compare-taskmgr.ps1`). Details: [REPORT.md](REPORT.md).

Animations (on by default) redraw the strip a few times after each update while the values glide.
Measured side by side for 90 seconds on the same machine (0.1.6): 1.5% of one core with animations,
0.7% without (0.09% and 0.04% of the machine). Turn them off in Settings → Appearance; they also stay
off while animation effects are off in Windows.

Tuş (off by default) redraws only its own corner, up to 14 times a second while it walks, and
stops while the strip is hidden or a game is in full screen. Measured for 60 seconds with and
without it (0.3.0): about 3–4 ms of CPU time per second more (0.02% of the machine) and the same
memory.

## Build

A project-local toolchain that needs no administrator rights (`.toolchain`, not in git):

- Rust 1.99, `x86_64-pc-windows-gnu`: `rustup-init.exe -y --no-modify-path --default-host x86_64-pc-windows-gnu`
  with `RUSTUP_HOME` / `CARGO_HOME` pointing to `.toolchain\rustup` and `.toolchain\cargo`.
- [llvm-mingw](https://github.com/mstorsjo/llvm-mingw): only for `windres` (icon and manifest),
  unpacked to `.toolchain\llvm-mingw`.
- .NET SDK 8+ (only for the optional sensor helper).

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Test
```

Output: `target\release\WindowsStats.exe` and `dist\WindowsStats-<version>-x64.zip` (app, sensor
helper, licences, `Kur.cmd`).

## Command line

```
WindowsStats.exe                   start
WindowsStats.exe --settings        open the settings window
WindowsStats.exe --install         install for this user (--quiet: no questions)
WindowsStats.exe --uninstall       uninstall (--quiet: no questions, settings kept)
WindowsStats.exe --quit            close the running app cleanly
WindowsStats.exe --dump 10 1000    print 10 samples as JSON lines
WindowsStats.exe --taskbar-items   list the taskbar's items (diagnostics)
WindowsStats.exe --check-update    ask GitHub for a newer release
WindowsStats.exe --mcp             read-only MCP server for AI apps (docs/mcp.md)
WindowsStats.exe --version
```

## Tests

Automated Windows builds, unit tests, CLI CPU/memory smoke checks and the optional sensor-helper build run on GitHub Actions. See [CI scope and limitations](docs/ci.md). They do not replace taskbar and physical-hardware testing.


```powershell
cargo test --release                                                   # unit tests
powershell -ExecutionPolicy Bypass -File scripts\compare-taskmgr.ps1   # compare with Windows' own counters
```

`tools\uitest` is a screen-capture and mouse helper for UI tests (not part of the release).

## FAQ and known limitations

**Why do SmartScreen or antivirus products warn about the download?** The executable is currently unsigned. SmartScreen can warn about an unrecognized publisher, and antivirus heuristics may flag a new release. Download only from this repository's Releases page; if flagged, submit the specific file to the vendor for review. Do not disable protection or assume every detection is a false positive.

**Why is CPU temperature unavailable?** Advanced CPU sensors require the optional LibreHardwareMonitor helper and the separately installed PawnIO driver. Enable the helper in Settings > Sensors; administrator mode is disabled in this unsigned release. Windows Stats never installs a driver automatically. Hardware support varies; unavailable values remain unavailable.

**Can I show the strip on every monitor?** The strip currently appears only on the primary monitor's taskbar. Multi-monitor strips are not supported yet.

**Why does the strip float or hide some widgets?** When Windows refuses taskbar embedding, it floats in the same area. On Windows 11 it may move sides or hide trailing widgets to avoid covering task buttons. It hides over a full-screen application.

**Where do I report a problem?** Open an issue with the Windows version/build, application version and steps to reproduce. Review `%APPDATA%\WindowsStats\WindowsStats.log` and remove private information before attaching it.

## Code signing policy

Releases are currently unsigned. See our [code signing policy and privacy policy](CODE_SIGNING.md) for the intended approval process; signing is not yet enabled.

## Acknowledgements

Windows Stats stands on the work of others. Thank you:

- **[Oleksandr Zhabotynskyi](https://github.com/mgvs)** for **[winstats](https://github.com/mgvs/winstats)**
  (MIT). Windows Stats is a fork of it: the taskbar embedding, the collectors, the panels, the
  context menu and the translations all started there.
- **[Serhiy Mytrovtsiy](https://github.com/exelban)** for **[Stats](https://github.com/exelban/stats)**
  (MIT). Its clean menu-bar widgets and panels are the model for this project's look and behaviour
  (no code from it is used).
- **The [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor)
  contributors** (MPL-2.0) for the library behind the optional sensor helper, and
  **[Blacktempel](https://github.com/Blacktempel)** for DiskInfoToolkit, RAMSPDToolkit and
  BlackSharp.
- **[namazso](https://github.com/namazso)** for **[PawnIO](https://pawnio.eu)** and PawnIO.Modules,
  which make CPU temperatures readable without the old, vulnerable WinRing0 driver.
- **James F. Bellinger** for [HidSharp](https://www.zer7.com/software/hidsharp) (Apache-2.0).
- **Microsoft and the [windows-rs](https://github.com/microsoft/windows-rs) contributors** for the
  Rust bindings to the Windows API, and the **.NET Foundation** for the .NET libraries.
- **The [serde](https://serde.rs) and [toml](https://github.com/toml-rs/toml) maintainers**,
  **[winresource](https://github.com/BenjaminRi/winresource)**, **Martin Storsjö** for
  [llvm-mingw](https://github.com/mstorsjo/llvm-mingw), and **the Rust project**.

## Licence

MIT. Details and the third-party components used: [LICENSE](LICENSE),
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), `licenses\`.
