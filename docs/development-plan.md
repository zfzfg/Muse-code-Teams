# Entwicklungsplan – Muse-Code-Teams (MCT)

- **Projektname:** Muse-Code-Teams (Kurzform: **MCT**)
- **Zielplattform:** Windows 11 x64 (`x86_64-pc-windows-msvc`), Auslieferung als Windows NSIS Installer (`.exe`)
- **Architektur:** Eigenständige Desktop-Anwendung (**Tauri v2** + Rust-Backend + TypeScript/React-Frontend + System-Tray)
- **Grundlage:** System-, Muse-CLI- (`1.4.28`), Referenz-Adapter- (`grok-build-vscode`, `t3code`) und Claude-Code-Analyse (`2.1.345`) aus `discovery-report.md`

---

## 1. Zielbild & Kernfunktionen

**Muse-Code-Teams (MCT)** ist eine lokale Windows-Desktop-Anwendung, die als **MCP-Server (Streamable HTTP)** für externe KI-Clients (z. B. Claude Code) dient und gleichzeitig eine visuelle Live-Steuerungszentrale bietet:

1. **Zwei Orchestrierungs-Modi:**
   - **Modus A – Externer Orchestrator:** Claude Code (oder ein anderer MCP-Client) startet, überwacht, steuert und koordiniert mehrere Muse-Code-CLI-Agenten direkt über MCP-Tools (mit individueller Wahl von Modell, Reasoning-Effort, Rolle und Arbeitsverzeichnis).
   - **Modus B – Delegierter Muse-Orchestrator:** Claude Code übergibt eine Gesamtaufgabe an einen dedizierten Muse-Agenten. MCT injiziert diesem Agenten per MSP-`sessionMcp` einen eigenen, eingeschränkten MCT-MCP-Endpunkt, sodass der Muse-Orchestrator selbstständig Worker-Agenten starten, überwachen und am Ende einen Abschlussbericht liefern kann.
2. **Live-Überwachung im Frontend (DE / EN):**
   - Hierarchische Baumansicht aller laufenden Teams und Agenten (Externer Client → ggf. Muse-Orchestrator → Worker-Agenten).
   - Live-Streaming von Reasoning/Thinking, Tool-Calls, Shell-Ausgaben, Token-/Kontextverbrauch und Statuswechseln.
   - Zentrale **Approval- & Rückfragen-Queue** für überwachte Modi (`auto` / `supervised`).
3. **Sofortiger MCP-Master-Schalter (ON/OFF):**
   - Im UI und im System-Tray lässt sich der MCP-Betrieb jederzeit aktivieren oder pausieren – auch während Claude Code bereits verbunden ist.
   - Im pausierten Zustand lehnt der MCP-Endpunkt neue Tool-Aufrufe sofort sauber ab (JSON-RPC-Fehler mit klarem Hinweis), ohne dass der Desktop-Prozess beendet werden muss.
4. **Windows-NSIS-Installer & Lokales Git-Repository:**
   - Alle Entwicklungsschritte werden in einem lokalen Git-Repo im Projektverzeichnis sauber nach Phasen committed.
   - Abschlussartefakt ist ein funktionierender Windows-NSIS-Installer (`MCT_<version>_x64-setup.exe`).

---

## 2. Systemarchitektur

