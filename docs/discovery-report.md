# Discovery Report – System-, Muse-CLI-, Adapter- und MCP-Bestandsaufnahme (Windows)

- Erstellt: 2026-12-11
- Modus: ausschließlich lesend. Kein Code für die geplante Anwendung, kein Entwicklungsplan.
- Temporäre Artefakte: Referenz-Repos und Schema-/Probe-Ausgaben wurden unter `%TEMP%` erzeugt (`%TEMP%\muse-discovery-repos\grok-build-vscode`, `%TEMP%\muse-discovery-repos\t3code`, `%TEMP%\muse-schema-discovery`, `%TEMP%\muse-schema-ts-discovery`, `%TEMP%\muse-serve-probe*.py`, `%TEMP%\muse-exec-*.jsonl|txt`, `%TEMP%\claude-schema-probe.py`). Sie werden nach der Berichtserstellung gelöscht bzw. ignoriert.
- Redaktion: API-Keys, Tokens, Passwörter, Session-Cookies, private Nutzernamen und E-Mails sind durch `[REDACTED]` ersetzt. Nutzerprofile werden als `%USERPROFILE%`, `%LOCALAPPDATA%` oder `%TEMP%` angegeben. GitHub-Benutzername und Token sind redigiert. Inhalt der Datei `%USERPROFILE%\.claude\.credentials.json` wurde nicht gelesen.
- Nicht Ermittelbares ist als `NICHT VERFÜGBAR / FEHLGESCHLAGEN` mit Fehlermeldung markiert. Nichts wurde geraten.

## Kurzübersicht (Verfügbarkeit)

| Bereich | Ergebnis |
|---|---|
| System | Windows 11 Pro 64-bit (Build 26200), PowerShell 5.1.26100.7920 |
| Rust | Rust 1.100.0, Targets `x86_64-pc-windows-msvc` + `i686-pc-windows-msvc` |
| Build Tools | Visual Studio Community 2022 (17.14.45), MSVC 14.44.35207, Windows SDK 10.0.26100.0, CMake 4.4.4 |
| Node | Node v26.14.0, npm 11.21.3, pnpm 12.21.0; bun/yarn/deno NICHT VERFÜGBAR |
| Desktop/Installer | Tauri CLI NICHT VERFÜGBAR (`cargo tauri`: no such command); NSIS NICHT VERFÜGBAR; WebView2 Runtime 158.0.4370.61 vorhanden |
| git/gh | git 2.56.1.windows.2, gh 2.106.1, `gh auth status`: eingeloggt (Benutzer/Token redigiert) |
| Muse CLI | Muse Code 1.4.28 (1.4.28-R10562.1), `muse.cmd` → PowerShell-Launcher → `muse-bin-1.4.28-R10562.1.exe` |
| Muse Modi | Muse: `exec --json` (JSONL), `serve` (MSP/JSON-RPC über stdio), `acp` (ACP v1 über stdio), `muse schema` Export |
| Claude | Claude Code 2.1.345 (`claude.exe`); MCP-Transporte `stdio`, `sse`, `http`; `add-json` zusätzlich `WebSocket` |
| Workspace | Aktuelles Verzeichnis leer, kein Git-Repo, keine Vorarbeiten |

---

## 1. System-, Build- & Installer-Umgebung (Windows)

### 1.1 Windows und PowerShell

```
Caption: Microsoft Windows 11 Pro
Version: 10.0.26200
BuildNumber: 26200
OSArchitecture: 64-bit
PROCESSOR_ARCHITECTURE=AMD64
PROCESSOR_IDENTIFIER=Intel64 Family 6 Model 183 Stepping 1, GenuineIntel
Is64BitOperatingSystem: True
```

`Get-ComputerInfo` (Auszug):

```
WindowsProductName : Windows 10 Pro
WindowsVersion     : 2009
OsArchitecture     : 64-bit
OsBuildNumber      : 26200
```

PowerShell (`$PSVersionTable`):

```
PSVersion               : 5.1.26100.7920
PSEdition               : Desktop
BuildVersion            : 10.0.26100.7920
CLRVersion              : 4.0.30319.42000
WSManStackVersion       : 3.0
PSRemotingProtocolVersion: 2.3
SerializationVersion    : 1.1.0.1
```

Architektur: `x64` / `AMD64` (kein `arm64`).

### 1.2 Rust-Toolchain

```
rustc 1.100.0 (0ef1bc386 2026-11-09)
cargo 1.100.0 (3acc79c0c 2026-11-05)
```

`rustup show`:

```
Default host: x86_64-pc-windows-msvc
rustup home:  %USERPROFILE%\.rustup

installed toolchains
--------------------
stable-x86_64-pc-windows-msvc (active, default)
1.100-x86_64-pc-windows-msvc

active toolchain
----------------
name: stable-x86_64-pc-windows-msvc
active because: it's the default toolchain
installed targets:
  i686-pc-windows-msvc
  x86_64-pc-windows-msvc
```

`rustup target list --installed`:

```
i686-pc-windows-msvc
x86_64-pc-windows-msvc
```

Pfade (`where.exe`):

```
rustc:  %USERPROFILE%\.cargo\bin\rustc.exe
cargo:  %USERPROFILE%\.cargo\bin\cargo.exe
rustup: %USERPROFILE%\.cargo\bin\rustup.exe
```

### 1.3 C++/Windows Build Tools

- `cl.exe` ist **nicht** im `PATH`: `where.exe cl.exe` → `INFO: Could not find files for the given pattern(s).`; Aufruf `cl.exe` → `The term 'cl.exe' is not recognized ...`.
- Visual Studio per `vswhere.exe` (`%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe`): eine Installation `Visual Studio/17.14.45+37906.3`, `displayName: Visual Studio Community 2022`, `installationPath: C:\Program Files\Microsoft Visual Studio\2022\Community`, `productId: Microsoft.VisualStudio.Product.Community`, `isComplete: true`, `isLaunchable: true`.
- MSVC-Toolset vorhanden: `C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Tools\MSVC\14.44.35207`
- `cl.exe`-Dateien (gezielt gesucht):
  - `...\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\cl.exe`
  - `...\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x86\cl.exe`
  - `...\VC\Tools\MSVC\14.44.35207\bin\Hostx86\x64\cl.exe`
  - `...\VC\Tools\MSVC\14.44.35207\bin\Hostx86\x86\cl.exe`
- `link.exe` analog unter `...\bin\Hostx64\x64\link.exe` usw.
- `C:\Program Files\Microsoft Visual Studio\2022` enthält nur `Community`. Unter `%ProgramFiles(x86)%\Microsoft Visual Studio` liegen `18`, `Installer`, `Shared` (kein `2022`-Build-Tools-Verzeichnis unter x86).
- Windows SDK: `%ProgramFiles(x86)%\Windows Kits\10\Include` und `\Lib` enthalten jeweils nur `10.0.26100.0`.
- LLVM/clang im `PATH`: NICHT VERFÜGBAR / FEHLGESCHLAGEN
  - `clang`, `clang-cl`, `llvm-ar`, `lld-link`, `gcc`: `where.exe` → `INFO: Could not find files...`; Aufruf → `The term '...' is not recognized...`
  - In Visual Studio vorhanden unter `...\VC\Tools\Llvm\bin`: u. a. `clang-format.exe`, `clang-tidy.exe` (kein `clang.exe` in dieser Liste); außerdem Verzeichnisse `ARM64`, `bin`, `x64` unter `...\VC\Tools\Llvm`.
- CMake: `C:\Program Files\CMake\bin\cmake.exe`, `cmake version 4.4.4`. Ninja: NICHT VERFÜGBAR (`where.exe ninja` → nicht gefunden, Aufruf → nicht erkannt).

### 1.4 Node.js und Package Manager

```
node -v   → v26.14.0
npm -v    → 11.21.3
pnpm -v   → 12.21.0
bun -v    → NICHT VERFÜGBAR / FEHLGESCHLAGEN: The term 'bun' is not recognized as the name of a cmdlet, function, script file, or operable program.
yarn -v   → NICHT VERFÜGBAR / FEHLGESCHLAGEN: The term 'yarn' is not recognized ...
deno --version → NICHT VERFÜGBAR / FEHLGESCHLAGEN: The term 'deno' is not recognized ...
```

Pfade:

```
node: C:\Program Files\nodejs\node.exe
npm:  C:\Program Files\nodejs\npm ; C:\Program Files\nodejs\npm.cmd
pnpm: %LOCALAPPDATA%... (genau: %USERPROFILE%\AppData\Roaming\npm\pnpm ; ...\pnpm.cmd)
```

npm global (`npm list -g --depth=0`, Root `%USERPROFILE%\AppData\Roaming\npm`):

```
+-- @opencode/cli@2.5.1
+-- @vscode/vsce@4.0.0
+-- opencode-ai@1.19.5
+-- ovsx@1.2.0
`-- pnpm@12.21.0
```

### 1.5 Desktop- und Installer-Tools

**Tauri CLI: NICHT VERFÜGBAR / FEHLGESCHLAGEN**

```
cargo tauri --version → error: no such command: `tauri`
  help: a command with a similar name exists: `miri`
  help: view all installed commands with `cargo --list`
  help: find a package to install `tauri` with `cargo search cargo-tauri`
tauri --version (global) → The term 'tauri' is not recognized ...
cargo install --list → (leere Ausgabe)
```

**Microsoft Edge WebView2 Runtime: vorhanden**

Registry `HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`:

```
name            : Microsoft Edge WebView2 Runtime
pv              : 158.0.4370.61
location        : C:\Program Files (x86)\Microsoft\EdgeWebView\Application
```

Dateien: `C:\Program Files (x86)\Microsoft\EdgeWebView\Application\158.0.4370.61` vorhanden. Die HKLM- (64-bit) und HKCU-Schlüssel existieren nicht (`False`).

**NSIS: NICHT VERFÜGBAR / FEHLGESCHLAGEN**

```
where.exe makensis → INFO: Could not find files for the given pattern(s).
makensis -VERSION → The term 'makensis' is not recognized ...
Test-Path C:\Program Files (x86)\NSIS\makensis.exe → False
Test-Path C:\Program Files\NSIS\makensis.exe → False
Test-Path %LOCALAPPDATA%\Programs\NSIS\makensis.exe → False
```

**git / gh: vorhanden**

```
git version 2.56.1.windows.2
where git: C:\Program Files\Git\cmd\git.exe

gh version 2.106.1 (2026-12-04)
https://github.com/cli/cli/releases/tag/v2.106.1
where gh: C:\Program Files\GitHub CLI\gh.exe
```

`gh auth status` (Benutzername und Token redigiert, keine Tokenwerte):

```
github.com
  ✓ Logged in to github.com account [REDACTED] (keyring)
  - Active account: true
  - Git operations protocol: ssh
  - Token: [REDACTED]
  - Token scopes: 'admin:public_key', 'gist', 'read:org', 'repo'
```

---

## 2. Muse Code CLI – vollständige technische Analyse

### 2.1 Installationspfad, Binary-Typ, Version

```
where.exe muse → %LOCALAPPDATA%\Programs\muse\muse.cmd
Get-Command muse → Name: muse.cmd, CommandType: Application,
                 Path/Source: %LOCALAPPDATA%\Programs\muse\muse.cmd
muse --version → Muse Code 1.4.28 (1.4.28-R10562.1)   (ExitCode 0)
```

Installationsverzeichnis `%LOCALAPPDATA%\Programs\muse`:

```
.muse-channel            (12 Bytes)      Inhalt: muse-stable
.muse-launcher.ps1       (28194 Bytes)
.muse-release-info.json  (258 Bytes)
.muse-update-checked-at  (11 Bytes)
.muse-version            (16 Bytes)      Inhalt: 1.4.28-R10562.1
muse-bin-1.4.28-R10562.1.exe  (418904824 Bytes)
muse.cmd                 (176 Bytes)
```

`.muse-release-info.json` (keine Secrets):

```json
{"channel":"muse-stable","version":"1.4.28-R10562.1","manifest_url":"https://lookaside.facebook.com/lookaside/muse/download/?channel=muse&version=1.4.28-R10562.1&file=manifest.json","urgency":"none","notification_text":"","state":"public","min_version":null}
```

`muse.cmd` (vollständig, 176 Bytes):

```bat
@echo off
setlocal
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0.muse-launcher.ps1" %*
exit /b %ERRORLEVEL%
```

Binary-Typ: Kein direktes `.exe` im `PATH` und kein Node-Skript im `PATH`. Der Aufruf `muse ...` geht über `muse.cmd` → Windows PowerShell 5.1 → `.muse-launcher.ps1` → native Binary `muse-bin-1.4.28-R10562.1.exe` (418904824 Bytes). Der Launcher (erste 120 Zeilen gelesen) enthält u. a.:

- Channel-URL `https://api.meta.ai/muse-code/channels/$channel`, `launcher_url = 'https://api.meta.ai/muse-launcher.ps1'`, `auth_url = 'https://auth.meta.com'`, `download_host = 'lookaside.facebook.com'`, `launcher_version = '3'`, `user_agent = "muse-code/launcher-ps-$launcher_version"`, `version_pattern = '^[0-9]+\.[0-9]+\.[0-9]+-R[0-9]+(\.[0-9]+)?$'`, OAuth-`client_id` vorhanden (Wert hier redigiert: `[REDACTED]`).
- Credential-Pfadlogik: `$env:MUSE_AUTH_PATH`, sonst `$env:XDG_CONFIG_HOME` bzw. `%USERPROFILE%\.config`, daraus `muse\auth.json`.
- `Get-PlatformKey`: `aarch64_windows` bei `ARM64`, sonst `x86_windows`.

Praktische Konsequenz, die in den beiden Referenz-Adaptern behandelt wird (Abschnitt 3): Wer `muse` auf Windows spawnt, muss `.cmd` über `cmd.exe` ausführen oder den Launcher umgehen; Node kann eine `.cmd`-Shim nicht direkt spawnen.

Umgebungsvariablen im aktuellen Prozess (nur Namen; secret-ähnliche Werte redigiert):

```
MUSE_NO_AUTO_UPDATE=1
MUSE_RELEASE_INFO={"channel":"muse-stable","version":"1.4.28-R10562.1",...} (gekürzt)
MUSE_SESSION_ID=<UUID der laufenden Session>
MUSE_THREAD_ID=<UUID>
MUSE_TOOL_USE_ID=<id>
CLAUDE_CODE_TOOL_USE_ID=<id>
```

Keine `META_API_KEY`-/`ANTHROPIC_*`-Variable im Prozess gefunden (außer der obigen Liste keine Treffer).

`muse sandbox windows check` (ExitCode 0):

```
backend=windows_elevated
status=ready
runner_path=%LOCALAPPDATA%\Programs\muse\muse-bin-1.4.28-R10562.1.exe
runner_trusted=true
runner_version_matches=true
sandbox_users_ready=true
capabilities_ready=true
restricted_network_required=true
wfp_ready=true
```

### 2.2 `muse --help` (vollständig, ExitCode 0)

