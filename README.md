<p align="center"><img src="assets/logo.png" width="128" alt="Engine Room logo: a brass pressure gauge"></p>
<h1 align="center">Engine Room</h1>
<p align="center">A live PC dashboard for your second screen.<br>Native Windows app written in Rust. <a href="README.de.md">Deutsch</a></p>

![Engine Room in the dark graphite theme](docs/dark.png)

Engine Room turns a spare monitor, or an old tablet used as a display, into a control panel for your PC. It shows what the machine is doing and puts the controls you use most one click away.

## What it shows

- **Hardware:** CPU load per core, memory, graphics card, drives, batteries
- **Network:** live download and upload, ping, and the three apps using the most traffic
- **Media and chat:** Spotify controls, Discord mute and deafen, volume and audio devices
- **Gaming:** running game, launchers, game library, and a game mode that measures less often
- **Everyday:** weather with a four-day forecast, clipboard history, app and web shortcuts
- **Claude limits:** 5-hour and weekly usage of your Claude subscription
- **SideBrows and SideBot:** a built-in browser and an AI assistant that uses your own API key

## Make it yours

- Drag cards with the mouse or a finger. Right-click to add or remove them.
- Pick from 11 color themes in light or dark, or set your own colors and background image.
- Choose one display and Engine Room always opens there in full screen. It hides while that display is missing.
- The interface is available in English and German, with font sizes from 11 to 22.

![Engine Room in the light glass theme](docs/light.png)

## Install

There is no download yet, so build it yourself. You need Windows 10 or 11 and [Rust](https://rustup.rs) 1.92 or newer with the MSVC toolchain.

```powershell
git clone https://github.com/RicardoHipp/engine-room.git
cd engine-room
cargo build --release
```

The finished program is `target\release\engine-room.exe`. It is a single file and needs no installer. The built-in browser uses the WebView2 runtime, which Windows 11 already includes.

Engine Room has only been tested on Windows 11 with an NVIDIA graphics card.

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