```text
┌──────────────────────────────────────────────────────────────────────────┐
│  Externer KI-Client (z. B. Claude Code 2.1.345)                          │
│  MCP Streamable HTTP  →  http://127.0.0.1:47821/mcp                      │
└───────────────────────────────────┬──────────────────────────────────────┘
                                    │ JSON-RPC 2.0 (+ optional Bearer Token)
                                    ▼
┌──────────────────────────────────────────────────────────────────────────┐
│  Muse-Code-Teams (MCT) – Tauri v2 Desktop App (Rust Core + WebView2)     │
│                                                                          │
│  ┌──────────────────────┐   ┌───────────────────────┐   ┌─────────────┐ │
│  │  mct-mcp (Axum)      │   │  mct-core             │   │ src-tauri   │ │
│  │  • /mcp (External)   │──▶│  • TeamManager        │◀─▶│ • IPC Cmds  │ │
│  │  • /mcp/orch/:token  │   │  • AgentRegistry      │   │ • Event Push│ │
│  │  • Master ON/OFF Gate│   │  • ApprovalQueue      │   │ • Win Tray  │ │
│  │  • Request Audit Log │   │  • Settings / SQLite  │   │ • Autostart │ │
│  └──────────────────────┘   └───────────┬───────────┘   └──────┬──────┘ │
│            ▲                            │                      │        │
│            │ (nur bei                   ▼                      ▼        │
│            │  Delegation)   ┌───────────────────────┐   ┌─────────────┐ │
│            │                │  mct-msp (Rust)       │   │ Frontend TS │ │
│            │                │  • MSP v1 JSON-RPC    │   │ • React 19  │ │
│            │                │  • UUIDv7 Command IDs │   │ • Tailwind  │ │
│            │                │  • Win Job Objects    │   │ • i18n DE/EN│ │
│            │                │  • .cmd Launcher Fix  │   │ • Zustand   │ │
│            │                └─────┬───────────┬─────┘   └─────────────┘ │
└───────────────────────────────────┼───────────┼─────────────────────────┘
                                    │           │
                     ┌──────────────▼──┐     ┌──▼──────────────┐
                     │ Muse Agent #1   │     │ Muse Agent #N   │
                     │ (Orchestrator   │     │ (Worker Agent)  │
                     │  oder Worker)   │     │ `muse serve`    │
                     │ `muse serve`    │     │                 │
                     └─────────────────┘     └─────────────────┘
```

### Warum nativer Rust-MSP-Client statt Node-Adapter oder ACP?
- **Muse Code 1.4.28** bietet mit `muse serve` ein stabiles, line-delimited JSON-RPC-2.0-Protokoll (**MSP v1**) über stdio.
- Das vollständige Schema lässt sich offline per `muse schema generate-json-schema` exportieren.
- Ein direkter Rust-Client spart einen zusätzlichen Node-Prozess je Agent, vermeidet die ACP-Übersetzungsschicht (`grok-build-vscode`) und erlaubt direkten Zugriff auf `sessionMcp`, `turn/steer`, `approval/decide`, `userInput/answer` und `model/list`.

---

## 3. Technologie-Stack & Repository-Struktur

### Voraussetzungen (vorhanden vs. nachzuinstallieren)

| Komponente | Status laut Discovery | Aktion in Phase 0 |
|---|---|---|
| Rust `1.100.0`, MSVC `14.44.35207`, Windows SDK `10.0.26100.0` | Vorhanden | Keine |
| Node `v26.14.0`, `pnpm 12.21.0`, WebView2 `158.0.4370.61` | Vorhanden | Keine |
| `git 2.56.1`, `muse 1.4.28`, `claude 2.1.345` | Vorhanden | Keine |
| **Tauri CLI v2** (`cargo-tauri` / `@tauri-apps/cli`) | Nicht vorhanden | Nachinstallieren (`pnpm add -D @tauri-apps/cli` oder `cargo install tauri-cli --version "^2"`) |
| **NSIS** (`makensis.exe`) | Nicht vorhanden | Nachinstallieren (`winget install NSIS.NSIS` – Tauri v2 kann NSIS alternativ auch automatisch in seinen Bundler-Cache laden; lokale Installation sichert volle Kontrolle) |

### Verzeichnisstruktur (`%USERPROFILE%\Documents\Muse-code-Teams`)

