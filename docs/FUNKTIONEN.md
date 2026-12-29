# Funktionsliste: Engine Room, verglichen mit Sidekick Monitor 1.0.11

Stand-Spalte: `getestet` oder `gebaut` (noch nicht unter echten Bedingungen geprüft).

## Fenster und Programm
| Funktion | Stand | Prüfung / Abweichung |
|---|---|---|
| Nur eine Instanz; zweiter Start holt Fenster nach vorn | getestet | im echten Fenster |
| Tray: Anzeigen, „Immer im Vollbild auf“ (Bildschirmwahl), Beenden | gebaut | Anzeigen und Beenden im echten Fenster; Bildschirmwahl im Tray-Menü nicht ausprobiert (dieselbe Wahl in den Einstellungen getestet) |
| Schließen lässt Programm im Tray | getestet | im echten Fenster |
| Zielbildschirm: Vollbild, verstecken wenn weg, zurück 1,5 s nach Wiederkehr | gebaut | auf dem Tablet getestet, Wegfall mit simulierter Windows-Meldung; echtes Abstecken offen |
| Vollbild-Knopf nimmt den fest gewählten Bildschirm, auch wenn das Fenster woanders liegt | getestet | im echten Fenster von zwei anderen Bildschirmen aus gemessen |
| Vollbild bleibt bei „Desktop anzeigen“ (Win+D) stehen; der eigene Minimieren-Knopf wirkt weiter | getestet | Ergänzung; im echten Fenster mehrmals ausgelöst und gemessen |
| Standardfenster auf Nebenbildschirm, min. 720×520 | getestet | im echten Fenster |
| Rahmenlos, eigene Knöpfe Minimieren/Vollbild/Schließen | getestet | Korrektur: auch das Original hat im Fenstermodus einen Rahmen; eigene Knöpfe für Minimieren und Schließen nur im Vollbild |
| Startbild „Dein System. Im Blick.“ | getestet | Bild geprüft |
| Mit Windows starten | getestet | Eintrag in der echten Registry angelegt und entfernt; kein Neustart |
| Desktop-Verknüpfung | getestet | angelegt und entfernt |

## Kopfzeile und Menüs
| Uhr mit Sekunden, Wochentag, Datum | getestet | im echten Fenster |
| Uhrzeitposition (12–75 %) und Zentrieren | getestet | Test und Bild |
| Hamburgermenü / klassische Kopfleiste | getestet | Bild geprüft; Hamburgermenü anders als im Original links neben den Bereichen |
| Menü: Einstellungen, Stil, Taskmanager, Schnellstarter, Spielmodus, Links | getestet | im echten Fenster |
| Bereichsleiste: Dashboard, SideBrows, SideBot | getestet | im echten Fenster |
| Warnbanner mit „Warnungen anpassen“ | getestet | Test und Bild |
| Fußzeile mit Unterstützer-Links | getestet | Bild geprüft; Links nicht angeklickt |
| Fußzeile ausblenden (Rechtsklick oder Einstellungen) mit Dank und GitHub-Link | getestet | Ergänzung; im echten Fenster, GitHub-Link nicht angeklickt |