```
muse — interactive terminal coding agent

If no subcommand is given, options run the interactive TUI; pass a prompt to start
a session, or use a command below.

Usage: muse [OPTIONS] [PROMPT]
       muse [OPTIONS] <COMMAND>

Commands:
  resume           Resume a previous session (--last or <session-ref>)
  exec             Run one prompt non-interactively (headless)
  config           Validate enterprise configuration documents
  export           Export a session transcript to a file
  trace            Inspect a recorded session or run trace
  model-profile    Show what a model resolves to per knob and effort tier
  skills           List, inspect, enable, or disable skills
  voice            Transcribe an audio clip into text
  plugins          Validate and manage plugin bundles
  sandbox          Check or set up the OS sandbox
  schema           Export the MSP wire schema (JSON Schema or TypeScript)
  serve            Serve an MSP session host over stdio
  attach           Attach this terminal to a live session (--stdio = MSP bridge)
  acp              Serve the Agent Client Protocol to an editor over stdio
  session-message  List or send cross-session messages
  sessions         List the sessions running on this machine
  mcp              Manage MCP servers and OAuth login
  auth             Store provider API credentials
  login            Log in to a provider
  logout           Remove stored provider credentials
  usage            Show your subscription allowance
  init             Scaffold agent config in this workspace

Options:
  -h, --help
          Print help
  -V, --version
          Print version
      --agents <JSON>
          Supply one ephemeral agent-definition overlay
      --provider <MODE>
          Startup provider: echo, meta, or local (default: meta)
      --preset <NAME>
          Run a built-in preset: native-basic, miniswe, empty, ac_orch,
          openai-apply-patch
      --model <MODEL>
          Model id for non-echo providers
      --contributor-mode <on|off>
          Per-run contributor mode override (this run only; never persisted)
  -c, --config <KEY=VALUE>
          Set one setting for this run (repeatable; values are JSON). Secrets
          only as whole-value ${VAR}; unknown or clashing keys refuse the run.
      --reasoning-effort <EFFORT>
          Reasoning effort: none|minimal|low|medium|high|xhigh|max|ultra
          (default: high, or Meta's top served tier up to max; interactive
          sessions default to high on Anthropic models that take effort and to
          none on other providers; alias: --effort)
      --base-url <URL>
          Override the Meta provider base URL
      --image <PATH>
          Attach a local image file to the next submitted prompt
      --workspace <PATH>
          Register policy-gated workspace tools rooted at PATH
  -w, --worktree [<MODE>]
          Session Git worktree: off|create|existing; a bare -w means create
          (default: off)
      --worktree-base <REF>
          Base ref for --worktree create (default: HEAD)
      --worktree-existing <PATH>
          Existing worktree path for --worktree existing
      --parallel-tool-calls
          Enable Meta API parallel tool calls
      --no-parallel-tool-calls
          Disable Meta API parallel tool calls
      --subagent-worktree-isolation
          Compatibility flag; capability defaults on. Only an affirmative
          per-child request asks for isolation; omission stays shared. Requests
          may reject when capability, provider, or Git prerequisites are
          unavailable.
      --approval-mode <MODE>
          Tool approval mode: untrusted|on-request|never (default: on-request)
      --permission-profile <ID>
          Select a named permission profile for this session.
      --approval-judge <off|on>
          LLM approval judge for Prompt-bound calls (default: on)
      --no-session-log
          Do not persist session event logs to disk
      --echo-delay-ms <MS>
          Deterministic echo reply delay (echo provider only)

Safety (approval and the sandbox are ON by default):
      --yolo
          Disable approval and sandbox, trust this workspace, enable async
          questions (this run)
      --disable-request-user-input
          Withhold request_user_input for this run
      --trust-workspace
          Trust this workspace for this run (load its skills and rules); does
          not save trust
      --disable-approval
          Disable tool approval prompts for this workspace run
      --disable-sandbox
          Disable shell filesystem/network sandboxing for this run
      --sandbox-network <MODE>
          Sandbox network mode: restricted|enabled|proxy-only (default:
          proxy-only)
      --disable-write
          Disable non-shell workspace filesystem writes
      --disable-shell
          Disable workspace shell execution
      --enable-shell-tool
          Use the legacy shell tool instead of the managed platform shell

Run `muse <command> --help` for command-specific options.
```

### 2.3 Subcommand-Hilfen (relevante vollständig, übrige mit Usage-Zeilen)

#### `muse exec --help` (vollständig, ExitCode 0)

```
muse exec — run one prompt non-interactively (headless)

Usage: muse exec [OPTIONS] [PROMPT]

Options:
      --json
          Emit machine-readable JSONL events on stdout
      --prompt-file <PATH>
          Read the prompt from a file instead of an argument
      --api-key-stdin
          Read the provider API key from stdin
      --provider <MODE>
          Startup provider: echo or meta (default: meta)
      --preset <NAME>
          Run a built-in preset: native-basic, miniswe, empty, ac_orch,
          openai-apply-patch
      --permission-profile <ID>
          Select a named permission profile for this session.
      --model <ID>
          Model id for non-echo providers
      --list-models
          List discoverable model IDs for the selected provider and exit
      --contributor-mode <on|off>
          Per-run contributor mode override (this run only; never persisted)
  -c, --config <KEY=VALUE>
          Set one setting for this run (repeatable; values are JSON). Secrets
          only as whole-value ${VAR}; unknown or clashing keys refuse the run.
      --reasoning-effort <EFFORT>
          Reasoning effort: none|minimal|low|medium|high|xhigh|max|ultra
          (default: high, or Meta's top served tier up to max; interactive
          sessions default to high on Anthropic models that take effort and to
          none on other providers; alias: --effort)
      --parallel-tool-calls / --no-parallel-tool-calls
      --base-url <URL>
      --image <PATH>  (repeatable)
      --workspace <PATH>
  -w, --worktree [<MODE>]   off|create|existing;  --worktree-base <REF>;  --worktree-existing <PATH>
      --context-compaction-strategy <ID>  summary-preserved-suffix/v1, prefix-extension-summary/v1, prefix-extension-inventory-summary/v1
      --context-compaction-soft-threshold <FRAC>
      --context-compaction-hard-threshold <FRAC>
      --output-schema <FILE>  (meta provider only)
      --max-model-steps <N>
      --max-tool-output-bytes <N>  (0 or >=9)
      --session-id <UUID>  Use a specific session id
      --allow-workspace-switch
      --user-input-auto-resolve
      --subagent-worktree-isolation
      --disable-web-tools
      --disable-reminders
      --disable-request-user-input
      --no-foreign-personal-context
      --no-session-log
      --approval-mode <MODE>  untrusted|on-request|never (default: on-request)
      --approval-judge <off|on> (default: on)
  -h, --help
Safety: --yolo, --trust-workspace, --disable-approval, --disable-sandbox,
        --sandbox-network <MODE> (default: proxy-only), --disable-write,
        --disable-shell, --enable-shell-tool
```

#### `muse serve --help` (vollständig, ExitCode 0)

```
muse serve — serve an MSP session host over stdio

Usage: muse serve [--provider <PROVIDER>] [--model <MODEL>] [--preset <PRESET>] [OPTIONS]

The client owns this process's stdin and stdout and is its only
connection, unless `--enable-attach` also opens a per-host attach
socket. Sandbox posture and session durability are constructed
here and apply to every session the host loads; neither is negotiable
over the wire, except on a host that lets each session choose its own
posture up to managed policy (the session-posture allowance below, or
`--per-session`), where the posture flags set only the default. With
`--listen` the same binary serves a multi-client socket daemon instead,
and each session chooses its trust under the ceiling. Approval mode is the
other way round — it is selected on the wire, so there is no approval flag
here.

Options:
  -h, --help
      --no-session-log  Use memory-only sessions
      --per-session     Serve this connection from a fresh host of its own ...
                        (not with --listen, --join, --no-session-log or --trust-workspace)
  -c, --config <KEY=VALUE>

Provider selection (this process only; never rewrites settings):
      --preset <PRESET>  native-basic|miniswe|empty|ac_orch|openai-apply-patch
      --provider <PROVIDER>  echo, meta, or local (default: from settings, else meta)
      --model <MODEL>
      --contributor-mode <on|off>
      --disable-request-user-input

Sandbox posture (fixed for the host's lifetime; only the default where each session may choose its own):
      --disable-sandbox
      --sandbox-network <MODE>  (default: proxy-only)
      --disable-write
      --disable-shell
      --trust-workspace

Socket daemon (multi-client):
      --listen [unix:<PATH>]
      --allow-workspace-trust   (requires --listen)
      --enable-attach           (stdio serve only)
      --vacate-on-upgrade       (requires --listen)
      --allow-session-posture   (requires --listen)
      --join
      --client-started          (requires --listen)

Examples:
  muse serve --provider meta
  muse serve --model <MODEL>
  muse serve --provider meta --model <MODEL>
  muse serve --preset native-basic
```

#### `muse acp --help` (vollständig, ExitCode 0)

```
muse acp — serve the Agent Client Protocol (ACP v1) to an editor over stdio

Usage: muse acp [--provider <PROVIDER>] [--model <MODEL>] [OPTIONS]

The editor launches this process and owns its stdin and stdout, which carry
ACP messages only. Sandbox posture and session durability are constructed here
and apply to every session; approval mode is chosen per session with the
editor's mode selector, so there is no approval flag here.

Options:
  -h, --help
      --no-session-log
  -c, --config <KEY=VALUE>
      --preset <PRESET>
      --provider <PROVIDER>  echo, meta, or local
      --model <MODEL>
      --contributor-mode <on|off>
      --disable-request-user-input
      --disable-sandbox
      --sandbox-network <MODE> (default: proxy-only)
      --disable-write
      --disable-shell
      --trust-workspace
```

#### Übrige Subcommands (Usage-Zeilen, jeweils ExitCode 0)

```
muse resume [--last] [<session-ref>]   <session-ref> = session UUID oder Session Name;
                                        ohne Argument: Session-Picker; Root-Optionen beidseitig möglich
muse attach <session-ref> [OPTIONS]    Terminal an laufende Session; nicht-laufende Session verweigert
  muse attach --stdio <SESSION_ID> [-- <serve flags>]   MSP-Bytes über stdin/stdout, beginnt mit client initialize
muse schema generate-json-schema --out DIR [--experimental]
muse schema generate-ts --out DIR [--experimental]
  -> "Both exports are offline and instant: the bundles are precomputed at build time"
muse model-profile show <model> [--effort <tier>]   tier: none|minimal|low|medium|high|xhigh|max|ultra
muse sessions --json [--watch]         {"sessions":[...]} mit sessionId,name,workspaceLabel,openedBy,binaryVersion,attachable[,sideOf]
muse session-message list [--json]
muse session-message send --target <uuid|name> [--in-reply-to <token>] [--display-context <json>] [--json] < body
muse mcp login <server> [--oauth-client-id <ID>] [--scope <SCOPE>]... [--headless] [--callback-port <PORT>]
muse mcp logout <server> | list [--user|--project] [--json] | get <name> [--json]
muse mcp add <name> --url <URL> [--bearer-token-env-var VAR] [-H "K: V"]... [--user|--project]
muse mcp add <name> [--env-var NAME]... [-e KEY=VALUE]... [--user|--project] -- <command> [args]...
muse mcp add-json <name> '<json>' [--user|--project] | remove <name> [--user|--project]
muse config validate --plane <defaults|policy> --file <path>
muse config status [--json]
muse trace inspect [--fixture|--session-log|--run-log|--task-log] [--run-id <uuid>|--all-runs|--causal]
                   [--render-mode compact|default|verbose] [--format text|json] [--max-text-bytes <N>] [--include-positions]
muse export [--session <id|path>] [--last] [--out <file>] [--redacted]
  -> export_schema_version 1; ohne --out: trajectory-<timestamp>.json, stdout = genau eine Zeile (absoluter Pfad)
muse skills list|inspect|enable|disable|user-only|validate|install|import|update|uninstall  (mit --json, --workspace, --trust-workspace)
muse plugins install|list|inspect|approve|reject|enable|disable|update|remove|validate|marketplace ... (mit --json)
muse sandbox windows check | muse sandbox windows setup
muse auth set [--provider <PROVIDER>] --api-key-stdin
muse login     "Log in with your Meta account: approve a code in your browser. META_API_KEY always takes priority over the account login."
muse logout    Remove stored provider credentials
muse usage [--json]
muse voice transcribe <audio>
muse init [--dry-run] [--force]
```

`muse attach --stdio --help` (ExitCodes: 0 normal; 1 kein Host/stdio-Fehler/erster Frame keine Request; 2 Usage; 4 Session von Host ohne Attach-Endpunkt; 143/130 nach SIGTERM/SIGINT):

```
muse attach — connect stdin and stdout to the host of a session
Usage: muse attach --stdio <SESSION_ID> [-- <serve flags>]
Joins the host that holds the session ... Stdin and stdout then carry MSP bytes
unchanged, beginning with the client's own `initialize`; diagnostics go to stderr.
```

### 2.4 Modell- und Effort-Steuerung

CLI-Flags (Root und `exec`, identisch):

- Modell: `--model <MODEL>` bzw. `exec --model <ID>`; Provider: `--provider <echo|meta|local>` (Root-Default `meta`, `exec`-Hilfe-Default `meta`, Optionen dort `echo` oder `meta`); Preset: `--preset <native-basic|miniswe|empty|ac_orch|openai-apply-patch>`; Per-Run-Config: `-c/--config KEY=VALUE` (Werte JSON, Secrets nur als `${VAR}`, unbekannte/clashende Keys verweigern den Lauf).
- Effort: `--reasoning-effort <none|minimal|low|medium|high|xhigh|max|ultra>`, Alias `--effort`. Hilfe-Text: „default: high, or Meta's top served tier up to max; interactive sessions default to high on Anthropic models that take effort and to none on other providers".
- `muse model-profile show <model> [--effort <tier>]` zeigt die Auflösung je Knopf (beobachtet für `muse-ember-1.1`, `muse-spark-1.3`, `muse-wonder-1.0`, jeweils ExitCode 0):

```
model:  muse-ember-1.1
effort: (none — a lane that seeds no startup effort)

base_instructions_variant  full
measured_tuning_cell       true
plugin_text_variant        exact-minimal-literal-tests
default_reasoning_effort   high
```

`muse-spark-1.3` weicht ab: `measured_tuning_cell false`, `plugin_text_variant stock`, sonst gleich. Mit `--effort max` bleibt `default_reasoning_effort high` (der Knopf ist laut Ausgabe `startupFixed`).

Modell-Listen (exakt beobachtet):

```
muse exec --list-models
→ muse-wonder-1.0
  muse-ember-1.1
  muse-ember-1.0
  muse-spark-1.3
  muse-spark-1.3-contributor
  muse-spark-1.2
  muse-spark-1.2-contributor
  ExitCode 0

muse exec --provider echo --list-models
→ stderr: provider echo has no model catalog   ExitCode 1

muse exec --provider local --list-models
→ stderr: Local models are disabled. Enable the local_models experiment and restart TBH.   ExitCode 1
```

MSP `model/list` (über `muse serve`, siehe 2.7) liefert 7 Zeilen mit `providerId:"meta"`, `profileId:"tbh"`, `source:"providerCatalog"`, `variants:"unknown"` für alle Zeilen, `contextLimit:1007997`, `outputLimit:128000`, `isDefault:true` nur für `muse-spark-1.3-contributor`. Release-Daten: wonder `2026-10-12`, ember-1.1 `2026-10-08`, ember-1.0 `2026-10-01`, spark-1.3/-contributor `2026-09-02`, spark-1.2/-contributor `2026-08-05`. Kosten nur bei wonder (`input "4"`, `output "20"`, `cached "0.2"`, `currency "USD"`) und spark-1.3 (`"1.25"/"4.25"/"0.15"`) gesetzt, sonst `null`; contributor-Zeilen haben `cost {"cached":"0.002","input":"0.10","output":"0.20"}` und `description:"Discounted tokens: your content, including inter-session messages, may be used for product improvement."`.