```text
Muse-code-Teams/
├── .gitignore
├── Cargo.toml                         # Cargo Workspace (crates/* + src-tauri)
├── package.json                       # Frontend + Tauri-Scripts (pnpm)
├── tsconfig.json
├── vite.config.ts
├── docs/
│   ├── discovery-report.md            # Bestehender Analysebericht
│   ├── development-plan.md            # Dieser Entwicklungsplan
│   └── msp-schema/                    # Exportiertes msp.schema.json (Referenz)
├── crates/
│   ├── mct-msp/                       # Nativer Rust-MSP-v1-Client
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── locator.rs             # CLI-Pfadauflösung (Config -> PATH -> %LOCALAPPDATA%)
│   │       ├── process.rs             # Windows .cmd-Spawn, CREATE_NO_WINDOW, Job Objects
│   │       ├── protocol.rs            # MSP-Typen, JSON-RPC Framing, UUIDv7
│   │       ├── client.rs              # Connection, Handshake, Requests, Notification-Stream
│   │       └── catalog.rs             # Read-Only model/list Probe & Effort-Validierung
│   ├── mct-core/                      # Domänenlogik & Orchestrierung
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── models.rs              # Team, Agent, Role, Status, PermissionMode, Events
│   │       ├── manager.rs             # TeamManager, Concurrency-Limits, Lifecycle
│   │       ├── orchestrator.rs        # Delegierter Muse-Orchestrator (sessionMcp-Injektion)
│   │       ├── approvals.rs           # Zentrale Approval- & UserInput-Queue
│   │       ├── settings.rs            # Persistente App-Settings (%LOCALAPPDATA%\Muse-Code-Teams)
│   │       └── storage.rs             # SQLite Verlauf / Audit-Log (optional/leichtgewichtig)
│   └── mct-mcp/                       # Axum Streamable-HTTP MCP-Server
│       └── src/
│           ├── lib.rs
│           ├── server.rs              # Axum Router, Master ON/OFF Gate, Auth-Middleware
│           ├── protocol.rs            # MCP JSON-RPC 2.0 (initialize, tools/list, tools/call)
│           └── tools.rs               # External-Scope & Orchestrator-Scope Tool-Handler
├── src-tauri/                         # Tauri v2 Desktop Shell
│   ├── Cargo.toml
│   ├── tauri.conf.json                # Window, Tray, NSIS-Bundler-Konfiguration
│   ├── capabilities/default.json
│   ├── icons/
│   └── src/
│       ├── main.rs
│       ├── lib.rs                     # App-State, Tauri Commands, Event-Bridge
│       └── tray.rs                    # System-Tray (Status, MCP Toggle, Show/Quit)
└── src/                               # TypeScript + React Frontend
    ├── main.tsx
    ├── App.tsx
    ├── i18n/
    │   ├── index.ts
    │   └── locales/
    │       ├── de.json
    │       └── en.json
    ├── types/                         # Synchronisierte IPC- & Event-Typen
    ├── stores/                        # Zustand-Stores (agents, mcp, approvals, settings)
    ├── components/
    │   ├── HeaderBar.tsx              # MCP ON/OFF Switch, Status-Badge, Sprachwahl DE/EN
    │   ├── AgentTree.tsx              # Hierarchie: Client -> Orchestrator -> Worker
    │   ├── AgentInspector.tsx         # Live-Stream (Reasoning, Tools, Output, Tokens)
    │   ├── ApprovalDrawer.tsx         # Offene Genehmigungen & Rückfragen
    │   └── McpConnectDialog.tsx       # 1-Klick-Befehl für `claude mcp add`
    └── pages/
        ├── DashboardPage.tsx
        ├── ActivityPage.tsx
        └── SettingsPage.tsx
```

---

## 4. Technische Spezifikation der Kernmodule

### 4.1 Nativer Rust-MSP-Adapter (`mct-msp`)

Alle im `discovery-report.md` identifizierten Windows- und Muse-Eigenheiten werden fest implementiert:

- **CLI-Locator:**
  1. Explizit konfigurierter Pfad in den MCT-Settings.
  2. `PATH`-Suche mit `PATHEXT`-Auflösung.
  3. Windows-Fallback: `%LOCALAPPDATA%\Programs\muse\muse.cmd`.
