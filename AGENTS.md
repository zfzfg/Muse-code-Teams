# Hinweise für die Arbeit im Repository

## Aufbau

- `src/` enthält das React- und TypeScript-Frontend. Bei Änderungen an
  sichtbaren Texten die deutschen und englischen Übersetzungen in
  `src/i18n/locales/` gemeinsam pflegen.
- `src-tauri/` enthält den Tauri-Einstiegspunkt, die IPC-Kommandos und die
  Desktop-Integration. Bei Änderungen an IPC-Daten auch
  `src/lib/tauri.ts` und `src/types/api.ts` prüfen.
- `crates/mct-core/` verwaltet Teams, Agenten, Freigaben und Einstellungen.
  `crates/mct-mcp/` stellt die lokalen HTTP-Endpunkte und MCP-Tools bereit.
  `crates/mct-msp/` bindet die Muse-CLI über `muse serve` an.

## Build und Tests

- JavaScript-Abhängigkeiten mit `pnpm install --frozen-lockfile` installieren.
  `pnpm tauri dev` startet die Desktop-App. Tauri führt bei
  `pnpm tauri build` den Frontend-Build `pnpm build` selbst aus.
- Frontend-Änderungen mit `pnpm lint`, `pnpm test` und `pnpm build` prüfen.
  Für Rust-Änderungen `cargo fmt --all --check` und
  `cargo test --locked --workspace` ausführen. Unter Windows bündelt
  `scripts/verify.ps1` die Prüfungen einschließlich Clippy.
- Plattformabhängige Änderungen auf Windows und Linux prüfen, wenn beide
  Plattformen betroffen sind. Für Änderungen am Debian-Paket ist der
  Installations- und Starttest im GitHub-Workflow maßgeblich.

## Debian-Releases

- Die Linux-Bundle-Einstellungen stehen in `src-tauri/tauri.linux.conf.json`.
  Die gemeinsame Konfiguration in `src-tauri/tauri.conf.json` enthält die
  Release-Version und die Windows-NSIS-Einstellungen.
- Bei einem Versionswechsel die Versionen in `Cargo.toml`, `Cargo.lock`,
  `package.json` und `src-tauri/tauri.conf.json` abgleichen.
- Ein Tag `v<VERSION>` startet den Release-Lauf. Der Workflow in
  `.github/workflows/release.yml` veröffentlicht das Paket nach dem
  Debian-Installationstest. Details stehen in [docs/releases.md](docs/releases.md).
