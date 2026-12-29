<p align="center"><img src="assets/logo.png" width="128" alt="Logo von Engine Room: ein Manometer aus Messing"></p>
<h1 align="center">Engine Room</h1>
<p align="center">Der Maschinenraum deines PCs, live auf dem zweiten Bildschirm.<br>Windows-Programm in Rust. <a href="README.md">English</a></p>

![Engine Room im dunklen Farbprofil Graphit](docs/dark.png)

> [!IMPORTANT]
> **Engine Room baut auf [Sidekick Monitor](https://github.com/PilzNagel/Sidekick-Monitor) von PilzNagel auf.**
> Die Idee, die Aufteilung, die meisten Funktionen und viele Texte stammen von dort. Engine Room ist eine eigenständige Neufassung in Rust, kein offizieller Nachfolger. Wenn dir das Programm gefällt, schau dir bitte auch das Original an und unterstütze es.

## Was ist anders als bei Sidekick Monitor?

Verglichen mit Sidekick Monitor 1.0.11.

**Technik**
- Komplett neu in Rust geschrieben, ohne Electron und ohne PowerShell im Hintergrund
- Eine einzige exe, ohne Installation
- Weniger Speicherbedarf: etwa 100 MB statt 270 MB, auf einem PC gemessen
- Messwerte alle 2 Sekunden statt alle 15, einstellbar ab 1 Sekunde
- Im Spielmodus höchstens alle 5 Sekunden statt alle 30
- Einstellungen als lesbare Datei. Spotify-Anmeldung, API-Schlüssel und Chats bleiben verschlüsselt.

**Neue Kacheln und Anzeigen**
- Die drei Apps mit dem meisten Netzwerkverkehr
- Claude-Limits für 5 Stunden und Woche
- Die Apps mit der höchsten CPU-Last, sobald du die CPU-Karte breit machst
- Akkus verbundener Bluetooth-Geräte, etwa Maus oder Kopfhörer
- CPU-Kerne füllen die Kachel, auch bei sehr vielen Kernen
- Die Balken für CPU, Arbeitsspeicher und Grafik gleiten sanft zum neuen Wert, abschaltbar per Rechtsklick
- Andere Ansicht beim ersten Start: CPU und Zwischenablage breit, die System-Karte ausgeblendet

**Bedienung**
- Karten direkt mit der Maus oder dem Finger verschieben, ohne vorher einen Modus einzuschalten
- Verschobene Karten bleiben liegen, auch wenn daneben eine Lücke ist
- Karten per Rechtsklick hinzufügen, entfernen und breiter machen
- Bildschirm frei wählbar: Engine Room öffnet sich immer dort im Vollbild und versteckt sich, solange er fehlt. Das Original startet als Fenster auf dem Nebenbildschirm.
- Das Vollbild bleibt stehen, wenn du mit Win+D den Desktop anzeigst
- Layoutprofile merken sich auch die Größe der Karten
- Ein Klick auf den Ort in der Wetterkarte öffnet gleich die passende Einstellung
- Die Fußzeile lässt sich ausblenden
- Das Menü sitzt oben links neben den Bereichen
- „Darstellung“ ist eine normale Seite in den Einstellungen
- Alle 11 Farbprofile stehen schon beim Einrichten zur Wahl
- Links, die ein neues Fenster öffnen wollen, gehen in SideBrows als Tab auf

**Behoben**
- Die Netzwerkrate stimmt auch bei Adaptern mit Komma im Namen, etwa „Ethernet 2,5GBit“
- Das laufende Spiel bleibt erkannt, auch wenn du zwischendurch das Dashboard antippst
- Die Spotify-Anmeldung antwortet auf dem Port, den die Anleitung nennt, statt auf einem zufälligen
- Mit einem virtuellen Bildschirm wie spacedesk erscheint die Grafikkarte nur einmal

**Privatsphäre**
- Kopierte Passwörter, die ein Passwortmanager als vertraulich markiert, erscheinen nicht in der Zwischenablage-Kachel

**Was fehlt**
- Kein Installer mit Startmenü-Eintrag
- Keine Vorlesetexte für Bildschirmleser

Jede Funktion einzeln, auch was noch nicht vollständig getestet ist, steht in der [Funktionsliste](docs/FUNKTIONEN.md).

Engine Room macht aus einem übrigen Monitor oder einem alten Tablet als Bildschirm eine Schaltzentrale für deinen PC. Du siehst, was der Rechner gerade macht, und hast die wichtigsten Bedienelemente mit einem Klick zur Hand.

## Was es zeigt

- **Hardware:** Auslastung je CPU-Kern, die Apps mit der höchsten CPU-Last, Arbeitsspeicher, Grafikkarte, Laufwerke, Akkus
- **Netzwerk:** Empfang und Versand live, Ping und die drei Apps mit dem meisten Verkehr
- **Medien und Chat:** Spotify steuern, Discord stummschalten, Lautstärke und Audiogeräte
- **Spiele:** laufendes Spiel, Launcher, Spielebibliothek und ein Spielmodus, der seltener misst
- **Alltag:** Wetter mit Vier-Tage-Vorschau, Zwischenablage, Schnellzugriffe auf Apps und Webseiten
- **Claude-Limits:** 5-Stunden- und Wochenlimit deines Claude-Abos
- **SideBrows und SideBot:** eingebauter Browser und KI-Assistent mit deinem eigenen API-Schlüssel

## So passt du es an

- Karten verschiebst du mit der Maus oder dem Finger. Per Rechtsklick fügst du sie hinzu, entfernst sie oder machst sie breiter.
- Es gibt 11 Farbprofile, hell und dunkel, dazu eigene Farben und ein eigenes Hintergrundbild.
- Du kannst einen festen Bildschirm wählen, auf dem Engine Room immer im Vollbild liegt. Fehlt der Bildschirm, versteckt es sich.
- Die Oberfläche gibt es auf Deutsch und Englisch, mit Schriftgrößen von 11 bis 22.

![Engine Room im hellen Glas-Stil](docs/light.png)

## Installieren

1. Lade `engine-room.exe` von der [neuesten Version](https://github.com/RicardoHipp/engine-room/releases/latest) herunter.
2. Leg sie in einen Ordner deiner Wahl und starte sie. Installieren musst du nichts.

Die Datei ist nicht signiert, deshalb warnt Windows beim ersten Start vielleicht mit SmartScreen. Gebaut wird sie von [GitHub Actions](.github/workflows/build.yml) direkt aus diesem Quellcode.

Du brauchst Windows 10 oder 11 mit 64 Bit. Der eingebaute Browser nutzt WebView2, das bei Windows 11 schon dabei ist.

Getestet ist Engine Room bisher nur unter Windows 11 mit einer Grafikkarte von NVIDIA.

### Selbst bauen

Dafür brauchst du [Rust](https://rustup.rs) ab Version 1.92 mit den MSVC-Werkzeugen.

```powershell
git clone https://github.com/RicardoHipp/engine-room.git
cd engine-room
cargo build --release
```

Das fertige Programm ist `target\release\engine-room.exe`.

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