- **Windows-`.cmd`-Spawn ohne Konsolenfenster:**
  - `.cmd`/`.bat` werden über `%ComSpec%` (`cmd.exe /d /c ...`) mit `CREATE_NO_WINDOW` (`0x08000000`) gestartet.
  - Bei Leerzeichen im Pfad wird der `@`-Präfix-Workaround aus `t3code` genutzt, damit `cmd /c` äußere Anführungszeichen nicht entfernt.
- **Environment-Hygiene:**
  - `MUSE_NO_AUTO_UPDATE=1` setzen (verhindert blockierende Auto-Updates).
  - Geerbtes `META_API_KEY` (case-insensitive) entfernen, damit Muse seinen OAuth-Login nutzt (sofern kein expliziter Override gewünscht ist).
  - `TBH_CREDENTIAL_BACKEND=file` setzen, falls nicht bereits gesetzt (umgeht den Windows-Keychain-Fehler `-2147483648` seit Muse 1.4.0).
- **Prozessbaum-Sicherheit (Windows Job Objects):**
  - Da `muse.cmd` → `powershell.exe` → `muse-bin-*.exe` eine 3-stufige Prozesskette bildet, wird jeder Host einem Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) zugewiesen.
  - Regulärer Shutdown: `stdin` schließen → warten auf sauberes `stdin_closed` (Timeout 5 s) → danach Job-Handle schließen (beendet den gesamten Prozessbaum zuverlässig ohne verwaiste Prozesse).