Lokale Katalogdatei `%USERPROFILE%\.local\share\muse\model-catalog\6d657461__p746268.json` (9176 Bytes): Top-Level-Keys `credential_generation, profile_id, provider_id, rows, schema_version, source`; Werte `provider_id=meta`, `profile_id=tbh`, `source=provider_catalog`, `schema_version=3`, `rows=8`. Row-Keys: `background_agent_model, context_limit, cost, description, display_label, display_order, is_current, is_default, model_id, output_limit, profile_id, provider_id, reasoning_effort_variants, release_date, roles, supports_3d_generation, supports_image_generation, supports_video, visibility`. Die 8. Zeile `muse-image-1.0` (`display_label Muse Image`) fehlt in `--list-models` und in MSP `model/list`. `default_reasoning_effort`/`variants` in den Rows leer (beobachtet).

Wichtige Einschränkung (beobachtet, siehe Testlauf 2.6): `--reasoning-effort none` wird mit Provider `meta` abgelehnt.

Settings-Datei (siehe 2.5) setzt aktuell `model_reasoning_efforts.muse-ember-1.1 = "max"`.

### 2.5 Konfiguration: Speicherorte und Schema (Werte redigiert)

Existenz (Kandidaten):

```
%USERPROFILE%\.muse                 False
%USERPROFILE%\.config\muse          True
%USERPROFILE%\.local\share\muse     True
%APPDATA%\muse / %LOCALAPPDATA%\muse False
%USERPROFILE%\.Muse.json            False
```

`%USERPROFILE%\.config\muse` (Namen + Größen):

```
.settings.json.lock (0)  .auth.json.lock (0)  .trust.json.lock (0)
auth.json (668)  settings.json (197)  trust.json (314)
```

`settings.json` – Schlüssel, Typen, nicht-geheime Werte (exakt):

```json
{
  "schema_version": 1,
  "provider": "meta",
  "model": "muse-ember-1.1",
  "model_reasoning_efforts": { "muse-ember-1.1": "max" },
  "tui": { "foreign_context_notice_shown": true }
}
```

`auth.json` – nur Schlüssel/Typen, Secret-Werte redigiert:

```
schema_version: number = 1
providers.meta.access_token: string = [REDACTED]
providers.meta.api_base_url: string = "https://api.meta.ai/v1"
providers.meta.api_key: string = [REDACTED]
providers.meta.mechanism: string = "oauth"
providers.meta.obtained_via: string = "device_code"
providers.meta.subs_active: bool = False
providers.meta.user_email: string = [REDACTED]
providers.meta.user_full_name: string = [REDACTED]
```

`trust.json` – Schema: `schema_version: 1`, `projects: { "<<absoluter Pfad>>": { "decision": "trusted" } }` (drei Einträge beobachtet, Pfade hier redigiert).

`%USERPROFILE%\.local\share\muse` (Top-Level-Namen): `feature-config`, `local-tracing`, `model-catalog`, `plugins`, `sessions`, `skills`, `serve-exit.jsonl` (1293 Bytes), `session-index.db` (978944 Bytes) + `-shm`/`-wal`, `tui-history.jsonl` (26186 Bytes). `sessions` enthält `2026` (Datums-Hierarchie) plus interne Marker-Dateien. `model-catalog` enthält neben der Katalogdatei eine `.credential`-Datei (32 Bytes, Inhalt nicht gelesen) und Lock-Dateien.

`muse config status --json` (ExitCode 0, Enterprise-Pläne):

```json
{
  "generation": "sha256:0084f3e031bf5351c54108d00ff495f991b757b940fe6554f178495ab530a4a5",
  "pinned_at": "runtime_open",
  "schema_version": 1,
  "sources": [
    {"plane": "defaults", "source_class": "system_file", "state": "absent"},
    {"plane": "policy", "source_class": "system_file", "state": "absent"},
    {"plane": "defaults", "source_class": "windows_machine_policy", "state": "absent"},
    {"plane": "policy", "source_class": "windows_machine_policy", "state": "absent"}
  ]
}
```

`muse usage --json` → `{"allowance":null,"hint":null,"reason":"no_allowance","schemaVersion":1}` (ExitCode 0).
`muse sessions --json` zum Beobachtungszeitpunkt → `{"sessions":[]}` (ExitCode 0; die laufende T3-Session war dort nicht gelistet).
`muse mcp list` → `no MCP servers`; `muse mcp list --json` → `{"servers":[]}` (ExitCode 0). Die CLI-Hilfen sagen: „Secret values are always masked; only names are shown." Projekt-MCP (`--project`) schreibt `<repository root>/.mcp.json` und verweigert außerhalb eines Repos bzw. literale secret-ähnliche Werte.

### 2.6 Programmatische Steuerung, Streaming, Session-Verhalten

Beobachtete Modi:

- **Headless `exec`:** ein Prompt, kein interaktives TUI. Ohne `--json` schreibt der finale Antworttext auf stdout (Echo-Test: stdout exakt `echo: Antworte nur mit OK`, ExitCode 0). Mit `--json`: JSONL-Events auf stdout, Diagnosen auf stderr.
- **MSP-Host `serve`:** JSON-RPC 2.0 über stdio (line-delimited, siehe 2.7), optional Socket-Daemon mit `--listen`, `--join`, `--per-session`, `--enable-attach`, Per-Session-Posture mit `--allow-session-posture`.
- **ACP-Host `acp`:** Agent Client Protocol v1 über stdio.
- **Bridge:** `muse attach --stdio <SESSION_ID>` leitet stdio unverändert zum Session-Host.
- Session-IDs: UUIDv7. `exec --session-id <UUID>` erlaubt eine explizite ID; MSP `commandId` ist Pflicht und muss clientseitig UUIDv7 sein („The server never mints one" für `session/start`); `turn/start` leitet die `turnId` aus der `commandId` ab.
- Resume: CLI `muse resume [--last|<session-ref>]`; MSP `session/resume`, `session/fork`, `session/sideChat`, `session/read`, `session/list`, `view/page`, `view/subscribe`.
- Working Directory: CLI `--workspace <PATH>` / CWD-Default mit stderr-Zeile `muse: workspace root: <Pfad> (cwd default)`; MSP `session/start.workspaceRoot(s)` und `turn/start.workspaceRoots`.
- System-/Developer-Prompts: MSP `SessionConfig.developerPrompt` nur auf `session/start`/`session/resume` („Developer instructions for this session only ... A nonblank value replaces the settings-derived developer instructions"). MCP pro Session: `SessionConfig.mcpServers` (stdio oder streamableHttp, siehe MSP-Typen in 2.8).
- Permission/Sandbox (CLI): `--approval-mode untrusted|on-request|never`, `--permission-profile <ID>`, `--approval-judge on|off`, `--yolo`, `--disable-approval`, `--disable-sandbox`, `--sandbox-network restricted|enabled|proxy-only`, `--disable-write`, `--disable-shell`, `--trust-workspace`, `--disable-request-user-input`. Ohne `--trust-workspace` (beobachtet): `muse: Agent delegation: auto unavailable: workspace is untrusted.` und `muse: warning: project MCP servers from .mcp.json, if any, are not loaded because the workspace is untrusted; restart with --trust-workspace to load them`.
- Permission/Sandbox (MSP): Approval-Mode wird auf der Wire gewählt (`session/start.approvalMode`, `session/setApprovalMode`); Sandbox-Posture wird beim Host-Start fixiert (`serve`/`acp`-Flags), bei Daemon/Per-Session nur als Default bis zur Policy-Grenze.

#### Minimale Testläufe (exakt beobachtet)

**Fehlschlag mit Effort `none`:** `muse exec --json --reasoning-effort none --model muse-ember-1.1 "Antworte nur mit OK"`

```
ExitCode=2, Dauer 274 ms
stdout: 0 Bytes
stderr (erste Zeile der Binary):
  --reasoning-effort none is not supported with --provider meta; choose minimal|low|medium|high|xhigh|max|ultra
stderr danach: vollständige Root-Hilfe (11236 Bytes gesamt in der PowerShell-Umleitung inkl. PowerShell-Wrapperzeilen)
```

**Erfolg:** `muse exec --json --reasoning-effort minimal --model muse-ember-1.1 "Antworte nur mit OK"` (cwd = aktuelles Verzeichnis, ExitCode 0, Dauer 6560 ms)

- stdout: 31644 Bytes, 22 JSONL-Zeilen. Jede Zeile ist ein eigenständiges JSON-Objekt mit `schema_version`, `id`, `stream{kind,id}`, `sequence`, `recorded_at`, `record_type`, `durability`, `causation_id`, `payload_type`, `payload_schema_version`, `payload`.
- stderr: 1748 Bytes in der PowerShell-Umleitung; der von der Binary geschriebene Teil lautet:

```
muse: workspace root: %USERPROFILE%\Documents\Muse-code-Teams (cwd default)
muse: Skills: 61 loaded · 1 warning
muse:   `skills_catalog` was trimmed to fit its size limit (32 KB): 32 descriptions compacted, 0 skill ids omitted
muse:   Run `muse skills list --source all` for full diagnostics.
muse: Agent delegation: auto unavailable: workspace is untrusted.
muse: warning: project MCP servers from .mcp.json, if any, are not loaded because the workspace is untrusted; restart
with --trust-workspace to load them
```

Hinweis zur Beobachtung: Läuft `muse` über `muse.cmd` unter Windows PowerShell 5.1, rahmt PowerShell die erste stderr-Zeile zusätzlich mit `muse.cmd : ...` + `CategoryInfo: NotSpecified: (..., RemoteException` + `FullyQualifiedErrorId: NativeCommandError`. stdout ist davon nicht betroffen (saubere JSON-Zeilen). Wer stdout/stderr über `cmd.exe`/Node spawnt, sieht diese PowerShell-Rahmung nicht.

Event-Folge des Meta-Laufs (22 Zeilen, `Nr stream payload_type → payload.kind`):

```
 1 session    runtime.command.accepted     command_accepted
 2 session    session.run.linked           session_run_linked
 3 session    run.model.configured         run_model_configured   (model_id muse-ember-1.1, provider_id meta, profile_id tbh, source startup)
 4 session    turn.input.user              turn_input_user      (prompt "Antworte nur mit OK")
 5 session    run.lifecycle.started        run_started
 6 session    task.stream.linked           task_stream_linked
 7-11 session task.lifecycle.proposed/accepted/side_effect_intent/started/status (task_kind model.meta.response)
12 session    run.output.delta             run_output_delta     (text "OK")
13 session    task.lifecycle.status        task_lifecycle       (error_kind stream_succeeded; details mit request_id/response_id, Zeitmessungen)
14 session    task.lifecycle.completed     task_lifecycle
15-20 session Task-Kette reminder.agent.goal-reminder (proposed/accepted/side_effect_intent/started/completed)
 1 exec.usage run.usage                    run_usage            (s. u.)
21 session    run.terminal.completed       run_terminal         (terminal "completed", text "OK", reason null)
```

Exakte Schlüsselzeilen (IDs der Test-Session):

```json
{"schema_version":1,"id":"01a264b1-53a4-7642-acc2-d47b42e7eab7","stream":{"kind":"session","id":"01a264b1-5097-7f91-8456-c86c6db013fe"},"sequence":1,"recorded_at":1796985672612442,"record_type":"reconciliation","durability":"durable","causation_id":"01a264b1-5394-7f22-afe5-8907026a9c2f","payload_type":"runtime.command.accepted","payload_schema_version":1,"payload":{"client_id":null,"command_id":"01a264b1-5394-7f22-afe5-8907026a9c2f","command_kind":"turn.submit","kind":"command_accepted"}}
{"schema_version":1,"id":"01a264b1-5f58-7b33-8b27-1867d7dd0a43","stream":{"kind":"session","id":"01a264b1-5097-7f91-8456-c86c6db013fe"},"sequence":12,"recorded_at":1796985675608650,"record_type":"status","durability":"ephemeral","causation_id":"01a264b1-5394-7f22-afe5-8907026a9c2f","payload_type":"run.output.delta","payload_schema_version":1,"payload":{"command_id":"01a264b1-5394-7f22-afe5-8907026a9c2f","kind":"run_output_delta","run_stream":{"id":"01a264b1-5394-7f22-afe5-8907026a9c2f","kind":"run"},"text":"OK"}}
{"schema_version":1,"id":"01a264b1-6592-73c0-9db4-48f753fa52b4","stream":{"kind":"exec.usage","id":"01a264b1-5097-7f91-8456-c86c6db013fe"},"sequence":1,"recorded_at":1796985677202720,"record_type":"status","durability":"ephemeral","causation_id":"01a264b1-5394-7f22-afe5-8907026a9c2f","payload_type":"run.usage","payload_schema_version":1,"payload":{"allowance":null,"calls":1,"cancelled_calls":0,"children_included":false,"command_id":"01a264b1-5394-7f22-afe5-8907026a9c2f","completed_calls":1,"failed_calls":0,"kind":"run_usage","models":[{"cached_tokens":0,"calls":1,"input_tokens":35934,"model":"muse-ember-1.1","output_tokens":13,"reasoning_tokens":3}],"run_stream":{"id":"01a264b1-5394-7f22-afe5-8907026a9c2f","kind":"run"}}}
{"schema_version":1,"id":"01a264b1-6592-7991-9516-7310626ec565","stream":{"kind":"session","id":"01a264b1-5097-7f91-8456-c86c6db013fe"},"sequence":21,"recorded_at":1796985677202720,"record_type":"event","durability":"durable","causation_id":"01a264b1-5394-7f22-afe5-8907026a9c2f","payload_type":"run.terminal.completed","payload_schema_version":1,"payload":{"command_id":"01a264b1-5394-7f22-afe5-8907026a9c2f","kind":"run_terminal","reason":null,"run_stream":{"id":"01a264b1-5394-7f22-afe5-8907026a9c2f","kind":"run"},"terminal":"completed","text":"OK"}}
```

**Echo-Gegenprobe:** `muse exec --json --provider echo "Antworte nur mit OK"` → ExitCode 0, stdout 25638 Bytes / 19 Zeilen, gleiches Envelope; Unterschied: `run.output.delta.text = "echo: Antworte nur mit OK"`, keine `run.model.configured`-Zeile, `run.usage.models[0] = {"cached_tokens":0,"calls":1,"input_tokens":0,"model":null,"output_tokens":0,"reasoning_tokens":0}`. Ohne `--json` (Echo): stdout exakt `echo: Antworte nur mit OK` + newline, ExitCode 0.

### 2.7 MSP über `muse serve` – Framing und Live-Probe

Schema-Export (beobachtet, offline):

```
muse schema generate-json-schema --out <DIR> → wrote manifest.json, msp.schema.json (stable surface), ExitCode 0
  manifest.json (50 Bytes): {"experimental":false,"schemaVersion":1}
  msp.schema.json: 491984 Bytes, Top-Level-Keys $defs,$schema,capabilities,compatibilityEpoch,description,errors,methods,notifications,requests,reserved
  $defs: 426 Definitionen; compatibilityEpoch: 0
muse schema generate-ts --out <DIR> → wrote msp.d.ts (stable surface), 319467 Bytes, ExitCode 0
  Kopf: // Muse Session Protocol (MSP) v1 TypeScript declarations. STABLE surface only; Generated by tbh-protocol (spec 206)... Do not edit by hand.
```

Framing-Probe: Direkter Spawn der Binary (`muse-bin-1.4.28-R10562.1.exe serve --provider echo --no-session-log`, kein PTY, Pipes für stdin/stdout/stderr, cwd = Workspace). Gesendet wurden JSON-RPC-Zeilen mit `\r\n` (Antwort kam). Ergebnis:

- Request (Client → Host), eine JSON-Zeile pro Nachricht:

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"clientInfo":{"name":"discovery_probe","version":"0.1","title":"Discovery Probe"},"capabilities":{}}}
```

- Response (Host → Client), eine JSON-Zeile, LF-terminiert, Keys sortiert (`id` vor `jsonrpc` vor `result`; `museHome` hier redigiert):

```json
{"id":1,"jsonrpc":"2.0","result":{"experimentalApi":false,"grantedCapabilities":[],"museHome":"%USERPROFILE%\\.local\\share\\muse","platformFamily":"windows","platformOs":"windows","sandboxAvailability":"available","schema":{"compatibilityEpoch":0,"experimentalFingerprint":"sha256:1ba3f8029685a56a7c39c2154bc03a19806cf2849b9bf3896c0257baaf134ba4","fingerprint":"sha256:ae5eb5f0dea7d3019da71f157f9e703120d4d43648fdd367bef9d15218e21ed5","version":1},"serverInfo":{"name":"muse","version":"1.4.28"},"sessionDurability":"ephemeral","userAgent":"muse-build/1.4.28 (serve; windows-x86_64; build 6e0a20b82fdab9e08ea5fa21cb894d1ef1d7e14c)"}}
```

- Danach Notification `{"jsonrpc":"2.0","method":"initialized","params":{}}`, dann `model/list` (id 2) mit der in 2.4 beschriebenen Antwort. Beim Schließen von stdin: stderr exakt `muse serve: exit reason recorded: stdin_closed`, ExitCode 0. stdout enthielt danach keine weiteren Zeilen. `sessionDurability:"ephemeral"` folgte aus `--no-session-log`.

Volle Turn-Probe (Echo-Provider, `--no-session-log`, UUIDv7 abgeleitet aus Python `uuid.uuid7()`):

Gesendet:

```json
{"jsonrpc":"2.0","id":103,"method":"session/start","params":{"commandId":"<uuidv7>","sessionId":"<uuidv7>","workspaceRoot":"%USERPROFILE%\\Documents\\Muse-code-Teams","approvalMode":"onRequest"}}
{"jsonrpc":"2.0","id":104,"method":"turn/start","params":{"commandId":"<uuidv7>","sessionId":"<uuidv7>","input":[{"type":"text","text":"Antworte nur mit OK"}],"reasoningEffort":"minimal"}}
{"jsonrpc":"2.0","id":105,"method":"session/list","params":{}}
```

Empfangene Reihenfolge (Methoden; Requests nur bei `approval/request` bzw. `userInput/request` vom Host):

```
session/started            (Notification, vor der session/start-Antwort)
session/approvalModeChanged
  id=103 result             {session:{sessionId, providerId:"echo", workspaceRoot, status:"idle", turnCount:0, approvalMode:{mode:"onRequest",source:"startup"}}, viewCursor:"pending:seam-c-session-view-fold"}
  id=104 result             {commandId, disposition:"started", startedNewTurn:true, status:"accepted", turnId:<==commandId>}
