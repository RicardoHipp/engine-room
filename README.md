<p align="center"><img src="assets/logo.png" width="128" alt="Engine Room logo: a brass pressure gauge"></p>
<h1 align="center">Engine Room</h1>
<p align="center">A live PC dashboard for your second screen.<br>Native Windows app written in Rust. <a href="README.de.md">Deutsch</a></p>

![Engine Room in the dark graphite theme](docs/dark.png)

> [!IMPORTANT]
> **Engine Room is based on [Sidekick Monitor](https://github.com/PilzNagel/Sidekick-Monitor) by PilzNagel.**
> The idea, the layout, most of the features and many of the texts come from there. Engine Room is an independent rewrite in Rust, not an official successor. If you like it, please take a look at the original too and support it.

## What is different from Sidekick Monitor?

Compared with Sidekick Monitor 1.0.11.

**Technology**
- Rewritten from scratch in Rust, without Electron and without PowerShell in the background
- A single exe, no installation
- Uses less memory: about 100 MB instead of 270 MB, measured on one PC
- New readings every 2 seconds instead of every 15, adjustable down to 1 second
- In game mode at most every 5 seconds instead of every 30
- Settings are a readable file. Spotify sign-in, API keys and chats stay encrypted.

**New cards and readings**
- The three apps using the most network traffic
- Claude limits for 5 hours and the week
- The apps with the highest CPU load, once you make the CPU card wide
- Batteries of connected Bluetooth devices, such as a mouse or headphones
- CPU cores fill the card, even with a very large number of cores
- The bars for CPU, memory and graphics glide smoothly to the new value; right-click to turn this off
- A different view on the first start: CPU and clipboard are wide, the system card is hidden

**Controls**
- Move cards directly with the mouse or a finger, without switching on a mode first
- Moved cards stay where you put them, even next to a gap
- Add, remove and resize cards with a right-click
- Choose any display: Engine Room always opens there in full screen and hides while it is missing. The original starts as a window on the secondary display.
- Full screen stays in place when you show the desktop with Win+D
- Layout profiles also remember the size of the cards
- Clicking the location in the weather card opens the matching setting
- The footer can be hidden
- The menu sits at the top left, next to the sections
- "Appearance" is a regular page in the settings
- All 11 color themes are offered during setup
- Links that want to open a new window open as a tab in SideBrows

**Fixed**
- The network rate is also correct for adapters with a comma in their name, such as "Ethernet 2,5GBit"
- The running game stays detected even if you tap the dashboard in between
- The Spotify sign-in answers on the port named in the instructions instead of a random one
- With a virtual display such as spacedesk, the graphics card is listed only once

**Privacy**
- Copied passwords that a password manager marks as confidential do not appear in the clipboard card

**What is missing**
- No installer with a Start menu entry
- No labels for screen readers

The [feature list](docs/FUNKTIONEN.md) (in German) covers every feature, including what has not been fully tested yet.

Engine Room turns a spare monitor, or an old tablet used as a display, into a control panel for your PC. It shows what the machine is doing and puts the controls you use most one click away.

## What it shows

- **Hardware:** CPU load per core, the apps with the highest CPU load, memory, graphics card, drives, batteries
- **Network:** live download and upload, ping, and the three apps using the most traffic
- **Media and chat:** Spotify controls, Discord mute and deafen, volume and audio devices
- **Gaming:** running game, launchers, game library, and a game mode that measures less often
- **Everyday:** weather with a four-day forecast, clipboard history, app and web shortcuts
- **Claude limits:** 5-hour and weekly usage of your Claude subscription
- **SideBrows and SideBot:** a built-in browser and an AI assistant that uses your own API key

## Make it yours

- Drag cards with the mouse or a finger. Right-click to add, remove or widen them.
- Pick from 11 color themes in light or dark, or set your own colors and background image.
- Choose one display and Engine Room always opens there in full screen. It hides while that display is missing.
- The interface is available in English and German, with font sizes from 11 to 22.

![Engine Room in the light glass theme](docs/light.png)

## Install

1. Download `engine-room.exe` from the [latest release](https://github.com/RicardoHipp/engine-room/releases/latest).
2. Put it in a folder of your choice and start it. There is nothing to install.

The file is not code-signed, so Windows may show a SmartScreen warning on the first start. It is built by [GitHub Actions](.github/workflows/build.yml) directly from this source code.

You need 64-bit Windows 10 or 11. The built-in browser uses the WebView2 runtime, which Windows 11 already includes.

Engine Room has only been tested on Windows 11 with an NVIDIA graphics card.

### Build it yourself

This needs [Rust](https://rustup.rs) 1.92 or newer with the MSVC toolchain.

```powershell
git clone https://github.com/RicardoHipp/engine-room.git
cd engine-room
cargo build --release
```

The finished program is `target\release\engine-room.exe`.

## Optional features

| Feature | What it needs |
|---|---|
| Top network apps | A one-time Windows permission. Right-click the network card and follow the steps. |
| Claude limits | [Claude Code](https://code.claude.com/docs), signed in with your subscription. Engine Room only asks it for `/usage`, which costs nothing, and never touches your sign-in. |
| CPU temperature | Many PCs do not report it to Windows. The value is missing there. |
| Spotify playlists | Your own client ID from the Spotify Developer Dashboard. |
| SideBot | An API key for OpenAI, Gemini, Anthropic or NVIDIA, or a local Ollama. |

## Privacy

Engine Room has no telemetry and no server of its own. Your settings stay in `%APPDATA%\Engine Room`. The Spotify sign-in, API keys and chats are encrypted with your Windows account.

It goes online for these things only:

- **Always:** update checks on GitHub and a ping to Cloudflare
- **If you set them up:** weather from Open-Meteo, icons of your web shortcuts, Spotify, cover art from Apple iTunes, SideBrows and SideBot
- **If it is installed:** Claude Code, for the limits card

## Command line

| Option | Effect |
|---|---|
| `--windowed` | Starts in a window and ignores the chosen display |
| `--data-dir FOLDER` | Uses another settings folder |
| `--probe` | Prints one set of readings as JSON and exits |

## Development

```powershell
cargo test
cargo clippy --all-targets
```

The tests also draw every screen with sample data into `target\ansichten`. To redraw the pictures in this file, run `cargo test readme_pictures -- --ignored`. Code comments and the [feature list](docs/FUNKTIONEN.md) are in German.

## Credits

Engine Room is based on [Sidekick Monitor](https://github.com/PilzNagel/Sidekick-Monitor) by PilzNagel. The code was rewritten from scratch in Rust; the features, the layout and many of the texts follow the original. Thank you, PilzNagel!

It was built with the help of [Claude Code](https://claude.com/claude-code).

Engine Room is an independent project. It is not affiliated with or endorsed by PilzNagel, Anthropic, Spotify, Discord or any other company named here. All names and logos belong to their owners.

## License

[MIT](LICENSE)