## Kacheln (jeweils mit abschaltbaren Einzelteilen)
| CPU: Last, Temperatur, Name/Kerne, Kernbalken, Verlauf | getestet | Kernbalken füllen die Kachel (Bilder mit 2 bis 256 Kernen; mehr als 64 nur mit Beispielwerten); Last echt; Temperatur liefert Windows auf diesem PC nicht (wie beim Original) |
| CPU: in der breiten Kachel die Apps mit der höchsten Last (bis zu fünf) | getestet | Ergänzung; echte Werte, ohne besondere Rechte; Anteil an der ganzen CPU wie im Task-Manager |
| CPU, Arbeitsspeicher, Grafik: Balken gleiten zum neuen Messwert (anfangs an; Rechtsklick oder Einstellungen) | getestet | Ergänzung; ruht im Spielmodus |
| Arbeitsspeicher: %, belegt/gesamt, frei, Verlauf | getestet | gegen Windows verglichen |
| Netzwerk: LAN/WLAN, ↓/↑, Schnittstelle, Ping | getestet | echte Werte; WLAN nicht vorhanden |
| Netzwerk: Rechtsklick erklärt die App-Liste und holt die Erlaubnis dafür | getestet | Ergänzung; Aufnahme mit Adminrechten noch nicht im Ganzen getestet |
| Netzwerk: die drei Apps mit dem meisten Verkehr | getestet | Ergänzung; nur wenn das Konto in der Windows-Gruppe „Leistungsprotokollbenutzer“ ist |
| Claude-Limits: 5 Stunden, Woche, einzelne Modelle, mit Zeitpunkt des Zurücksetzens | getestet | Ergänzung; fragt alle 5 Minuten Claude Code mit `/usage`, ohne Verbrauch; ohne Claude Code anfangs versteckt |
| Grafik: Last, Temperatur, VRAM, Takt, Auswahl/beide GPUs, Verlauf | getestet | gegen nvidia-smi verglichen; zwei Karten nur mit Beispieldaten |
| Aktives Spiel: Name, Symbol, Lautstärke, Bibliothek, Launcher | gebaut | Beispieldaten; mit laufendem Spiel offen |
| Spotify: Titel, Interpret, Cover, Steuerung, Playlist, Lautstärke | gebaut | Beispieldaten; Steuerung mit laufendem Spotify offen |
| Discord: Status, Stumm, Deafen, Öffnen | gebaut | Beispieldaten; Tasten mit laufendem Discord offen |
| System: Gerät, Version, Architektur, Plattform, Laufzeit | getestet | im echten Fenster |
| Speicher: Laufwerke | getestet | gegen Windows verglichen |
| Browser-Shortcuts (6, mit Website-Symbol) | getestet | mit echtem Website-Symbol |
| App-Schnellstarter (6 Favoriten) | getestet | Auswahl und Symbole echt; App-Start über den Schnellstarter |
| Wetter + Vier-Tage-Vorschau mit Stundenwerten | getestet | echte Abfrage; Klick auf den Ort springt zu dessen Einstellung (Ergänzung) |
| Audio: Lautstärke, Stumm, Gerätewahl (Aus-/Eingabe) | gebaut | Lautstärke im echten Fenster geändert und zurückgestellt; Gerätewechsel nicht ausprobiert |
| Akkus | getestet | verbundene Bluetooth-Geräte sind eine Ergänzung (das Original kennt nur den Akku des Computers); mit echter Maus geprüft, Laptop-Akku nur mit Beispieldaten; ob ein Bluetooth-Gerät lädt, wird nicht angezeigt |
| Zwischenablage (nur lokal, Leeren, Klick kopiert) | getestet | Automatik-Test, echter Eintrag angeklickt |

## Anordnung und Stil
| Automatisches Raster (Smart Fit) | getestet | Tests und Bild |
| Karten verschieben, ausblenden, vergrößern (5×4) | getestet | im echten Fenster |
| Karte direkt mit der Maus ziehen; „Karten verschieben“ im Rechtsklick-Menü; Lücken bleiben | getestet | Ergänzung; im echten Fenster |
| Karte per Rechtsklick hinzufügen, auf einer Karte oder einem freien Platz | getestet | Ergänzung; im echten Fenster |
| Ansicht beim ersten Start: CPU und Zwischenablage breit, System ausgeblendet | getestet | Ergänzung; vorhandene Einstellungen bleiben unberührt |
| Kartengröße per Rechtsklick ändern | getestet | Ergänzung; Knopf im Anordnen-Modus wie im Original |
| Karte per Rechtsklick (oder langem Fingerdruck) entfernen | getestet | Rechtsklick im echten Fenster, langer Druck nur im Automatik-Test; neu gegenüber Sidekick |
| Layoutprofile speichern/wählen, Profil im Spielmodus | getestet | Speichern im echten Fenster, Spielmodus im Test |
| 11 Farbprofile, hell/dunkel, Classic/Glass | getestet | Bild und echter Wechsel |
| Schriftart, Schriftgröße 11–22 | getestet | alle Ansichten auch in Größe 22 gezeichnet und angesehen |
| Eigene Akzent-/Hintergrundfarbe, Hintergrundbild | getestet | eigenes Hintergrundbild im echten Fenster; Farben im Bild |

