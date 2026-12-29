<p align="center"><img src="assets/logo.png" width="128" alt="Logo von Engine Room: ein Manometer aus Messing"></p>
<h1 align="center">Engine Room</h1>
<p align="center">Der Maschinenraum deines PCs, live auf dem zweiten Bildschirm.<br>Windows-Programm in Rust. <a href="README.md">English</a></p>

![Engine Room im dunklen Farbprofil Graphit](docs/dark.png)

Engine Room macht aus einem übrigen Monitor oder einem alten Tablet als Bildschirm eine Schaltzentrale für deinen PC. Du siehst, was der Rechner gerade macht, und hast die wichtigsten Bedienelemente mit einem Klick zur Hand.

## Was es zeigt

- **Hardware:** Auslastung je CPU-Kern, Arbeitsspeicher, Grafikkarte, Laufwerke, Akkus
- **Netzwerk:** Empfang und Versand live, Ping und die drei Apps mit dem meisten Verkehr
- **Medien und Chat:** Spotify steuern, Discord stummschalten, Lautstärke und Audiogeräte
- **Spiele:** laufendes Spiel, Launcher, Spielebibliothek und ein Spielmodus, der seltener misst
- **Alltag:** Wetter mit Vier-Tage-Vorschau, Zwischenablage, Schnellzugriffe auf Apps und Webseiten
- **Claude-Limits:** 5-Stunden- und Wochenlimit deines Claude-Abos
- **SideBrows und SideBot:** eingebauter Browser und KI-Assistent mit deinem eigenen API-Schlüssel

## So passt du es an

- Karten verschiebst du mit der Maus oder dem Finger. Per Rechtsklick fügst du sie hinzu oder entfernst sie.
- Es gibt 11 Farbprofile, hell und dunkel, dazu eigene Farben und ein eigenes Hintergrundbild.
- Du kannst einen festen Bildschirm wählen, auf dem Engine Room immer im Vollbild liegt. Fehlt der Bildschirm, versteckt es sich.
- Die Oberfläche gibt es auf Deutsch und Englisch, mit Schriftgrößen von 11 bis 22.

![Engine Room im hellen Glas-Stil](docs/light.png)

## Installieren

Einen fertigen Download gibt es noch nicht, du musst das Programm also selbst bauen. Dafür brauchst du Windows 10 oder 11 und [Rust](https://rustup.rs) ab Version 1.92 mit den MSVC-Werkzeugen.

```powershell
git clone https://github.com/RicardoHipp/engine-room.git
cd engine-room
cargo build --release
```

Das fertige Programm ist `target\release\engine-room.exe`. Es ist eine einzige Datei und braucht keine Installation. Der eingebaute Browser nutzt WebView2, das bei Windows 11 schon dabei ist.

Getestet ist Engine Room bisher nur unter Windows 11 mit einer Grafikkarte von NVIDIA.

## Was zusätzlich möglich ist

| Funktion | Was sie braucht |
|---|---|
| Apps mit dem meisten Verkehr | Eine einmalige Erlaubnis von Windows. Rechtsklick auf die Netzwerkkarte, dort steht, wie es geht. |
| Claude-Limits | [Claude Code](https://code.claude.com/docs), angemeldet mit deinem Abo. Engine Room fragt dort nur `/usage` ab. Das kostet nichts, und deine Anmeldung bleibt unberührt. |
| CPU-Temperatur | Viele PCs melden sie nicht an Windows. Dann fehlt der Wert. |
| Spotify-Playlists | Eine eigene Client-ID aus dem Spotify Developer Dashboard. |
| SideBot | Einen API-Schlüssel für OpenAI, Gemini, Anthropic oder NVIDIA, oder ein lokales Ollama. |

## Datenschutz

Engine Room sammelt keine Daten und hat keinen eigenen Server. Deine Einstellungen bleiben in `%APPDATA%\Engine Room`. Spotify-Anmeldung, API-Schlüssel und Chats sind mit deinem Windows-Konto verschlüsselt.

Ins Internet geht es nur hierfür:

- **Immer:** Suche nach Updates bei GitHub und ein Ping zu Cloudflare
- **Wenn du es einrichtest:** Wetter von Open-Meteo, Symbole deiner Webseiten, Spotify, Cover von Apple iTunes, SideBrows und SideBot
- **Wenn es installiert ist:** Claude Code, für die Kachel mit den Limits

## Startoptionen

| Option | Wirkung |
|---|---|
| `--windowed` | Startet im Fenster und ignoriert den festen Bildschirm |
| `--data-dir ORDNER` | Nimmt einen anderen Ordner für die Einstellungen |
| `--probe` | Gibt einmal alle Messwerte als JSON aus und beendet sich |

## Entwicklung

```powershell
cargo test
cargo clippy --all-targets
```

Die Tests zeichnen auch jede Ansicht mit Beispielwerten nach `target\ansichten`. Die Bilder für diese Seite zeichnet `cargo test readme_pictures -- --ignored` neu. Was schon wie gründlich getestet ist, steht in der [Funktionsliste](docs/FUNKTIONEN.md).

## Dank

Engine Room ist nach dem Vorbild von [Sidekick Monitor](https://github.com/PilzNagel/Sidekick-Monitor) von PilzNagel entstanden. Der Code ist komplett neu in Rust geschrieben; Funktionen, Aufteilung und viele Texte folgen dem Original. Danke, PilzNagel!

Beim Programmieren hat [Claude Code](https://claude.com/claude-code) geholfen.

Engine Room ist ein unabhängiges Projekt. Es steht in keiner Verbindung zu PilzNagel, Anthropic, Spotify, Discord oder anderen hier genannten Firmen. Alle Namen und Logos gehören ihren Eigentümern.

## Lizenz

[MIT](LICENSE)