- **Windows-Pfadkanonisierung:**
  - `workspaceRoot` / `workspaceRoots` in MSP-Nachrichten werden via `std::fs::canonicalize` als Verbatim-Pfad (`\\?\...`) übergeben (korrigiert Groß-/Kleinschreibung, die Muse prüft).
  - Das `current_dir` für `cmd.exe` erhält den normalen Pfad ohne `\\?\`-Präfix.
- **MSP-Protokollregeln:**
  - `initialize` prüft `schema.version == 1` und fordert `requestedCapabilities: ["sessionMcp"]` an (Read-Only-Katalog-Probe: `[]` + `--disable-shell --disable-write --no-session-log`).
  - Jede `commandId` und `sessionId` wird als **UUIDv7** erzeugt; `turn/start` prüft `result.turnId == commandId`.
  - Transientes `sessionInUse` (`-32021`) wird bis zu 10 s alle 300 ms mit frischer `commandId` wiederholt.
- **Modell- & Effort-Handling:**
  - Katalogabfrage über `model/list {}`; pro Modell wird `{modelId, providerId, profileId}` gemerkt und bei `session/setModel` vollständig mitgesendet.
  - Bei Provider `meta` wird `reasoningEffort = "none"` clientseitig abgewiesen (Muse bricht sonst mit ExitCode 2 ab). Gültige Stufen: `minimal | low | medium | high | xhigh | max | ultra` (Default `high`), gefiltert gegen `variants`, falls das Modell eine explizite Liste liefert.
- **Permission-Modi (3 Stufen):**
  - `full-access`: `muse serve --trust-workspace --disable-sandbox`, MSP `approvalMode: "allowAll"`, `permissionProfile: ":unrestricted"`.
  - `auto`: `muse serve --trust-workspace`, MSP `approvalMode: "promptUnmatched"`, `permissionProfile: ":auto-review"`.
  - `supervised`: `muse serve --trust-workspace`, MSP `approvalMode: "promptUnmatched"`, `permissionProfile: ":ask-me"`.
  - `denyUnmatched` wird bewusst ausgeschlossen (Upstream-Bug blockiert `goal-reminder` für ~60 s).
- **Approvals & UserInput:**
  - Auf Server-Request `approval/request` wird sofort `{}` (Presentation Receipt) zurückgesendet; die Entscheidung folgt asynchron per `approval/decide` (`sessionId`, `approvalId`, `requirementId`, `choiceId`, neue `commandId`).
  - `userInput/request` wird analog in die UI-Queue gestellt und per `userInput/answer` beantwortet.

### 4.2 MCP-Server (`mct-mcp`)

- **Transport:** MCP Streamable HTTP (`POST /mcp`, optional SSE-Stream `GET /mcp`) auf `127.0.0.1:<port>` (Standardport `47821`, konfigurierbar).
- **Claude-Code-Anbindung:**
  ```bash
  claude mcp add --transport http --scope user muse-code-teams http://127.0.0.1:47821/mcp
  ```
  (Optional mit `--header "Authorization: Bearer <token>"`, falls Auth in den MCT-Settings aktiviert ist; kopierbarer Befehl direkt im UI.)
- **Master ON/OFF Gate:**
  - Ein atomarer Zustand (`Arc<AtomicBool>`) steuert, ob der MCP-Server aktiv ist.
  - Wenn `OFF`: `POST /mcp` antwortet sofort mit HTTP `503` / JSON-RPC-Error `-32000` (`"Muse-Code-Teams MCP server is currently paused by the user"`). Laufende Agenten können wahlweise weiterlaufen oder über einen separaten Button („Alle stoppen“) beendet werden.
- **Tool-Katalog (External Scope – `/mcp`):**
  1. `mct_list_models` – Liefert verfügbare Muse-Modelle, Kontextlimits und gültige Reasoning-Effort-Stufen.
  2. `mct_create_team` – Legt ein logisches Team (Name, Ziel, Workspace, Default-Permission-Modus) an.
  3. `mct_spawn_agent` – Startet einen Muse-Worker-Agenten (`team_id?`, `role`, `prompt`, `workspace`, `model`, `reasoning_effort`, `permission_mode`, `wait: bool`).
  4. `mct_get_agent_status` – Liefert aktuellen Status, letzte Aktivitäten, Token-Usage und ggf. Endergebnis eines Agenten.
  5. `mct_wait_agents` – Wartet auf den Abschluss eines oder mehrerer Agenten (mit Timeout).
  6. `mct_steer_agent` – Sendet eine Korrektur/Nachricht an einen laufenden Agenten (`turn/steer` bzw. Folge-Turn).
  7. `mct_stop_agent` – Bricht einen laufenden Agenten ab (`turn/interrupt` / Host-Shutdown).
  8. `mct_list_agents` – Übersicht aller aktiven und abgeschlossenen Teams/Agenten.
  9. `mct_delegate_orchestration` – Startet **Modus B**: spawnt einen Muse-Orchestrator-Agenten mit injiziertem `/mcp/orchestrator/<ephemeral-token>`, übergibt die Gesamtaufgabe und wartet (optional) auf dessen strukturierten Abschlussbericht.
- **Tool-Katalog (Delegated Orchestrator Scope – `/mcp/orchestrator/:token`):**
  - Identisch zu oben **ohne** `mct_delegate_orchestration` (verhindert Rekursion) und **zusätzlich** `mct_complete_orchestration` (liefert finalen Bericht strukturiert an MCT und damit an Claude Code zurück).
  - Strikt an die `team_id`, den Workspace und das `max_workers`-Limit der jeweiligen Delegation gebunden.

### 4.3 Frontend (`src/`) & i18n (DE / EN)

- **Internationalisierung:** `i18next` + `react-i18next` mit vollständigen Sprachdateien `de.json` und `en.json`, automatischer Erkennung der Systemsprache und sofortigem Umschalter in der Kopfzeile (persistiert in den Settings).
- **Ansichten:**
  - **Kopfzeile (immer sichtbar):** Großer **MCP ON/OFF-Schalter** mit Live-Statusindikator (Grün = Aktiv, Grau/Amber = Pausiert), Anzahl aktiver Agenten, offener Approvals, „Claude Code verbinden“-Button und Sprachumschalter (`DE | EN`).
  - **Dashboard (2-Spalten-Layout):**
    - *Links:* Hierarchischer **Team- & Agenten-Baum** (Externer Client → Muse-Orchestrator → Worker) mit Modell-Badge, Effort-Badge, Status-Indikator (`running`, `waiting_approval`, `completed`, `failed`) und Schnell-Stopp-Button.
    - *Rechts:* **Live-Inspector** für den gewählten Agenten: gestreamter Output, aufklappbares Reasoning/Thinking, Tool-Call-Karten (Command/File/Web), Token- & Kontextbalken sowie Eingabefeld für manuelles `Steer` durch den Nutzer.
  - **Approval-Drawer / Banner:** Poppt sofort auf, sobald ein Agent im `auto`- oder `supervised`-Modus eine Genehmigung (`approval/request`) oder Rückfrage (`userInput/request`) stellt – mit Einmal-Erlauben, Session-Erlauben, Ablehnen und optionalem Feedback.
  - **MCP-Aktivität:** Chronologisches Protokoll aller eingehenden MCP-Tool-Calls (Aufrufer, Tool, Dauer, Ergebnis).
  - **Einstellungen:** Muse-CLI-Pfad (mit „Testen“-Button), MCP-Port & Bearer-Token, Standard-Permission-Modus (`full-access` / `auto` / `supervised`), Max. gleichzeitige Agenten, Sprache, Autostart/Tray-Verhalten.

---

## 5. Phasenweiser Umsetzungsplan & Git-Commit-Meilensteine

> **Git-Regel:** Das lokale Git-Repository wird direkt in Phase 0 initialisiert. Nach jedem abgeschlossenen Meilenstein wird ein sauberer, atomarer Commit mit aussagekräftiger Commit-Nachricht (`feat(...)`, `chore(...)`, `test(...)`, `build(...)`) erstellt.

### Phase 0 – Toolchain, Git-Repo & Workspace-Bootstrap
1. Fehlende Tools nachinstallieren:
   - NSIS installieren (`winget install NSIS.NSIS`) und `makensis -VERSION` prüfen.
   - Tauri CLI v2 installieren (`@tauri-apps/cli` im Projekt + ggf. `cargo-tauri`).
2. Lokales Git-Repository in `%USERPROFILE%\Documents\Muse-code-Teams` anlegen (`git init`, `.gitignore` für `target/`, `node_modules/`, `dist/`, `.env`).
3. `discovery-report.md` und `development-plan.md` nach `docs/` verschieben und Offline-MSP-Schema nach `docs/msp-schema/` exportieren (`muse schema generate-json-schema --out docs/msp-schema`).
4. Cargo-Workspace (`Cargo.toml` mit `crates/mct-msp`, `crates/mct-core`, `crates/mct-mcp`, `src-tauri`) und Vite+React+TypeScript+Tailwind-Frontend (`package.json`, `pnpm install`) aufsetzen.
- **Git-Commit 1:** `chore(init): initialize git repo, docs, msp schema and workspace skeleton`
- **Verifikation:** `cargo check --workspace` und `pnpm build` laufen fehlerfrei durch.

### Phase 1 – Nativer Rust-MSP-Client (`crates/mct-msp`)
1. `locator.rs`: Muse-CLI-Auflösung inkl. Windows-Fallback `%LOCALAPPDATA%\Programs\muse\muse.cmd`.
2. `process.rs`: Windows `.cmd`-Spawn (`cmd.exe /d /c` + `@`-Workaround + `CREATE_NO_WINDOW`), Environment-Hygiene (`MUSE_NO_AUTO_UPDATE=1`, `TBH_CREDENTIAL_BACKEND=file`, `META_API_KEY` entfernen), Windows Job Object für sauberes Prozessbaum-Ende.
3. `protocol.rs` & `client.rs`: Line-delimited JSON-RPC 2.0, UUIDv7 `commandId`/`sessionId`, `initialize`-Handshake, `session/start`, `turn/start`, `turn/steer`, `turn/interrupt`, `approval/decide`, `userInput/answer`, `sessionInUse`-Retry-Logik und Broadcast-Stream für Notifications.
4. `catalog.rs`: Read-Only-Host-Probe für `model/list` inkl. Effort-Validierung (`none` für `meta` blockieren).
5. Integrationstests gegen echte CLI mit `--provider echo --no-session-log` (Handshake, Turn-Streaming, Shutdown ohne Zombie-Prozesse).
- **Git-Commit 2:** `feat(msp): implement native rust msp v1 client with windows process handling`
- **Verifikation:** `cargo test -p mct-msp` besteht vollständig.

### Phase 2 – Team-, Agenten- & Delegations-Core (`crates/mct-core`)
1. Datenmodelle (`Team`, `AgentInstance`, `AgentRole`, `PermissionMode`, `AgentEvent`, `ApprovalItem`).
2. `TeamManager`: Starten, Überwachen, Steuern, Stoppen von Worker-Agenten; Concurrency-Limit; Event-Bus (`tokio::sync::broadcast`) für Live-UI-Updates.
3. `ApprovalQueue`: Verwalten offener `approval/request`- und `userInput/request`-Anfragen inkl. Auflösung aus dem Frontend.
4. `OrchestratorService` (Modus B): Startet Muse-Orchestrator mit `sessionMcp`-Konfiguration auf den lokalen MCT-Endpunkt (`/mcp/orchestrator/<token>`), übergibt System-/Orchestrator-Prompt und sammelt Worker-Hierarchie sowie Abschlussbericht ein.
5. `Settings` & leichtgewichtige SQLite-Historie unter `%LOCALAPPDATA%\Muse-Code-Teams\`.
- **Git-Commit 3:** `feat(core): add team manager, approval queue and delegated orchestrator service`
- **Verifikation:** `cargo test -p mct-core` (inkl. Multi-Agent-Test mit `echo`-Provider).

### Phase 3 – Streamable-HTTP MCP-Server (`crates/mct-mcp`)
1. Axum-HTTP-Server auf `127.0.0.1:<port>` mit `POST /mcp` (External Scope) und `POST /mcp/orchestrator/:token` (Delegated Scope).
2. Master-ON/OFF-Gate (`AtomicBool`) mit sofortiger Ablehnung im pausierten Zustand.
3. Implementierung aller MCP-Tools (`mct_list_models`, `mct_create_team`, `mct_spawn_agent`, `mct_get_agent_status`, `mct_wait_agents`, `mct_steer_agent`, `mct_stop_agent`, `mct_list_agents`, `mct_delegate_orchestration`, `mct_complete_orchestration`).
4. Request-Audit-Log für die Aktivitäten-Ansicht im Frontend.
- **Git-Commit 4:** `feat(mcp): implement streamable http mcp server with external and delegated scopes`
- **Verifikation:** Automatisierte HTTP-Integrationstests (`initialize`, `tools/list`, `tools/call`, ON/OFF-Toggle-Verhalten, Rekursionsschutz im Orchestrator-Scope).

### Phase 4 – Tauri v2 Shell, System-Tray & IPC (`src-tauri`)
1. Einbindung von `mct-core` und `mct-mcp` in den Tauri-App-Lifecycle (MCP-Server startet im Hintergrund-Runtime-Task).
2. Tauri IPC-Commands für das Frontend: MCP ON/OFF schalten, Status/Teams/Agenten abfragen, Agenten stoppen/steuern, Approvals entscheiden, Modelle laden, Settings speichern.
3. Event-Bridge: Weiterleitung der `mct-core`-Broadcast-Events als Tauri-Events (`mct://agent-event`, `mct://mcp-status`, `mct://approval-updated`).
4. Windows System-Tray: Icon mit Status-Tooltip, Menüeinträge („Fenster öffnen“, „MCP aktivieren/pausieren“, „Beenden“), Minimieren in den Tray beim Schließen des Fensters.
- **Git-Commit 5:** `feat(tauri): integrate backend, ipc commands, event bridge and windows tray`
- **Verifikation:** `pnpm tauri dev` startet Fenster + Tray + laufenden MCP-Server auf `127.0.0.1:47821`.

