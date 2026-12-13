# Muse-Code-Teams

Muse-Code-Teams (MCT) ist eine Desktop-App zum Starten, Steuern und
Überwachen von Muse-Agenten. Die App zeigt Teams, Agentenaktivität,
Rückfragen und Freigaben an. Über ihren lokalen MCP-Server können Clients
wie Claude Code einzelne Agenten steuern oder eine ganze Aufgabe an einen
Muse-Orchestrator delegieren.

F�r den Betrieb ohne Desktop gibt es den [Headless-Server mit MCP und systemd](docs/headless.md).

## Installation unter Debian

Lade das Paket für Debian 12 (amd64) aus den
[GitHub-Releases](https://github.com/zfzfg/Muse-code-Teams/releases) herunter
und installiere es aus dem Download-Verzeichnis.

```bash
sudo apt install ./Muse-Code-Teams_*_amd64.deb
```

Starte **Muse-Code-Teams** aus dem Anwendungsmenü oder mit
`muse-code-teams` im Terminal. Für Agenten-Aufgaben brauchst du die
Muse-CLI auf demselben Rechner. Hinterlege unter **Einstellungen** den
Pfad zur ausführbaren Datei, falls die App sie über den Suchpfad nicht findet.

## Claude Code verbinden

Öffne in der App **Claude Code verbinden** und kopiere den angezeigten
Befehl ins Terminal. Die App übernimmt den aktuellen Port und fügt bei
aktiver Authentifizierung den benötigten Bearer-Token ein. Der lokale
MCP-Endpunkt ist standardmäßig unter `http://127.0.0.1:47821/mcp` erreichbar.
Der Schalter in der App pausiert oder aktiviert den MCP-Zugriff.

## Entwicklung

Der GitHub-Build verwendet Node.js 26.14.0, pnpm 12.21.0 und Rust 1.100.0.
Für die Desktop-App brauchst du außerdem die
[Tauri-Systemabhängigkeiten](https://v2.tauri.app/start/prerequisites/) deiner
Plattform.

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

`pnpm test` startet die Frontend-Tests. `cargo test --locked --workspace`
prüft den Rust-Workspace.

`pnpm tauri build` erzeugt unter Linux das Debian-Paket in
`target/release/bundle/deb/` und unter Windows den NSIS-Installer in
`target/release/bundle/nsis/`. Der [Release-Leitfaden](docs/releases.md)
beschreibt den Build und die Veröffentlichung auf GitHub.