session/statusChanged      status "running"
turn/started               {commandId, sessionId, turnId, sourceRange, viewCursor}
item/completed             item.kind "userMessage", text "Antworte nur mit OK"
item/started               item.kind "agentMessage", messagePhase "finalAnswer", status "inProgress", text ""
item/delta                 {delta:"echo: Antworte nur mit OK", field:"text", itemId, sessionId, viewCursor}
session/tokenUsage         {promptTokens:0,totalTokens:0,usage:{cachedTokens:0,inputTokens:0,outputTokens:0,reasoningTokens:0},cumulative:{...0},modelId:null,durationMs:2}
session/contextUsage       {pressure:"normal",usedTokens:13,windowTokens:1007997}
item/completed             item.kind "agentMessage", revision 2, status "completed", text "echo: Antworte nur mit OK"
turn/foregroundCompleted   {blockingAgents:["goal-reminder"], turnId, ...}
item/started               item.kind "reminderChild", reminderAgentId "goal-reminder", blocking true
item/completed             reminderChild completed
session/statusChanged      status "idle"
turn/completed             {terminal:"completed", durationMs:80, timeToFirstTokenMs:33, turnId, viewCursor} (kein usage-Feld in dieser Echo-Antwort)
  id=105 result             {nextCursor:null, sessions:[...]}  (enthält alle Maschinen-Sessions mit sessionId,title,firstUserPrompt,path,workspaceRoot,providerId,modelId,status,kind — Inhalte hier absichtlich nicht wiedergegeben)
```

Jede Notification trägt zusätzlich `emittedAtMs` (Epoch-ms). Request-Antworten tragen kein `emittedAtMs`. `viewCursor`-Werte sind opake Strings der Form `v13:<sessionId>:<n>` bzw. `...:<n>.<m>` für Deltas.

### 2.8 MSP-Wire-Schema (Kern-Interfaces aus `msp.d.ts` / `msp.schema.json`)

Methoden (72, aus `methods`): `initialize`, `session/start|resume|fork|sideChat|list|read|rename|leave|compact|setModel|setReasoningEffort|setApprovalMode|userShell|declareExternalWait|clearExternalWait`, `turn/start|steer|interrupt|cancel|unqueue`, `model/list|complete|cancel`, `view/subscribe|unsubscribe|page`, `item/readOutput`, `approval/decide|listPending`, `userInput/answer|cancel|clarify|interrupt`, `subagent/list|readResult|sendMessage|followupTask|interrupt|stop|resume|reopen|close`, `task/list|background|stop|stopAll`, `workflow/cancel|pause|resume|childControl`, `goal/set|edit|pause|resume|clear`, `skill/list|setActivation|import`, `hook/list`, `plugin/list|install|marketplaceAdd|marketplaceRemove|marketplaceUpdate`, `usage/read`, `feedback/submit`, `recap/request|cancel`, `media/upload`, `computerUseSettings/read|update`, `computerUseSetup/read|start|check`.

Server-Requests (Host → Client, `requests`): nur `approval/request`, `userInput/request`.

Notifications (Host → alle verbundenen Clients, `notifications`): `initialized`, `session/started|closed|leaveCompleted|listChanged|statusChanged|modelChanged|reasoningEffortChanged|approvalModeChanged|tokenUsage|contextUsage|nameChanged|branchChanged|goalChanged|todoListChanged|viewHealthChanged|modelRouteUnserved`, `turn/started|completed|foregroundCompleted|retracted|retryScheduled|modelRetryScheduled|modelAttemptStarted|unqueued`, `item/started|updated|completed|delta`, `view/gap`, `approval/requested|updated|reviewing|resolved`, `userInput/requested|settled|engaged`, `usage/changed`, `skill/changed`, `plugin/changed|marketplaceChanged`, `recap/completed`, `model/completed`, `computerUseSetup/changed`, `monitor/inboxItemAdmitted|inboxItemDrained|inboxItemVoided`.

Capabilities (`capabilities.grantable`): `userShell`, `sessionMcp`, `sessionListStream`, `feedback`, `computerUseSetup`, `computerUseHostSetup`, `sessionRename`. Reserviert: `rawLog` (#13929), `mxp` (#38644).

Kern-Typen (Kurzform, Felder exakt aus dem Export):

```ts
export type JsonRpcVersion = "2.0";
export type RequestId = number | string;
export interface ClientInfo { name: string; /* [a-z0-9_]+ */ title?: string; version: string; }
export interface ClientCapabilities {
  experimentalApi?: boolean;              // default false
  optOutNotificationMethods?: string[];   // exakte Methodennamen, keine Wildcards
  requestedCapabilities?: string[];       // unbekannte Namen sind kein Fehler
  userInputDialogs?: boolean;             // absent = capable; false = Host unterdrückt userInput/request
}
export interface InitializeParams { capabilities?: ClientCapabilities; clientInfo: ClientInfo; }
export interface InitializeResult {
  experimentalApi: boolean; grantedCapabilities: CapabilityName[]; museHome: string;
  platformFamily: PlatformFamily; platformOs: PlatformOs;
  sandboxAvailability?: SandboxAvailability; sandboxUnavailableReason?: SandboxUnavailableReason;
  schema: SchemaInfo; serverInfo: ServerInfo; sessionDurability?: SessionDurability; userAgent: string;
}
export type ReasoningEffort = "none" | "minimal" | "low" | "medium" | "high" | "xhigh" | "max" | "ultra";
export type ApprovalMode = "allowAll" | "promptUnmatched" | "onRequest" | "denyUnmatched";
export type IfBusy = "queue" | "steer" | "replace";
export type TurnInputPartType = "text" | "image" | "skill" | "video";
export interface SessionConfig {
  developerPrompt?: string | null;                       // nur session/start|resume
  mcpServers?: Record<string, SessionMcpServerConfig>;   // nur dieses Mitglied wird zugelassen
}
export type SessionMcpServerConfig =
  | { args?: string[]; command: string; env?: Record<string,string>; framing?: "auto"|"contentLength"|"lineDelimitedJson"; mode?: SessionMcpServerMode; transport: "stdio" }
  | { headers?: Record<string,string>; mode?: SessionMcpServerMode; transport: "streamableHttp"; url: string };
export interface SessionStartParams {
  approvalMode?: ApprovalMode | null; clear?: boolean; commandId: string;  // UUIDv7, Pflicht
  config?: SessionConfig; modelId?: string; permissionProfile?: string;
  previousSessionId?: string; providerId?: string | null; recoveryMode?: RecoveryMode;
  sessionId?: string; spawnedBy?: SessionSpawnedBy;
  workspaceRoot?: string; workspaceRoots?: string[];
}
export interface TurnStartParams {
  commandId: string; displayText?: string;                     // niemals model-sichtbar
  ifBusy?: IfBusy; input: TurnInputPart[];                     // Pflicht, nicht leer
  reasoningEffort?: ReasoningEffort; sessionId: string;
  userShell?: TurnUserShell; workspaceRoots?: string[];
}
export interface TurnInputPart {
  arguments?: string; base64Data?: string; height?: number; mediaType?: string;
  selector?: string; source?: SkillInvocationSource; text?: string;
  type: TurnInputPartType; uploadId?: string; width?: number;
}
export interface SessionSetModelParams { commandId: string; model: ModelSelection; sessionId: string; }
export interface ModelSelection { displayLabel?: string; modelId: string; profileId?: string | null; providerId?: string; }
export interface SessionSetReasoningEffortParams { commandId: string; reasoningEffort: ReasoningEffort; sessionId: string; }
export interface ModelListParams { sessionId?: string; }
export interface ModelListResult { models: ModelCatalogEntry[]; profileId: string | null; providerId: string; source: ModelCatalogSource; }
export interface ModelCatalogEntry {
  contextLimit: number | null; cost: ModelCost | null; defaultReasoningEffort?: ReasoningEffort;
  description: string | null; displayLabel: string; isActive: boolean; isDefault: boolean;
  modelId: string; outputLimit: number | null; profileId: string | null;
  reasoningEffortVariants?: ModelDescribedReasoningEffort[]; releaseDate: string | null;
  providerId: string; variants?: ModelReasoningEffortVariants;
}
export type ItemKind = "userMessage"|"agentMessage"|"reasoning"|"toolCall"|"userShell"|"subagent"|"workflow"|"reminderChild"|"compaction"|"hookRun"|"sideChat"|"webSearch"|"monitorFeed"|"damagedRange"|"scheduledFire"|"backgroundTerminalCompletion"|"overdueNotice"|"earlierHistory"|"peerMessage"|"subagentInput"|"subagentResult"|"systemNotice"|"bodyCompletion" | (string & {});
export type ItemStatus = "inProgress"|"completed"|"failed"|"cancelled"|"rejected"|"timedOut" | (string & {});
export type TurnTerminal = "completed"|"failed"|"cancelled" | (string & {});
export type SessionStatus = "notLoaded"|"idle"|"running" | (string & {});
export interface Item { /* 100+ optionale Felder je nach kind; Pflichtfelder: itemId, kind, revision, status */
  itemId: string; kind: ItemKind; revision: number; status: ItemStatus;
  text?: string;                       // userMessage/agentMessage/reasoning
  summary?: string[];                  // reasoning, gestreamt als summary.N
  tool?: string; args?: string;        // toolCall: args = rohes JSON des Modells, verbatim
  visibleOutput?: string;              // toolCall/userShell, gestreamt als field "output"
  callId?: string; approvalId?: string; patchRef?: OutputRef; patchSummary?: PatchSummary;
  childSessionId?: string; subagentId?: string; objective?: string; role?: string;
  usage?: TokenUsage; durationMs?: number; failureReason?: string; failureKind?: string;
  fallbackText?: string; truncated?: boolean; turnId?: string | null; /* ... */
}
export interface ItemDeltaParams { delta: string; field?: string; /* absent = "text" */ itemId: string; sessionId: string; viewCursor: string; }
export interface ItemCompletedParams { item: Item; sessionId: string; sourceRange: SourceRange; viewCursor: string; }
export interface TurnCompletedParams { durationMs?: number; error?: TurnError; reason?: string; sessionId: string; sourceRange: SourceRange; terminal: TurnTerminal; timeToFirstTokenMs?: number; turnId: string; usage?: TokenUsage; viewCursor: string; }
export interface TokenUsage { cacheReadTokens?: number; cacheWriteTokens?: number; cachedTokens: number; inputTokens: number; outputTokens: number; reasoningTokens: number; }
export interface SessionTokenUsageParams { cumulative: CumulativeTokenUsage; durationMs?: number; finishReason?: string; modelId: string | null; promptTokens: number; sessionId: string; sourceRange: SourceRange; totalTokens: number; turnId: string; usage: TokenUsage; viewCursor: string; }
export interface CumulativeTokenUsage { cacheReadTokens?: number; cacheWriteTokens?: number; cost?: CumulativeCost; outputTokens: number; promptTokens: number; totalTokens: number; }
export interface ContextUsage { pressure: ContextPressureLevel; usedTokens: number; windowTokens?: number; }
export interface ApprovalRequestParams {
  approvalId: string; availableChoices: ApprovalChoice[]; currentRequirementId: ApprovalRequirementRef;
  itemId: string; judgeEscalated: boolean; protectedWrite: boolean; rawArgs: string;
  sessionId: string; sourceRange: SourceRange; subject: ApprovalSubject; taskId: string;
  toolCallId: string; toolName: string; turnId: string; viewCursor: string;
  cuaCardFacts?: ApprovalCuaCardFacts; reviewerReason?: string; subagentOrigin?: ApprovalSubagentOrigin;
}
export type ApprovalDecision = "approved"|"approvedForSession"|"approvedPolicyAmendment"|"denied"|"deniedPolicyAmendment"|"timedOut"|"abort" | (string & {});
export interface ApprovalChoice { acceptsFeedback?: boolean; choiceId: string; decision: ApprovalDecision; label: string; rulePreview?: string; scope: "once"|"session"|"localPersistent" | (string & {}); }
export interface ApprovalDecideParams { approvalId: string; choiceId: string; commandId: string; feedback?: string | null; requirementId: ApprovalRequirementRef; sessionId: string; }
```

Fehler (`errors`-Array, Auszug mit Codes): `-32700 parseError`, `-32600 invalidRequest` (Overrides `notInitialized`, `alreadyInitialized`), `-32601 methodNotFound` (Override `experimentalRequired`), `-32602 invalidParams`, `-32603 internal`, `-32001 overloaded` (retryable), `-32002 inputTooLarge`, `-32010 capabilityRequired`, `-32011 notFound`, `-32013 interrupted`, `-32014 cancelled`, `-32020 sessionNotFound`, `-32021 sessionInUse`, `-32022 sessionAmbiguous`, `-32023 forkBoundaryInvalid`, `-32024 sessionNotLoaded`, `-32025 sessionStreamMismatch`, `-32030 commandRejected`, `-32031 backpressured` (retryable), `-32050 approvalNotFound`, `-32051 approvalAlreadyResolved`, `-32052 approvalChoiceInvalid`, `-32053 approvalRequirementStale`, `-32058 approvalBrokerUnavailable` (retryable), `-32059 approvalResolving`, u. a. `skillNotFound -32032`, `viewTruncated -32040`, `outputUnavailable -32041`, `userInputNotFound -32055`. Nicht-retryable, wenn `retryable:false` gesetzt; bei `interrupted`/`cancelled` ist kein `retryable`-Feld vorhanden.

### 2.9 ACP über `muse acp` – Probe

Direkter Spawn (`... acp --provider echo --no-session-log`, Pipes, LF-Zeilen):

```
Senden: {"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":1,"clientInfo":{"name":"discovery_probe","version":"0.1"},"clientCapabilities":{}}}
Empfangen (stdout, eine Zeile):
{"id":0,"jsonrpc":"2.0","result":{"agentCapabilities":{"loadSession":false,"mcpCapabilities":{"http":true,"sse":false},"promptCapabilities":{"audio":false,"embeddedContext":true,"image":true},"sessionCapabilities":{"additionalDirectories":{}}},"agentInfo":{"name":"muse","version":"1.4.28"},"authMethods":[{"description":"Sign in with a device code shown in your browser.","id":"muse-login","name":"Log in to Muse"}],"protocolVersion":1}}
ExitCode 0 nach stdin-Schluss; stderr leer in dieser Probe.
```

`loadSession:false` und `sessionDurability`-Effekt hängen mit `--no-session-log` zusammen (in der Initialize-Antwort von `serve` war derselbe Lauf `ephemeral`).

---

## 3. Referenz-Adapter auf GitHub

Beide Repos wurden mit `git clone --depth 1` nach `%TEMP%\muse-discovery-repos\` geklont und nur lesend inspiziert (danach gelöscht/ignoriert):

- `https://github.com/phuryn/grok-build-vscode` – HEAD `0fbd7c46c49fce974bfa0f0984d0d634859a5a8e`, 2026-12-10, „Release 4.17.33: docs corrections, Claude Code pin 2.1.341".
- `https://github.com/pingdotgg/t3code` – HEAD `6faf584c52e7bd45ffe23c4fac88a3d9e8beebb6`, 2026-12-11, 35149 getrackte Dateien (Monorepo inkl. `.repos/` mit `alchemy-effect`, `effect`).