### Phase 5 – TypeScript Frontend & i18n DE/EN (`src/`)
1. `i18next`-Setup mit vollständigen `de.json`- und `en.json`-Übersetzungen + Sprachumschalter.
2. `HeaderBar` mit prominentem MCP-ON/OFF-Schalter, Live-Status, Approval-Zähler und „Claude Code verbinden“-Dialog.
3. `DashboardPage`: `AgentTree` (Hierarchie-Ansicht) + `AgentInspector` (Live-Stream von Output, Reasoning, Tool-Calls, Token-/Kontext-Usage, manuelles Steer).
4. `ApprovalDrawer`: Interaktive Genehmigungs- und Rückfragen-Karten.
5. `ActivityPage` (MCP-Call-Log) und `SettingsPage` (CLI-Pfad, Port, Token, Permission-Defaults, Concurrency, Sprache).
- **Git-Commit 6:** `feat(ui): build live agent dashboard, approval drawer, settings and de/en i18n`
- **Verifikation:** `pnpm tsc --noEmit`, `pnpm build` und manueller Durchlauf beider Sprachen (DE/EN).

### Phase 6 – End-to-End-Tests mit Claude Code & Muse Code
1. MCT über `claude mcp add --transport http --scope user muse-code-teams http://127.0.0.1:47821/mcp` in Claude Code registrieren.
2. **E2E-Test 1 (Modus A):** Claude Code startet 2 parallele Muse-Worker-Agenten mit unterschiedlichen Modellen/Efforts → Live-Fortschritt im MCT-Frontend sichtbar → Ergebnisse sauber zurück an Claude Code.
3. **E2E-Test 2 (Modus B):** Claude Code ruft `mct_delegate_orchestration` auf → Muse-Orchestrator spawnt selbstständig Worker über `/mcp/orchestrator/:token` → Baumansicht im Frontend zeigt vollständige Hierarchie → Abschlussbericht zurück an Claude Code.
4. **E2E-Test 3 (Master-Switch & Approvals):** MCP im UI/Tray ausschalten → Claude Code erhält saubere Pausiert-Meldung; wieder einschalten → sofort wieder einsatzbereit. Approval-Anfrage im `supervised`-Modus über UI bestätigen.
- **Git-Commit 7:** `test(e2e): verify external and delegated orchestration with claude code and muse`