## Einstellungen
| Sprache de/en (ganze Oberfläche) | getestet | Test verbietet deutsche Texte im englischen Modus |
| Menü, GPU-Anzeige, Cover-Suche, Verknüpfung, Autostart | getestet | Bild und echtes Fenster |
| Export/Import (`schema: 1`, gleiche Schlüssel wie Sidekick) | getestet | im echten Fenster exportiert, zurückgesetzt, importiert und verglichen |
| Karten sichtbar + Einzelteile | getestet | Bild geprüft |
| Browser-Shortcuts, App-Favoriten, Wetter-Ort | getestet | im echten Fenster |
| 7 Warnungen mit Grenzwert | getestet | Tests und Bild |
| Messintervall, Spielmodus automatisch | getestet | Tests |
| Spotify Client-ID verbinden/trennen/Playlist, Datenschutzhinweis | gebaut | gegen Testserver; echte Anmeldung offen |
| Updates, Temp-Ordner öffnen, Zurücksetzen | getestet | Update-Abfrage und Zurücksetzen echt; Temp-Ordner nicht geöffnet |

## Dialoge
| Willkommen, Tutorial (5 Schritte), Update-Hinweis | getestet | im echten Fenster |
| Verlaufsdiagramm, Wettervorschau, Spielebibliothek | getestet | im echten Fenster |
| Schnellstarter (Strg+K, Esc, Websuche) | getestet | Suche, Websuche und App-Start im echten Fenster; Strg+K im Test |
| Tasten: Strg+K, Strg+L, Esc | getestet | Test; Esc auch im echten Fenster |

## Dienste
| Spielerkennung (Vordergrundfenster, Namensliste, Spielordner) | gebaut | Tests; mit laufendem Spiel offen |
| Spielmodus: Prozessprioritäten, seltener messen | gebaut | Umschalter echt, Priorität im Test; mit laufendem Spiel offen |
| Spielebibliothek: Startmenü, Steam, Epic; Start | gebaut | 29 echte Spiele gefunden; Starten nicht ausprobiert |
| SideBot: OpenAI, Gemini, Anthropic, NVIDIA, Ollama; Websuche; Verlauf verschlüsselt | gebaut | alle Anbieter gegen Testserver; mit echtem Schlüssel offen |
| SideBot: Gedächtnis, Skills, Übersetzen, Anweisungen, PC-Status | getestet | Tests und Bild |
| SideBrows: Tabs, Zurück/Vor/Neu laden, Adresse/Suche, nur HTTPS | getestet | echte Seiten geladen; mehrere Tabs im Test |
| Spotify-Anmeldung (PKCE), Playlists, Titel hinzufügen | gebaut | gegen Testserver; echte Anmeldung offen |

## Bewusste Abweichungen
- Messintervall ab 1 s statt 5 s, Vorgabe 2 s statt 15 s (Sidekick wirkte träge).
- Spotify-Rückruf lauscht fest auf Port 43821 (Sidekick nannte den Port, nutzte aber einen zufälligen).
- Spielerkennung ignoriert das eigene Fenster (ein Tipp auf Engine Room beendet das Spiel nicht).
- GPU-Warnungen gelten der gewählten Karte.
- Layoutprofile speichern auch die Kartengrößen.
- Update-Hinweis meldet neue Versionen von Engine Room, installiert nichts.
- Im Spielmodus wird höchstens alle 5 s gemessen (Sidekick: 30 s).
- Einstellungen liegen als lesbares JSON vor; verschlüsselt sind Spotify-Anmeldung, KI-Schlüssel und Chats.
- Von Passwortmanagern als vertraulich markierte Kopien landen nicht in der Zwischenablage-Kachel.
- Vorgabemodell bei Anthropic ist claude-sonnet-5-6.
- „Darstellung“ ist eine Einstellungsseite statt eines eigenen Fensters.
- Neue Fenster in SideBrows öffnen als Tab.
- Fußzeile nennt das Original statt „Sidekick gefällt dir?“.
- Bei virtuellen Bildschirmen (spacedesk) erscheint die Grafikkarte nur einmal.
- Willkommensfenster bietet alle 11 Farbprofile statt der fünf alten Namen.
- Vorlesetexte für Bildschirmleser (aria-label) wurden nicht übernommen.