### 3.1 `phuryn/grok-build-vscode` (AFK Pilot, VS Code Extension)

Relevante Dateipfade (getrackt):

```
adapters/muse/main.mts (79 Zeilen)          ACP-Frontend (Agent-Seite), NDJSON über stdio
adapters/muse/session.mts (853 Zeilen)      MSP-Client, Session-/Turn-/Approval-Steuerung
adapters/muse/projection.mts (366 Zeilen)   MSP-Item → ACP-SessionUpdate-Projektion
adapters/muse/approvals.mts (118 Zeilen)    MSP-Approval → ACP-Permission
adapters/muse/child-activity.mts (135 Z.)   Subagent-Child-Views (view/subscribe|page)
adapters/muse/capabilities.mts (36 Zeilen)  Windows-.cmd-Invocation, Schema-Export lesen
adapters/muse/skills.mts (28 Zeilen)        skill/list → AvailableCommand, Slash → skill-Part
adapters/muse/tool-input.mts (8 Zeilen)     parseToolInput
src/muse-backend.ts (130 Zeilen)            Host-Seite: BackendSpawnOptions, Posture-Env
src/muse-cli-locator.ts (47 Zeilen)         CLI-Findlogik + Versionsparser
src/muse-install.ts (7 Zeilen)              Installations-Message
src/muse-voice.ts                         Voice-Transcribe-Spawn + taskkill (Windows)
src/mode-prefs.ts                           MuseModeId, Posture, Sandbox-Verfügbarkeit je Plattform
src/cli-process.ts, src/cli-path.ts         Generisches Windows-.cmd-Spawn-Verhalten
research/muse-adapter.md (68 Zeilen)        Architektur-Notizen des Adapters
research/muse-modes.md (307 Zeilen)         Approval-Modi, Deny-Hold, Cloud/Windows-Regeln
research/muse-acp-probe.cjs                 Real-CLI-Probe
test/muse-*.test.ts (15 Dateien), test/fixtures/muse-session-list.json
tsconfig.muse-adapter.json                  NodeNext, rootDir adapters/muse, outDir out/muse-adapter
package.json: dependencies."@muse-code/sdk" = "1.3.0", "@agentclientprotocol/sdk" = "1.4.0";
  scripts.compile = "tsc -p . && npm run compile:muse-adapter"
```

#### Prozess-Start und Windows-Handling (Grok)

Zwei Prozesse: (1) Die VS-Code-Extension startet den Adapter als Node-Prozess: `command: process.execPath`, `args: [<extension>/out/muse-adapter/main.mjs]`, `shell: false`, Env `ELECTRON_RUN_AS_NODE=1`, `MUSE_CODE_EXECUTABLE=<cliPath>`, `GROK_MUSE_POSTURE=<JSON>`, dazu ggf. `TBH_CREDENTIAL_BACKEND=file` (siehe Quirks). (2) Der Adapter startet `muse serve` über das SDK (`spawnMspConnection` aus `@muse-code/sdk` 1.3.0).

CLI-Locator (`src/muse-cli-locator.ts`, Reihenfolge): `grok.museCliPath`/`MUSE_CODE_EXECUTABLE` → PATH (`findCliOnPath("muse", ...)`) → Windows-Fallback `%LOCALAPPDATA%\Programs\muse\muse.cmd` → POSIX-Fallback `~/.local/bin/muse`. Kommentar im Code: „An already-open editor still has its pre-install PATH." `findCliOnPath` hält laut `research/muse-adapter.md` den `where`-Fallback auf PATHEXT-Namen, damit ein extensionloser POSIX-Launcher nie an einen Spawn übergeben wird, der ihn nicht ausführen kann.

Windows-`.cmd`-Invocation (`adapters/muse/capabilities.mts`, exakt):

```ts
export function museCliInvocation(executable: string, args: string[], platform = process.platform) {
  // Node cannot spawn a Windows command shim directly. Keep the path and
  // each argument separate so Node quotes paths with spaces for cmd.
  return platform === "win32" && /\.(cmd|bat)$/i.test(executable)
    ? { command: process.env.COMSPEC || "cmd.exe", args: ["/d", "/c", executable, ...args] }
    : { command: executable, args };
}
```

Derselbe Trick in `src/muse-voice.ts` mit zusätzlichem Kommentar: „Match the Muse adapter's cmd.exe launch. A relative filename keeps cmd from having to parse two quoted paths when the temp directory has spaces." Die Methodenerkennung läuft mit `--out .` aus dem Temp-Verzeichnis, weil „cmd strips the outer quotes of a line holding two quoted paths, so a shim path and a temp folder that both contain a space (a Windows user name with a space) broke the call" (`capabilities.mts`, 5000 ms Timeout, `windowsHide: true`).

Generisch (`src/cli-process.ts`): One-Shot-Aufrufe über `execFile` mit `shell: grokCliNeedsShell(cliPath)` (true nur für win32+`.cmd/.bat`), optional `closeStdin` (EOF, damit ein interaktiv wartendes CLI sofort fehlschlägt); Kommentar: „Run a one-shot CLI command through the same Windows-shim policy as the long-lived ACP process."

Beenden (Grok Adapter, `session.mts` `close()`): erst laufende Prompts ablehnen, ChildActivity schließen, `handshake.close()` abwarten, dann begrenzt (2000 ms, Kommentar: Host gibt dem Adapter 3 s vor dem Kill des Baums) auf das echte Child-Exit warten und `MUSE_CHILD_EXIT <json>` auf stderr loggen; Exit-Code ungleich 0 oder Signal ⇒ Fehler „Muse child did not exit cleanly". Der Host (Extension) beendet danach den ganzen Prozessbaum („because the host reaps the whole tree the moment we are gone"). `main.mts` schließt bei stdin-Ende/`SIGTERM`/`SIGINT` geordnet (`session.close()`, `connection.close()`, `process.stdin.destroy()`).

Voice-Kill (`src/muse-voice.ts`): POSIX `killGroup(-pid, "SIGKILL")` (detached Prozessgruppe); Windows `%SystemRoot%\System32\taskkill.exe /PID <pid> /T /F` mit Fallback `child.kill("SIGKILL")`, Grace-Timer  (Kommentarloser Codepfad, `STOP_GRACE_MS`).

#### Protokoll und Event-Parsing (Grok)