### Phase 7 – Windows NSIS Installer & Release-Build
1. `src-tauri/tauri.conf.json` für Windows NSIS konfigurieren (`bundle.targets: ["nsis"]`, App-Name `Muse-Code-Teams`, Identifier `com.mct.muse-code-teams`, Installationssprachen Deutsch & Englisch, App-Icons).
2. Release-Build ausführen: `pnpm tauri build --bundles nsis`.
3. Erzeugten Installer (`src-tauri/target/release/bundle/nsis/Muse-Code-Teams_0.1.0_x64-setup.exe`) auf Windows testen (Installation, Startmenü-Eintrag, Start, Tray, Deinstallation).
- **Git-Commit 8:** `build(nsis): configure tauri windows nsis installer and verify release bundle`

---

## 6. Offene Risiken & Gegenmaßnahmen

| Risiko | Gegenmaßnahme |
|---|---|
| `muse.cmd` → PowerShell → `muse-bin.exe` hinterlässt verwaiste Prozesse bei App-Crash | Strikte Bindung an Windows Job Objects (`KILL_ON_JOB_CLOSE`) für jeden gespawnten Agent-Host |
| Delegierter Muse-Orchestrator spawnt unkontrolliert viele Worker oder neue Orchestratoren | Separater `/mcp/orchestrator/:token`-Scope ohne `mct_delegate_orchestration` + hartes `max_workers`-Limit pro Team |
| Modell lehnt gewählten Reasoning-Effort ab (z. B. `none` bei `meta`) | Vorab-Validierung gegen `model/list`-Katalog in `mct-msp` mit klarer Fehlermeldung an den MCP-Client |
| Windows-Keychain-Fehler bei Muse-Login | Standardmäßig `TBH_CREDENTIAL_BACKEND=file` im Child-Environment setzen |
| Claude Code hält lange HTTP-Verbindung bei MCP-Pause | Master-Gate gibt sofort definierten JSON-RPC-Fehler zurück, ohne den HTTP-Port zu schließen |