Außen ACP (`@agentclientprotocol/sdk`, NDJSON über stdio: `ndJsonStream(Writable.toWeb(process.stdout), Readable.toWeb(process.stdin))`), innen MSP über `spawnMspConnection`/`Connection.command|request` des Muse-SDK. Der Adapter besitzt genau eine MSP-Session (`MuseSession`: „Owns exactly one MSP child and one conversation or a shared read-only catalog connection").

ACP-Rand → MSP (aus `main.mts`: `initialize`, `session/new|load|list|prompt`, `session/set_mode|set_model|set_config_option`, `_session/steering`, `_muse/stop_delegated_work`, Notification `session/cancel`). `initialize` liefert `{protocolVersion:1, agentInfo:{name:"muse_adapter",version:"1"}, agentCapabilities:{loadSession:true, sessionCapabilities:{list:{}, fork?}, promptCapabilities:{image:true, embeddedContext:false}}, _meta:{models, steering?}}`.

MSP-Start (`session.mts` `start()`): Args = `["serve"]` plus `-c context_compaction.soft_threshold=<soft>` / `-c context_compaction.hard_threshold=<hard>` (aus Posture), `--disable-sandbox` wenn `shellSandbox=false`, `--sandbox-network restricted|enabled` wenn gesetzt, `--trust-workspace` bei Modus `yolo` oder `trustWorkspaces=true`. Handshake-Timeout 20000 ms. `initialize({clientInfo:{name:"grok_build_muse_adapter",version:"1"}, capabilities:{requestedCapabilities:[], experimentalApi:false, userInputDialogs:false}})`. Server-Request `approval/request` wird nur als „presentation receipt“ quittiert (`return {}`); die Entscheidung geht separat per `approval/decide`. Unbekannte Server-Requests ⇒ fataler Fehler.

Methodengates: Der Adapter liest parallel den Offline-Schemaexport (`schema generate-json-schema` in ein `mkdtemp`-Verzeichnis) und leitet daraus Fähigkeiten ab: `turn/steer`, `session/compact`, `session/fork`+`session/leave`, `skill/list`, `view/subscribe`, `workflow/cancel`, `subagent/stop`. Fehlt der Export, bleiben diese Funktionen aus.

Projektion MSP → ACP (`projection.mts`): `item/delta` (Felder `text`/`output`/`summary.N`) wird zu `agent_message_chunk` / `tool_call_update` (content snapshot) / `agent_thought_chunk`; `item/started|updated|completed` mit `revision`-Monotonie (stale Revisionen verworfen), `toolCall` → `tool_call`/`tool_call_update` mit `kind execute` (bash/powershell) bzw. `search` bzw. `other`, Status `inProgress→in_progress`, `completed→completed`, sonst `failed`, `rawInput=parseToolInput(args)`, `rawOutput={message, output}` bei Fehler, `content`-Snapshot nur am terminalen Update. `session/contextUsage` → `usage_update {used: usedTokens, size: windowTokens}`. `reasoning` (summary-Parts, mit `\n\n` verbunden, neuer Briefwechsel mit Führungs-`\n\n`) → `agent_thought_chunk`. `reminderChild` wird unterdrückt. `subagent`/`workflow` werden zu Tool-Call-Karten bzw. `workflow_updated`-Metadaten (`intent`: `session_info_update` + `_meta["muse/workflow"]`). `session/tokenUsage` selbst wird nicht projiziert; stattdessen wird nach dem Turn `usage/read` gelesen und als `_muse/subscription_usage {sessionId, usage}` weitergeleitet (Fehler nur geloggt). Diffs/Patches aus MSP (`patchRef`/`patchSummary`) werden in Grok nicht gelesen (kein Treffer in `projection.mts` außer `visibleOutput`/`args`).

Approvals (`approvals.mts`): MSP `approval/requested|updated|resolved` → ACP `session/request_permission`. `permissionOptions` mappt nur unterstützte `decision`/`scope`-Paare: allow = `approved|approvedForSession|approvedPolicyAmendment`, deny = `denied|deniedPolicyAmendment|abort|timedOut`, scopes `once|session|localPersistent`; `localPersistent` → `allow_always/reject_always`, sonst `allow_once/reject_once`, Scope bleibt im Label und in `_meta.scope` erhalten (Kommentar: „Never advertise a session grant as allow_always — Auto accept reads the scope"). Bei `cancelled` ohne Option wird der Turn abgebrochen (`cancel()`); Antwort mit nicht angebotener `choiceId` ⇒ Fehler. `approval/decide` erhält `{sessionId, approvalId, requirementId: currentRequirementId, choiceId}` (die SDK-`command()`-Hülle mintet die `commandId`).

Turn-Lebenszyklus: `prompt()` sendet `turn/start {sessionId, ifBusy:"queue", input}` und wartet auf das passende `turn/completed|turn/unqueued` (nicht nur auf die Admission). `turnId` kommt aus der Admission; frühe Terminals werden gepuffert (`early`-Map). Terminal `completed→{stopReason:"end_turn"}`, `cancelled→{stopReason:"cancelled"}`, sonst `museTurnFailure` als ACP `RequestError(-32603, message, {kind})` mit `(authRequired)` im Text, damit der Host Sign-in erkennen kann. Eingaben: Text, Bilder als `{type:"image", base64Data, mediaType}`; andere Anhangtypen ⇒ `RequestError(-32602, ...)`. `/compact` als Einzeltext-Shortcut löst `session/compact` aus (Ergebnis kommt als `compaction`-Item; `noop` bzw. `missing_run` ⇒ „Nothing to compact yet“).

Steer: nur wenn `turn/steer` im Methodenset und ein laufender (nicht gequeuter) Turn existiert; `turn/steer {sessionId, expectedTurnId, input}`; Ergebnis `accepted`+gleiche `turnId` ⇒ `{outcome:"injected"}`, explizite Ablehnungen (`commandRejected`, `sessionNotLoaded`, `invalidParams`, `skillNotFound`, `overloaded`, `backpressured`, `inputTooLarge`, `RequestError`) ⇒ `{outcome:"refused"}`, damit der Host den Text nach Turn-Ende erneut senden kann; verlorene Acknowledgements werden nicht als Freigabe für einen zweiten Versand gewertet.

Cancel: gequeut ⇒ `turn/unqueue`; sonst `turn/cancel` (nur mit der aus der Admission bekannten `turnId`; kommt das Cancel vor der Admission, wird nach der Admission abgebrochen).

Fork: `session/fork {sessionId, excludeItems:true, cutPoint:{lastTurnId}?}`; danach `session/leave` auf der Kopie und Warten auf `session/leaveCompleted` (10 s), bevor eine andere Prozessinstanz die Kopie öffnet. `stopDelegatedWork`: `workflow/cancel` bzw. `subagent/stop`, Ergebnis `{stopped:boolean}`.

Resume (`loadSession`): `session/resume {sessionId, history:"inline"}`; History kommt als `inline`-Items, `snapshot.state.items` oder per `view/page` (limit 1000, Cursor-Wiederholung ⇒ Fehler) gefaltet. Live-Events werden währenddessen gepuffert und nach der Projektion ohne gesehene `viewCursor`s nachgespielt. Ausstehende Approvals werden per `approval/listPending` rekonstruiert; wartende `userInput`-Requests werden als nicht unterstütztes Fehlermuster behandelt (Fehler). `sessionInUse` (-32021) wird bis zu 10 s alle 300 ms auf derselben Verbindung mit frischer `commandId` wiederholt (Kommentar: „Other serves briefly take the writer lease even for sessions they do not own. This is transient despite MSP reporting retryable: false."); danach ACP-Fehler „Muse Code is busy with this conversation in another window.“

Child-Views (`child-activity.mts`): Für jede Child-Session mit bekannter `childSessionId` wird auf derselben MSP-Verbindung `view/subscribe` geöffnet, mit `view/page` bis zum Subscribe-Head aufgefüllt, Live-Events gepuffert und erst nach dem Snapshot projiziert (Delta vor `item/started` wird verworfen); am Ende `view/unsubscribe` + durables Tail-Paging. Gated auf `view/subscribe` im Methodenset.

#### Modell- und Effort-Mapping (Grok)

- Katalog: `model/list {}`; pro Zeile Route `{providerId, profileId}` merken und bei der Auswahl zurücksenden (Kommentar: „MSP reads an omitted `profileId` as 'no profile', not as 'the row's profile'“). Anzeige: `{currentModelId, availableModels:[{modelId, name: displayLabel||modelId, description, _meta:{totalContextTokens: contextLimit, supportsReasoningEffort:true, reasoningEfforts:[{value}...], reasoningEffort?}}]}`.
- Efforts: Feste Reihenfolge `["none","minimal","low","medium","high","xhigh","max","ultra"]` (typgeprüft gegen `ReasoningEffort` aus `@muse-code/sdk/dist/src/msp.js` – Kommentar: Deep-Import, „the only route to the effort vocabulary“). Pro Modell gilt `variants` (wenn Array und nicht leer), sonst die volle Liste; `unknown` ⇒ volle Liste. `defaultReasoningEffort` der Zeile wird Fallback, wenn er im Menü ist.
- Setzen: ACP `session/set_model {sessionId, modelId}` → MSP `session/setModel {sessionId, model:{modelId, ...route}}`; Antwortstatus muss `accepted` sein. Danach Effort-Prüfung: Ein gemerkter Effort, den das neue Modell nicht anbietet, wird auf dessen `defaultReasoningEffort` zurückgesetzt (Kommentar-Beispiel: Spark 1.2 hat kein Max). ACP `session/set_config_option {configId:"reasoning_effort", value}` → MSP `session/setReasoningEffort {sessionId, reasoningEffort}`; nicht im Menü ⇒ `RequestError(-32602, "<model> does not offer the \"<level>\" effort")`. Host-Seite (`muse-backend.ts`): `setModel → session/set_model`, `setReasoningEffort → session/set_config_option` (Parameter `_modelId` ungenutzt).
- Session-Default-Effort beim Turn: Grok setzt Effort sessionweit (`session/setReasoningEffort`), nicht je Turn; `turn/start` enthält kein `reasoningEffort`. Beim Resume wird der Effort aus `history.snapshot.state.reasoningEffort.reasoningEffort` gelesen.
- Approval-Modi (Wire ↔ UI): `yolo↔allowAll`, `agent↔promptUnmatched`, `onRequest↔onRequest`, `denyUnmatched↔denyUnmatched` (Labels „Allow all", „Prompt unmatched", „On request", „Deny unmatched"). `session/start.approvalMode`, Wechsel per `session/setApprovalMode {sessionId, mode}`; Antwort muss `status:"accepted"` und `effectiveMode.mode===mode` liefern. Kein Plan-Modus (`setMode` wirft „Muse does not offer Plan mode or unknown approval modes"). Die tatsächlich angebotene Liste wird je nach Sandbox-Verfügbarkeit gefiltert (siehe Quirks).

#### Eigenheiten / Workarounds (Grok, aus Code + `research/muse-*.md`)

- Credential-Backend: Seit Muse 1.4.0 speichert Windows/Linux neue Sign-ins in der OS-Keychain und das scheitert („keychain write failed (internal error -2147483648)"); der Adapter zwingt `TBH_CREDENTIAL_BACKEND=file` außer auf macOS bzw. wenn der Nutzer es selbst gesetzt hat (`muse-backend.ts`, Verweis auf SDK-Issue #38).
- Windows-Sandbox: Die Extension erklärt Windows (und Cloud) für `On request` als nicht verfügbar („Muse On request is unavailable on Windows because Muse's shell sandbox cannot run there. Use Prompt unmatched or Allow all.", `mode-prefs.ts`/`session.mts`). Auf Windows/Cloud wird `onRequest` zu `promptUnmatched` repariert, beim Resume ggf. erst nachgelagert per `session/setApprovalMode`; ausstehende Prompts/Approvals warten auf diese Reparatur. **Gegensatz zur lokalen Beobachtung:** Die installierte CLI 1.4.28 meldet `muse sandbox windows check` → `backend=windows_elevated, status=ready`. Beide Fakten sind oben (2.1) bzw. hier getrennt dokumentiert; der Grok-Adapter (SDK 1.3.0) trifft seine Windows-Annahme selbst.
- `denyUnmatched` ist im UI versteckt: Der Reminder-Agent wird vom Modus ausgesperrt (`deny_unmatched: no policy rule allows this action`, gemessenes `eot_gate_ms: 62806`), die Unterhaltung bleibt ~1 Minute beschäftigt (Upstream SDK #63, `research/muse-modes.md`).
- Subagent-Approvals: Kinder starten bei Muse in eigenem `On request`; der Adapter beantwortet bei bestätigtem Eltern-`allowAll` nur `(subagentOrigin vorhanden, kein protectedWrite, kein judgeEscalated, bekanntes subject.kind)` mit der Once-Allow-Choice (Issue #221, `approvals.mts`).
- Projektions-Quirks: Präfix-Ändernde Revisionen werden geloggt und verworfen (Append-only-Kanal kann sie nicht darstellen); Workflow-Kinder können nach Run-Ende noch `inProgress` melden; das Stoppen eines Workflow-Agents beendete den ganzen Run (beobachtet an Muse 1.4.24) — daher Stop nur per Run, außer native Subagents; `submit_result` und `subagent_*`-Tools außer `subagent_send_message|followup_task` werden als `hiddenTool` unterdrückt; `item/delta` ohne vorheriges `item/started` wird toleriert.
- Skill-Slash: Nur exakte Selector-Treffer aus `skill/list` (max 200, Selector ≤128 Zeichen, Regex `^[a-z0-9][\w.:-]*$`, Beschreibung ≤300 Zeichen, Reservierungen `compact, context-window, context, always-approve`) werden zu MSP-`{type:"skill", selector, arguments?}`; `Compact` wird als synthetischer Befehl vorangestellt.
- MCP vom Client wird abgelehnt: `newSession`/`loadSession` werfen bei `mcpServers.length>0` („Muse adapter does not accept client MCP servers"); umgekehrt nimmt der Adapter keine MCP-Server an, obwohl MSP `sessionMcp`/`config.mcpServers` kann.
- Session-Listen: `session/list {workspaceRoot?, cursor?, limit:200}` paginiert; leere Sessions (`turnCount 0`, kein Titel/Prompt/`lastActivityAt`, nicht `running`, kein Fork) werden herausgefiltert; Cursor-Wiederholung ⇒ Fehler.
- Turn-Fehlertext: Kommentar in `session.mts`: Plain-`Error` würde an der ACP-Grenze zu barem „Internal error" (z. B. bei ausgeschöpfter Subscription); daher `RequestError(-32603, text, {kind})` der Höhe nach dokumentiert.
- Versionsparser: `parseMuseVersionOutput` bevorzugt den Build-Token mit `-`/`+` (Beispiel aus dem Code: `Muse Code 1.3.0 (1.3.0-R3401.1)`); Regex im Detail im Code (`src/muse-cli-locator.ts`).

### 3.2 `pingdotgg/t3code` (T3 Code, Provider-Package)

Relevante Dateipfade (Auszug, ohne `.repos/`):

```
packages/provider-muse/package.json                name "@t3tools/provider-muse", "@muse-code/sdk" = "1.4.6"
packages/provider-muse/src/settings.ts (31 Z.)     MuseSettings: enabled (Default false), binaryPath ("muse"), customModels
packages/provider-muse/src/client.ts (48 Z.)       Client-seitige Provider-Definition
packages/provider-muse/src/server.ts (3 Z.)        Re-Exporte: makeMuseAdapterV2, MuseDriver, MuseUsageHome ...
packages/provider-muse/src/server/sdk.ts (263 Z.)  Spawn, Windows-.cmd, Serve-Args, Permission-Profile, Host-Lifecycle
packages/provider-muse/src/server/adapter.ts (2550 Z.) Orchestration-V2-Adapter (makeMuseAdapterV2)
packages/provider-muse/src/server/driver.ts (241 Z.) ProviderDriver: Snapshot, Status, Maintenance, Usage
packages/provider-muse/src/server/protocol.ts (256 Z.) Effect-Schemas der MSP-Payloads + Approval-Mapping
packages/provider-muse/src/server/modelCatalog.ts (152 Z.) model/list → ServerProviderModel, Effort-Kapazitäten
packages/provider-muse/src/server/itemPresentation.ts (143 Z.) MuseItem → TurnItem (command/file/web/dynamic)
packages/provider-muse/src/server/status.ts (168 Z.)  --version-Probe + Katalog-Probe
packages/provider-muse/src/server/maintenance.ts (150 Z.+) Versionsparser, Update-Kanäle, Launcher-Erkennung
packages/provider-muse/src/server/usage.ts, usageLimits.ts, MuseUsageHome.ts, textGeneration.ts (+ Tests)
packages/provider-muse/src/server/*.test.ts        adapter.test.ts 1515 Z., driver/sdk/modelCatalog/protocol/status/...
patches/@muse-code__sdk@1.4.6.patch (53 Zeilen)    Fügt onProcessExit/onProcessSpawn zum SDK-Spawn hinzu
docs/user/providers-muse.md                        Nutzer-Doku (Setup, Modi, Limits)
apps/server/src/orchestration-v2/Adapters/MuseAdapterV2.testkit.ts  (Testkit über @muse-code/sdk Connection)
apps/server/src/provider/builtInDrivers.ts, apps/server/src/policy/managedProviders.ts, packages/client-runtime/src/providerClients.ts (Verdrahtung)
apps/server/src/orchestration-v2/testkit/fixtures/.../muse_transcript.ndjson + input.ts/output.ts (Replay-Fixtures:
  simple, multi_turn, muse_permission, muse_subagent_approval, muse_subagent_interrupt, muse_workflow, subagent_v2, turn_interrupt)
apps/server/scripts/record-muse-msp-replay-fixture.ts
```

#### Prozess-Start und Windows-Handling (T3 Code)

Ein Prozess je Provider-Session: Das SDK spawnt `muse serve` direkt (kein ACP-Umweg, kein PTY; stdin/stdout = MSP-JSON-RPC-Zeilen, stderr wird als Tail gehalten: `handshake.child.stderrTail`).

Windows-Auflösung + `.cmd` (`sdk.ts` `museLaunch`, kommentiert: „Resolve Windows launchers with PATHEXT and run .cmd/.bat under cmd.exe; SDK spawn has no shell"):

- `SpawnExecutableResolution` löst den Binary-Pfad mit PATHEXT auf; nur bei `.cmd`/`.bat` wird `cmd.exe` verwendet: Command = `ComSpec` (case-insensitive gesucht) sonst `%SystemRoot%\System32\cmd.exe`, sonst `cmd.exe`; Args: `["/d", "/c", ...]` mit `"/d"` (verhindert AutoRun-stdout) und, falls der Pfad Leerzeichen enthält, `"@"` vor dem Pfad („bare @ preserves quoted paths that cmd /c would unquote"), sonst Pfad mit Escapen von `[()&<>@^|]` als `^$&`.
- Env-Trampoline nur auf Linux (`envTrampoline`/`supportsEnvChdir`; Kommentar: SDK übergibt cwd/PATH-Suche an libuv — „which freeze the server while a mount under either hangs; `env` does both in the child"). Auf Windows wird cwd direkt an den Spawn gegeben.
- workspaceRoot: Auf Windows wird der kanonische Pfad (native `realpath`, korrigiert auch Schreibweise) in Verbatim-Form `\\?\...` bzw. `\\?\UNC\...` umgewandelt („Windows turn roots need verbatim form; launch cmd.exe with the plain canonical path"); bei `realpath`-Fehler Fallback mit Windows-Separatoren.
- Shutdown: `shutdownTimeoutMs: 10_000` an den SDK-Spawn; Startup-Timeout default 20000 ms (Katalog-Probe 8000 ms + 4000 ms Puffer in `status.ts`/`modelCatalog.ts`); AbortSignal bricht den Handshake ab, `close()` läuft auch vor erfolgreichem `initialize` („Owns cleanup before the handshake, even if initialize never replies"); nach dem Handshake muss `schema.version === 1` sein, sonst Fehler („Muse SDK returned an unsupported protocol envelope version."); Fingerprint-Warnungen werden toleriert („Fingerprint warnings permit additive schema changes; successful initialization proves readiness").
- Umgebungsfilter (`makeMuseEnvironment`): Entfernt geerbtes `META_API_KEY` (case-insensitive) und setzt `MUSE_NO_AUTO_UPDATE=1`. Kommentar in `driver.ts`: „Drop an inherited META_API_KEY so Muse uses its login; an instance value still wins." (Instanzen-Env wird danach darüber gemergt.) Gegenstück in `status.ts`: Mit `MUSE_NO_AUTO_UPDATE=1` verweigert ein Launcher ohne heruntergeladene Runtime den Start („installed binary is missing" → „Run `muse --version` on this T3 server host, then refresh").
- Serve-Args (`museServeArgs`): immer `serve`; bei `readOnly`: `--disable-shell --disable-write` plus `--no-session-log` außer `sessionLogging:true`; sonst `--trust-workspace` und bei `runtimeMode="full-access"` zusätzlich `--disable-sandbox`.
- Initialize-Params (`museInitializeParams`): `{clientInfo:{name:"t3_code", title:"T3 Code", version:"1"}, capabilities:{requestedCapabilities: readOnly ? [] : ["sessionMcp"]}}`.

#### Protokoll und Event-Parsing (T3 Code)

Direkt MSP über `@muse-code/sdk` 1.4.6 (`spawnMspConnection`, `Connection.command|request|mintCommandId|onNotification|onServerRequest|onProtocolError|closed`). Der eigene Patch `patches/@muse-code__sdk@1.4.6.patch` ergänzt nur die Spawn-Optionen `onProcessExit` (rohes Prozess-Exit vor stdio-Drain) und `onProcessSpawn` (PID) in `dist/src/connection/spawn.d.ts|js`; Host-Code nutzt sie optional (`onProcessExit`/`onProcessSpawn` in `MuseSdkHostOptions`).

Anfragen des Adapters laufen über eine interne `request()`-Hülse: `command` vs. `request`, `maxAttempts:1` für alles außer `turn/start`, 30-s-Timeout (konfigurierbar), Timeout ⇒ Host wird geschlossen und als Fehler gemeldet (`failHost`). `sessionId` wird automatisch vorangestellt, sobald eine native Session gebunden ist; `commandId` kommt aus `host.connection.mintCommandId()` (UUIDv7) bzw. wird für `turn/start`/`session/compact` fest auf die angenommene `nativeId` gesetzt. Antworten werden mit Effect-Schemas aus `protocol.ts` dekodiert. Die zentralen Schemas (Kurzform):

```ts
MuseItem { itemId, kind, revision>0, status,                  // Pflicht
  turnId?: string|null, text?, summary?: string[], tool?, args?, visibleOutput?,
  truncated?, failureReason?, fallbackText?, commandText?, exitCode?, durationMs?,
  subagentId?, childSessionId?, objective?, role?, controlStatus?,
  result?: {summary: string, text?: string}, usage?: MuseUsage,
  outcome?, trigger?, reason?, entryId?,
  children?: [{childId, attempt, status, label?, terminal?, durationMs?, failureKind?, failureReason?}],
  finalSummary? }
MuseUsage { inputTokens>=0, outputTokens>=0, cachedTokens>=0, reasoningTokens>=0, cacheReadTokens?, cacheWriteTokens? }
MuseSessionResult { session:{sessionId, modelId?, activeTurnId?}, history?: {items: MuseItem[]|null, noneReason?, snapshot?: {schemaVersion?, state:{items: MuseItem[]}}|null} }
MuseTurnStartResult { turnId }
MuseApproval { approvalId, sessionId, currentRequirementId:{approvalId, sourceIndex},
  availableChoices:[{choiceId,label,decision,scope}], subject:{kind, access?, command?, path?, host?, target?},
  protectedWrite?, judgeEscalated?, turnId?, itemId?, toolName?, rawArgs?, subagentOrigin?:{subagentId} }
MuseUserInput { userInputId, sessionId, turnId,
  questions:[{id, header, question, options:[{label, description?}], selection:{mode:"single"|"multiple", minSelections?, maxSelections?}}] }
MuseTokenUsageEvent { turnId, promptTokens>=0, usage: MuseUsage }
MuseContextUsage { usedTokens>=0, windowTokens?>0? }
MuseTodoList { items:[{text,status}] }
MuseTurnCompleted { turnId, terminal, reason?, error?:{message, quota?:{resetsAtMs}}, usage? }
MuseRetryScheduled { turnId, attempt>0, nextAttempt>0, maxAttempts>0, reason?, errorKind?, httpStatus?, retryDelayMs>=0, sourceRange:{first:{id}} }
MuseCompactResult { status, reason? }
MuseItemEvent { item: MuseItem }
MuseDelta { itemId, delta, field? }
MuseSubscriptionUsage { observedAtMs, tier, window:{usedPercent, windowDurationMins>0, resetsAtMs}, weekly:{...} }
```

Capabilities-Objekt des Adapters (`MuseProviderCapabilitiesV2` in `adapter.ts`, auszugsweise exakt): `sessions.supportsModelSwitchInSession:true`, `supportsRuntimeModeSwitchInSession:false`, `pendingRequestsSurviveRestart:false`; `threads.canForkThread:false, canForkFromTurn:false, canRollbackThread:false, exposesNativeThreadId:true`; `turns.supportsInterrupt:true, supportsActiveSteering:true, supportsQueuedMessages:true, terminalStatusQuality:"strong"`; `streaming.streamsReasoning:true, streamsPlanText:false`; `tools.supportsMcpTools:true`; `approvals.approvalsHaveNativeRequestIds:true, approvalsCanOriginateFromSubagents:true`, `supportsApplyPatchApproval:false`; `planning.emitsTodoList:true, supportsStructuredQuestions:true`; `subagents.supportsSubagents:true, exposesSubagentThreadIds:false, canCloseSubagents:false`; `context.acceptsSystemContext:false, acceptsDeveloperContext:false, acceptsSyntheticUserContext:true`. Plan-Modus wird abgelehnt („Muse Code does not support dedicated Plan mode").

Notification-Verarbeitung (`adapter.ts`, Inbox/Queue, Epoch gegen stale Hosts): `item/started|updated|completed` → Turn-Items, `item/delta` → Text-/Output-/Reasoning-Streams, `session/tokenUsage`/`session/contextUsage`/`session/todoListChanged`/`usage/changed` als informationell, `turn/retryScheduled`+`turn/modelRetryScheduled` → Retry-Zeilen, `turn/completed` → Terminal (`TurnCompleted.error.quota.resetsAtMs` wird als Usage-Limit-Reset gelesen), `compaction`-Items für Compact. `itemPresentation.ts` mappt `toolCall` nach Toolnamen-Heuristik: Shell (`userShell` oder Toolname enthält `shell|bash|exec_command`) → `command_execution {input: commandText ?? args.command|cmd, output, exitCode?}`; `toolCall` mit `write|edit|patch` und Dateipfad-Arg → `file_change {fileName, oldStr?, newStr?, diffStr?}` (Diffs entstehen aus den Tool-Args, nicht aus MSP `patchRef`); `web|browse|fetch` → `web_search {patterns?, results}` (bei `web_search` werden `results[{url,title,snippet}]` aus dem Output-JSON dekodiert); sonst `dynamic_tool {toolName, input: args|args-raw, output}`. Status-Mapping: `inProgress→running`, `cancelled→cancelled`, `completed→completed` (außer `compaction` mit `outcome != "compacted"`), sonst `failed`. Ungültige (noch streamende) Tool-Args-JSON werden toleriert (Kommentar: „Streaming model-authored arguments may not be valid JSON yet").

Approvals (`protocol.ts` Mapping, `adapter.ts` `decideApproval`): `museApprovalDecision`: `approved→accept`, `approvedForSession→acceptForSession`, `approvedPolicyAmendment→acceptForSession` (scope `session`) / `acceptAlways` (scope `localPersistent`) / undefiniert (scope `once`), `denied|deniedPolicyAmendment→decline`, `abort→cancel`. `museApprovalChoices` wählt je Decision die niedrigst gerankte Choice (Rank: once 0 + Amendment 1, session 2, persistent 4) und fällt bei fehlendem `decline` auf `abort` zurück („Shell approvals offer abort instead of denied; decline falls back to abort"). Gesendet wird `approval/decide {sessionId(automatisch), approvalId, requirementId: currentRequirementId, choiceId}`. Server-Request `approval/request` und Notification `approval/requested` werden beide als Pending-Request geführt; `approval/resolved|updated` räumen/aktualisieren. Auch `userInput/requested` wird unterstützt (im Gegensatz zu Grok): Antwort per `userInput/answer {userInputId, answers:[{questionId, selectedLabel?|selectedLabels?|freeText?|note?}]}` mit Validierung (Antwort nicht leer, Freitext ≤500 Zeichen, Auswahlzahl gegen `minSelections/maxSelections`, Labels müssen Optionen sein).

Turns/Subagents: `turn/start` mit zweigeteilter Eingabe — erster Textpart = `buildRuntimeInstructions(...)` (+ Browser-Tool-Instruktionen, wenn T3-MCP mit `preview`-Capability vorhanden), danach die eigentlichen Text-/Image-Parts (`{type:"image", base64Data, mediaType}` aus den Anhangbytes); `displayText` = Nutzernachricht („Image attachment" als Fallback), `ifBusy:"queue"`, `workspaceRoots:[workspaceRoot, ...extraRoots]` („Resumed sessions retain old roots; pin edits to the current checkouts"), `reasoningEffort` nur wenn aufgelöst gesetzt. Die zurückgegebene `turnId` muss der vorab geminteten `nativeId` entsprechen, sonst Host-Fehler („Muse admitted the turn under an unexpected identity"). Steer: `turn/steer {expectedTurnId, input}` — Ergebnis-`turnId` muss gleich sein. Interrupt: Für gejointe Wake-Turns erst diese, dann den eigenen Turn per `turn/interrupt {turnId}`; danach Warten auf `turn.done` (30 s, sonst Host-Schließung). Compact-Interrupt schließt dagegen den Host (kein `turn/cancel`-Pfad für Kompaktierung). Child-Sessions werden nicht selbst subscribed: Kommentar „Muse 1.4.4 cannot read/subscribe to inline child sessions; retain prompt, root status, and result here" — der Adapter behält Prompt/Titel/Status/Result des Kindes aus den Eltern-Items (`ChildContext`). Hintergrund-/Wake-Turns (`turn/foregroundCompleted` + Folge-Turns desselben `commandId`-Stamms) werden über eine `wake`-Liste mitgeführt und als `joined` markiert; „Muse runs a joined turn first, so Stop must end it too."

MCP pro Session (`adapter.ts`): Requested-Capability `sessionMcp` beim `initialize`; fehlt `sessionMcp` in `grantedCapabilities` und liegt eine T3-MCP-Session vor ⇒ Protokollfehler („Update Muse Code to a version that supports session MCP servers"). Eingebettet wird der T3-Endpunkt als `config.mcpServers."t3-code" = {transport:"streamableHttp", mode:"optional", url:<Endpoint>, headers:{Authorization:<aus der MCP-Session>}}` — Kommentar: „Muse's required default fails runs if T3 tools are unreachable; make them optional." (Header-Wert wird hier nicht wiedergegeben.) Developer-Kontext: `acceptsDeveloperContext:false`; System-Kontext wird als synthetischer User-Text im ersten `turn/start`-Part mitgegeben (oben), `developerPrompt` aus MSP-`SessionConfig` wird nicht gesetzt.

#### Modell- und Effort-Mapping (T3 Code)

- Settings: `binaryPath` (Default `"muse"`), `enabled` Default `false`. Runtime-Modi des T3-Hosts: `approval-required`, `auto`, `full-access` (kein Accept-Edits; `supportedRuntimeModes` in `status.ts`).
- Katalog (`modelCatalog.ts` `discoverMuseModels`): eigener read-only Host (`readOnly:true`, Startup-Timeout 8 s), dann `model/list {}`; Antwort wird gegen Schema `{providerId, models:[{modelId, displayLabel, providerId, isDefault, variants?: string[]|"unknown", defaultReasoningEffort?, reasoningEffortVariants?:[{tier,description?}]}]}` dekodiert; `providerId` der Antwort muss `"meta"` sein, Zeilen mit anderem Provider oder doppelter `modelId` werden verworfen; `name` wird aus `displayLabel` gebildet (falls gleich der ID und mit `muse-` beginnend, in Titelform gebracht).
- Efforts: Labels `none/minimal/low/medium/high/xhigh/max/ultra → None/Minimal/Low/Medium/High/Extra High/Max/Ultra`. Wenn `variants` gemeldet und nicht `"unknown"`: diese Liste filtern; sonst Fallback `["low","medium","high","xhigh","max"]`, Default `"high"` (Konstanten `FALLBACK_EFFORTS`, `FALLBACK_DEFAULT_EFFORT` in `modelCatalog.ts`). `resolveMuseReasoningEffort` löst die Auswahl über den Capability-Descriptor `reasoningEffort` auf; ohne Descriptor-Auswahl kein Effort-Wert.
- Session-Start (`adapter.ts`): `nativeSessionId = requestedId ?? host.connection.mintCommandId()` (eigene UUIDv7 wird als `sessionId` verlangt zurückgesetzt bzw. mit `session/start` gesetzt; abweichende Antwort-ID ⇒ Fehler). Start-Params: `{workspaceRoot, config?, modelId?, providerId:"meta", approvalMode: museApprovalMode(runtimeMode), permissionProfile}`; Resume-Params: `{excludeItems:true, config?, permissionProfile}` an `session/resume` (History wird nicht mitgeladen); danach `session/setApprovalMode {mode}`. `history.noneReason==="projectionUnavailable"` ⇒ Fehler („Muse cannot stream this session because its live view is unavailable"). `sessionNotFound|notFound` beim Resume wird als „fehlende native Session" unterschieden (kein Host-Fehler).
- Approval-Mode-Mapping: `museApprovalMode: full-access→"allowAll", sonst "promptUnmatched"` (`sdk.ts`). Permission-Profile: `musePermissionProfile: full-access→":unrestricted", auto→":auto-review", sonst ":ask-me"` (Kommentar: „Select explicitly; Muse's default profile need not match the chosen runtime mode"). Auswahländerungen zur Laufzeit: `session/setModel {model:{modelId, providerId:"meta"}}` nur bei Modellwechsel vor dem Turn (kein `profileId`); Effort wird dagegen **pro Turn** als `turn/start.reasoningEffort` gesendet (kein `session/setReasoningEffort` im Adapter). Runtime-Moduswechsel während der Session werden abgelehnt („Runtime policy changes require a fresh Muse host"); neuer Host je Modus.
- Status-Probe (`status.ts`): erst `muse --version` (Timeout-Resolution des Hosts), dann Katalog über `discoverMuseModels`. MSP hat laut Kommentar kein Auth-Signal und liefert Kataloge auch ausgeloggt („MSP has no auth signal and serves cached models while logged out; failures surface on first turn") — Status `auth.status:"unknown"`, bei≥1 Modell `ready`, sonst `warning` mit Login-Hinweis. Versionsparser (`maintenance.ts`): bevorzugt `\b\d+\.\d+\.\d+-R\d+(?:\.\d+)?\b`, sonst generischer CLI-Parser; Vergleichbarkeit durch Umformung `-R<n>[.<m>] → -release.<n>.<m|0>`.

#### Eigenheiten / Workarounds (T3 Code)

- `MUSE_NO_AUTO_UPDATE=1` + Entfernen geerbten `META_API_KEY` (siehe oben); Update-Pfad ist Launcher-basiert und auf Windows deaktiviert (`maintenance.ts`: `if (!context || context.platform === "win32") return manual`; Launcher-Erkennung nur ≤128 KiB Datei mit `muse-code/launcher-` + `MUSE_SYNC_UPDATE` im Quelltext; erzwungenes Update über Env `MUSE_NO_AUTO_UPDATE=0, MUSE_SYNC_UPDATE=1, MUSE_UPDATE_INTERVAL_SECONDS=0` mit `--version`; Kanal-Manifest `https://api.meta.ai/muse-code/channels/<muse-stable|muse-canary>`, Versionsschema `^\d+\.\d+\.\d+-R\d+(?:\.\d+)?$`, 4-s-Timeout). Mise-Updates werden außerhalb von Windows über den generischen Resolver erkannt.
- Windows-Pfade: Verbatim-`workspaceRoot` (`\\?\`), native `realpath` gegen Schreibweisen-Korrektur („Native realpath also corrects filesystem case, which Muse validates" in `adapter.ts`); `.cmd`-Klammerung mit barem `@` bei Leerzeichenpfaden.
- SDK-Patch (s. o.) für `onProcessExit`/`onProcessSpawn` — im Repository als `patches/@muse-code__sdk@1.4.6.patch` versioniert.
- Fork/Rollback deaktiviert mit Begründung im Code: „Muse rejects completed-turn forks with InvalidCut; use portable handoff without rewinding" (`forkThread`/`rollbackThread` ⇒ Fehler). Nutzer-Doku (`docs/user/providers-muse.md`): „Forking starts a new session with copied conversation context; conversation rewind is not supported" — Adapter-Code und Doku widersprechen sich hier (Code: Fehler; Doku: portable Handoff). Beide Aussagen sind hier getrennt wiedergegeben.
- Fehlendes Live-View für Child-Sessions (Zitat oben zu Muse 1.4.4); Permission-Profile werden explizit gesetzt, weil der Muse-Default nicht zum gewählten Runtime-Modus passen muss; Compaction-Fehler werden als Turn-Fehlertext statt als Kommandofehler behandelt („The turn's terminal reports a declined compaction; only a broken host fails the command"); verlorene Wake-/Joined-Turns und Epochs gegen veraltete Hosts.
- Doku-Aussagen (`providers-muse.md`, auszugsweise): „Provider status does not verify login"; „Skills: Muse loads its own skills (`muse skills` on the host); they do not appear in the composer's `$` menu"; „Permission modes: Supervised asks before commands and edits; Auto uses Muse's own reviewer; Full access runs without approval prompts. Auto-accept edits is unavailable"; „T3 tools: Muse can use T3 Code's MCP tools when reachable (turns continue without them if unavailable)".

#### Gegenüberstellung der beiden Adapter (nur beobachtete Fakten)

| Aspekt | grok-build-vscode | t3code |
|---|---|---|
| — | `@muse-code/sdk` 1.3.0, `@agentclientprotocol/sdk` 1.4.0 | `@muse-code/sdk` 1.4.6 (+ eigener Patch) |
| — | Außen ACP (NDJSON), innen MSP | Direkt MSP, kein ACP |
| — | Adapter als separater Node-Prozess (`ELECTRON_RUN_AS_NODE=1`), SDK spawnt `muse serve` | SDK spawnt `muse serve` direkt im Server-Prozess |
| — | `userInputDialogs:false`; wartende UserInputs beim Resume = Fehlerpfad | `userInput/requested`→`userInput/answer` wird umgesetzt |
| — | Effort sessionweit (`session/setReasoningEffort`), Menü=volle Liste bei `unknown` | Effort je Turn (`turn/start.reasoningEffort`), Fallback `low..max`, Default `high` |
| — | Modellwechsel mit Provider-/Profil-Route | Modellwechsel mit `{modelId, providerId:"meta"}` (kein Profil), Profile explizit beim Start |
| — | Client-MCP abgelehnt; kein `sessionMcp` | `sessionMcp` angefordert, T3-Endpoint optional eingebettet |
| — | Fork mit `session/fork`+`leave` umgesetzt | `forkThread`/`rollbackThread` ⇒ Fehler (Code), Doku sagt portable Handoff |
| — | Child-Views via `view/subscribe|page` | Keine Child-Subsription (Kommentar zu Muse 1.4.4) |
| — | Windows: `cmd.exe /d /c <pfad>`, `--out .` gegen Quote-Strip | Windows: PATHEXT-Auflösung, `cmd.exe /d /c` mit `@`-Präfix bei Leerzeichen, `\\?\`-Roots |

---

## 4. Claude Code & MCP-Umgebung

### 4.1 Installation

```
where.exe claude → %USERPROFILE%\.local\bin\claude.exe
Get-Command claude → Name: claude.exe, CommandType: Application, Path: %USERPROFILE%\.local\bin\claude.exe
claude --version → 2.1.345 (Claude Code)   (ExitCode 0)
Datei: %USERPROFILE%\.local\bin\claude.exe, 307703968 Bytes, LastWriteTime 11.12.2026 02:41:45
%USERPROFILE%\.local\bin enthält außerdem: ccc.exe, cocoindex-code.exe, python3.12.exe
```

Installationsart: native Binary `claude.exe` unter `%USERPROFILE%\.local\bin` (kein npm-`claude.cmd`-Shim im `PATH`-Ergebnis). `claude --help` (erste 120 Zeilen gelesen) bestätigt u. a. `-p/--print` für Non-Interactive, `--effort <low|medium|high|xhigh|max>`, `--model`-Umfeld, `--mcp-config`, `--add-dir`, `--agents`, `--append-system-prompt`, `--dangerously-skip-permissions`, `--bg/--background` mit `claude attach|logs|stop|rm` und `claude agents`.

### 4.2 MCP-Befehle (exakt)

`claude mcp --help` (ExitCode 0):

```
Usage: claude mcp [options] [command]

Configure and manage MCP servers

Options:
  -h, --help                            Display help for command

Commands:
  add [options] <name> <commandOrUrl> [args...]
      Add an MCP server
  add-from-claude-desktop [options]     Import MCP servers from Claude Desktop
                                        (Mac and WSL only)
  add-json [options] <name> <json>      Add an MCP server (stdio, SSE, HTTP, or
                                        WebSocket) with a JSON string, or - to
                                        read it from stdin
  get <name>                            Get details about an MCP server.
                                        Unapproved .mcp.json servers are shown
                                        as ⏸ Pending approval and not connected
                                        to; approved servers are health-checked
                                        unless disabled for this project. In a
                                        folder you have not trusted, user,
                                        plugin, and managed stdio servers are
                                        not started and show Not checked.
  help [command]                        display help for command
  list                                  List configured MCP servers. Unapproved
                                        .mcp.json servers are shown as ⏸ Pending
                                        approval and not connected to; approved
                                        servers are health-checked unless
                                        disabled for this project. In a folder
                                        you have not trusted, user, plugin, and
                                        managed stdio servers are not started
                                        and show Not checked.
  login [options] <name>                Authenticate with an MCP server (HTTP,
                                        SSE, or claude.ai connector)
  logout <name>                         Clear stored OAuth credentials for an
                                        MCP server
  remove [options] <name>               Remove an MCP server
  reset-project-choices                 Reset all approved and rejected
                                        project-scoped (.mcp.json) servers
                                        within this project
  serve [options]                       Start the Claude Code MCP server
```

`claude mcp add --help` (ExitCode 0):

```
Usage: claude mcp add [options] <name> <commandOrUrl> [args...]

Add an MCP server to Claude Code.

Examples:
  # Add HTTP server:
  claude mcp add --transport http sentry https://mcp.sentry.dev/mcp

  # Add HTTP server with headers:
  claude mcp add --transport http corridor https://app.corridor.dev/api/mcp --header "Authorization: Bearer <TOKEN-EXAMPLE>"

  # Add stdio server with environment variables:
  claude mcp add my-server -e API_KEY=xxx -- node ./my-server.js

  # Add stdio server with subprocess flags:
  claude mcp add my-server -- my-command --some-flag arg1

  # Add HTTP server as a claude.ai connector:
  claude mcp add --web notion https://mcp.notion.com/mcp

Options:
  --callback-port <port>       Fixed port for OAuth callback (for servers
                               requiring pre-registered redirect URIs)
  --client-id <clientId>       OAuth client ID for HTTP/SSE servers
  --client-secret              Prompt for OAuth client secret (or set
                               MCP_CLIENT_SECRET env var)
  -e, --env <env...>           Set environment variables (e.g. -e KEY=value)
  -H, --header <header...>     Set headers for HTTP/SSE servers, repeat for more
                               (e.g. -H "X-Api-Key: abc123")
  -h, --help                   Display help for command
  -s, --scope <scope>          Configuration scope (local, user, or project)
                               (default: "local")
  -t, --transport <transport>  Transport type (stdio, sse, http). Defaults to
                               stdio.
  --web                        Add the server to claude.ai as a connector, not
                               to your Claude Code config (needs a claude.ai
                               sign-in on a paid plan)
```

`claude mcp add-json --help` (ExitCode 0):

```
Usage: claude mcp add-json [options] <name> <json>

Add an MCP server (stdio, SSE, HTTP, or WebSocket) with a JSON string, or - to
read it from stdin

Options:
  --client-secret      Prompt for OAuth client secret (or set MCP_CLIENT_SECRET
                       env var)
  -h, --help           Display help for command
  -s, --scope <scope>  Configuration scope (local, user, or project) (default:
                       "local")
```

`claude mcp list --help` (ExitCode 0): Nur `-h, --help`; Fließtext wie bei `get` oben (Pending-Approval-/Health-Check-/Trust-Verhalten).

Unterstützte Transporte (aus den Hilfen): `add`: `stdio`, `sse`, `http` (Default `stdio`); `add-json`: zusätzlich `WebSocket` (Format je Eingabe-JSON). Scopes: `local` (Default), `user`, `project`.

`claude mcp list` (Laufzeit): NICHT VERFÜGBAR / FEHLGESCHLAGEN — Prozess blieb bei `Checking MCP server health…` stehen und wurde zur Bereinigung beendet (kein Server-Listen-Ergebnis, kein ExitCode). Die Konfigurationsschema-Auswertung in 4.3 ersetzt diese Beobachtung nicht; sie stammt aus den Dateien selbst.

### 4.3 Bestehende MCP-Konfiguration (nur Schema)

- `%USERPROFILE%\.claude.json` existiert (212001 Bytes). Windows PowerShell 5.1 `ConvertFrom-Json` scheitert an case-insensitiven Duplikat-Schlüsseln (`Cannot convert the JSON string because a dictionary ... contains the duplicated keys 'C:/Users/...' and 'c:/Users/...'` — Pfade hier gekürzt/redigiert). Die Schema-Auswertung erfolgte daher mit Python `json.load` (case-sensitive), nur Top-Level-Key-Namen und `mcpServers`-Struktur, alle Werte außer Transport-Klassifikation redigiert.
- Top-Level-Key-Namen in `%USERPROFILE%\.claude.json` (Auswahl der für MCP relevanten; die Datei enthält daneben u. a. `machineID`, `userID`, `oauthAccount`, Caches/Metriken — deren Werte werden hier nicht wiedergegeben): `numStartups, installMethod, autoUpdates, mcpServers, projects, hasCompletedOnboarding, ...` (vollständige Key-Liste wurde im Lauf gelesen, ist für das Schema aber nicht erforderlich und enthält identifikationsnahe Keys; hier absichtlich nicht vollständig abgedruckt).
- `mcpServers` (User-Ebene, Top-Level): genau 1 Eintrag. Schema dieses Eintrags (Werte redigiert, nur Transport und Pfadform):

```json
{ "<server-name>": { "type": "http", "url": "https://[REDACTED-HOST]/mcp-server/http" } }
```

Der Server heißt `n8n` (Name ist generisch, kein Credential). Es gibt auf User-Ebene keinen `env`- oder `headers`-Block in diesem Eintrag (beobachtet: nur `type`, `url`).
- `projects`: 25 Einträge (Pfade nicht wiedergegeben). Kein Projekt trägt einen `mcpServers`-Block (beobachtet: 0 von 25).
- Projekt-`.mcp.json`: im aktuellen Workspace nicht vorhanden (Abschnitt 5); `%USERPROFILE%\.mcp.json` nicht vorhanden.
- `%USERPROFILE%\.claude\settings.json` (1709 Bytes), Top-Level-Keys exakt: `permissions, model, hooks, modelSettings, pluginConfigs, autoUpdatesChannel, skipDangerousModePermissionPrompt, theme, switchModelsOnFlag, agentPushNotifEnabled, idleCompactation`. Nicht-geheime Werte: `permissions.defaultMode` vorhanden (Wert hier nicht als Konfigurationsempfehlung wiedergegeben), `model: "haiku"`, `hooks` mit Key `PermissionRequest`, `modelSettings` mit 10 Modell-Keys (nur Key-Namen gelesen), `pluginConfigs` mit 1 Key (`n8n-knowledge-base@anthropic-plugin-directory`), `autoUpdatesChannel:"latest"`, `skipDangerousModePermissionPrompt:true`, `theme:"dark"`, `switchModelsOnFlag:false`, `agentPushNotifEnabled:true` (exakt `agentPushNotifEnabled`), `idleCompactation:false` (Schreibweise wie in der Datei).
- `%USERPROFILE%\.claude` (Verzeichnisnamen): `backups, cache, downloads, file-history, hooks, ide, plans, plugins, projects, session-env, sessions, shell-snapshots, skills, telemetry` und Dateien `.credentials.json` (12570 Bytes, Inhalt nicht gelesen), `.last-cleanup`, `.last-update-result.json`, `history.jsonl`, `mcp-needs-auth-cache.json`, `settings.json`.

---

## 5. Aktuelles Projektverzeichnis

```
Get-Location → %USERPROFILE%\Documents\Muse-code-Teams
Get-ChildItem -Force → (keine Einträge)   Anzahl Top-Level: 0
Test-Path .git → False
rekursive Liste Tiefe 1 → (leer)
```

D. h.: Das aktuelle Arbeitsverzeichnis ist leer. Es gibt kein Git-Repository, keine Dateien, keine `.mcp.json`, keine `.muse/`-Konfiguration und keine Vorarbeiten. Die einzige erzeugte Datei in diesem Verzeichnis ist dieser Bericht (`discovery-report.md`).

---

## Anhang A: NICHT VERFÜGBAR / FEHLGESCHLAGEN

| Punkt | Ergebnis |
|---|---|
| — | `bun`, `yarn`, `deno`, `ninja`, `clang/clang-cl/llvm-ar/lld-link/gcc` im PATH: nicht gefunden (exacte Fehlermeldungen in 1.3/1.4) |
| — | Tauri CLI (`cargo tauri --version`, globaler `tauri`): NICHT VERFÜGBAR — `error: no such command: tauri` bzw. nicht erkannt |
| — | NSIS (`makensis -VERSION`, Standardpfade): NICHT VERFÜGBAR — nicht im PATH, `makensis.exe` an allen geprüften Pfaden abwesend |
| — | `muse exec --provider echo --list-models`: ExitCode 1, `provider echo has no model catalog` |
| — | `muse exec --provider local --list-models`: ExitCode 1, `Local models are disabled...` |
| — | `muse exec --reasoning-effort none` (Provider meta): ExitCode 2, stdout leer, stderr Ablehnung + Root-Hilfe |
| — | `muse model-profile show` ohne Modell: ExitCode 2, `error: a model id is required` + Usage |
| — | `claude mcp list` (Live-Liste): hängte bei `Checking MCP server health…`, wurde beendet; kein Listen-Output |
| — | `ConvertFrom-Json` auf `%USERPROFILE%\.claude.json` in PS 5.1: FEHLGESCHLAGEN (case-insensitive Duplikat-Keys); Auswertung erfolgte per Python |
| — | Inhalt von `%USERPROFILE%\.claude\.credentials.json`, `auth.json`-Tokenwerte, `.credential`-Datei im Model-Catalog, `gh`-Token: nicht gelesen bzw. redigiert — absichtlich nicht ermittelt |
| — | Inhalt der in MSP `session/list` enthaltenen fremden Session-Titel/Prompts: in der Probe sichtbar geworden, hier absichtlich nicht wiedergegeben |

## Anhang B: Was die Beobachtungen nicht hergeben

- Keine Aussage zu Ladezeiten/Performance jenseits der gemessenen Testläufe (exec-Dauern in 2.6, Probe-Dauern implizit).
- Keine Aussage dazu, ob die Windows-Sandbox-Einschätzung des Grok-Adapters (1.3.0) für die installierte 1.4.28 noch zutrifft — die CLI meldet `ready`, der Adapter nimmt das Gegenteil an (beide Fakten dokumentiert).
- Keine vollständige Wiedergabe der 426 MSP-`$defs` und aller `muse-*`-Tests; die Methoden-/Notification-Listen und die Kern-Interfaces sind vollständig, Detailfelder einzelner seltener Item-Kinds stehen nur im Schemaexport unter `%TEMP%` (nach Bereinigung nicht mehr vorhanden, jederzeit per `muse schema generate-{json-schema,ts}` reproduzierbar).
- Keine Aussage zu nicht ausgeführten Subcommands (z. B. `muse login`, `muse sandbox windows setup`, `muse init`, `muse voice transcribe` wurden nur über `--help` dokumentiert, nicht ausgeführt).

