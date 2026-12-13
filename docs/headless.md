# MCT ohne Desktop ab 0.1.1

Im Repository mit installiertem Rust und eingerichteter Muse-CLI bauen und starten.

```sh
cargo build --locked --release -p mct-mcp --bin mygui-mct-server
umask 077
MYGUI_MCT_MAX_AGENTS=12 ./target/release/mygui-mct-server
```

Der Server lauscht auf `http://127.0.0.1:47821/mcp`. Er verwendet den Port,
den Muse-Pfad und die Standardrechte aus `settings.json`. Unter Linux liegt
die Datei normalerweise in `~/.local/share/muse-code-teams/`, unter Windows
in `%LOCALAPPDATA%\Muse-Code-Teams\`. Beim ersten Start erzeugt MCT
`bearer_token`. Der Client sendet `Authorization: Bearer <Token>`.
Bei deaktivierter Authentifizierung verweigert das Binary den Start.
Für den Dienst ein eigenes Benutzerkonto mit eingerichtetem Muse verwenden.
Der Dienst braucht freie Ports und ein beschreibbares Datenverzeichnis.

## Einstellungen beim Start

* `MYGUI_MCT_MAX_AGENTS` überschreibt `max_concurrent_agents` (1 bis 64).
  Bereits der Verbindungsaufbau belegt einen Platz.
* `MYGUI_MUSE_PIN` erwartet die **genaue Modell-ID** aus `mct_list_models`.
  Den Katalog vor dem Aktivieren prüfen. Die Sperre verlangt Provider
  `meta`, Effort `max` und `default_permission_mode` aus den Einstellungen.
  Ohne verfügbare passende Katalogroute verweigert MCT den Start des Agenten.
  Abweichende Anfragen erhalten `model_rejected`. Ohne Variable gilt keine Sperre.
* `MCT_DRAIN_SECS` gibt laufenden Agenten nach SIGTERM oder Strg+C
  standardmäßig 600 Sekunden. Neue Starts erhalten `draining`. Danach
  stoppt MCT verbleibende Agenten. Eine abgebrochene Sitzung wird nicht fortgesetzt.

Headless-Teams liegen in `headless-teams/` neben den Einstellungen. Für
jede Lane mit `mct_create_team` den Workspace angeben und die ID speichern.
MCT prüft den aufgelösten Startpfad gegen das Teamverzeichnis einschließlich
Unterverzeichnissen. Das begrenzt das Arbeitsverzeichnis. Für Dateizugriffe
und Prozesse bleibt die Betriebssystem-Sandbox erforderlich. Ein externer
Client mit Token kann selbst Teams anlegen. Vor einem unbeaufsichtigten
Lauf prüfen, ob der gewählte Modus Rückfragen oder Freigaben erfordert.

## Betrieb als systemd-Dienst

Beispiel für einen Benutzer-Dienst. Binary nach `~/bin/` installieren und
sicherstellen, dass `muse_path` auf die gewünschte CLI bzw. den Wrapper zeigt.

```ini
[Unit]
Description=Muse Code Teams MCP

[Service]
ExecStart=%h/bin/mygui-mct-server
WorkingDirectory=%h
Environment=MYGUI_MCT_MAX_AGENTS=12
Environment=MCT_DRAIN_SECS=600
UMask=0077
KillMode=mixed
TimeoutStopSec=630
Restart=on-failure

[Install]
WantedBy=default.target
```

Mit `KillMode=mixed` bekommt zuerst der Server SIGTERM. systemd räumt
verbliebene Prozesse der Dienstgruppe beim Beenden auf. Die Stopfrist muss
die Wartezeit und das Schließen der Hosts abdecken. Der Server beendet
keine fremden Prozesse anhand des Namens. Bereits verwaiste Prozesse aus
anderen Dienstgruppen müssen getrennt geprüft werden.

Ein Headless-Agent schließt nach dem Turn seinen Host samt Unix-Prozessgruppe
bzw. Windows-Job. Folgeaufgaben als neuen Agenten starten. Die Desktop-App
behält reguläre Sitzungen für Folgefragen. Getrennt gestartete Daemons
mit eigener Prozessgruppe können länger leben.

## MCP für Wartungsläufe

* Fehler liefern zusätzlich zum Text `structuredContent.code`. Bei
  `concurrency_limit` stehen `active` und `limit` daneben. Weitere Codes
  sind `team_not_found`, `workspace_rejected`, `model_rejected`,
  `draining` und `tool_error`.
* `mct_list_agents` liefert jetzt Kurzfassungen, standardmäßig die neuesten
  100 Einträge. Filter sind `team_id`, `status` und `limit` (1 bis 1000).
  Vollständige Details über `mct_get_agent_status` laden. Externe Clients
  sehen die globale Belegung und `serve_processes`. Dieser Zähler umfasst
  von MCT verwaltete Agenten-Hosts bis zum Abschluss der Bereinigung.
  Er ist keine systemweite Prozesszählung.
* `mct_wait_any` wartet auf die nächste Abschlussmeldung, optional pro
  `team_id`. Nach `timed_out` oder `resync` die Liste abgleichen.
  Für bereits bekannte IDs eignet sich `mct_wait_agents`.
* `mct_spawn_agent` mit `wait: true` wartet höchstens `wait_timeout_secs`
  (Standard 600, alter Name `timeout_secs`). Mit `wait: false` wird dieser
  Wert ignoriert. Nur das optionale `run_timeout_secs` begrenzt den Turn
  und schließt die Sitzung nach dem Turn. Obergrenze jeweils 86400 Sekunden.
* Mit `depends_on` eine Agenten-ID aus demselben expliziten Team angeben.
  Der Aufruf wartet vor dem Spawn bis zu `dependency_timeout_secs`
  (Standard 600) auf erfolgreichen Abschluss. Der Client muss die
  HTTP-Verbindung dafür offen halten. Der Vorgängerbericht wird nicht
  automatisch in den Prompt kopiert.
* Bei `result_schema` fordert MCT eine reine JSON-Antwort an. Nur eine
  passende Antwort landet in `result`, sonst endet der Agent mit `failed`.
  Inline-Schemas verwenden. Beispiel für einen Review nach einem Worker

```json
{
  "team_id": "<Team-ID>",
  "depends_on": "<Worker-ID>",
  "prompt": "Prüfe die Änderungen im Workspace und melde das Ergebnis.",
  "result_schema": {
    "type": "object",
    "required": ["ok"],
    "properties": {"ok": {"type": "boolean"}}
  },
  "run_timeout_secs": 5400
}
```

`initial_context_used` ist der erste von Muse gemeldete Tokenstand.
`prompt_bytes` in der Übersicht misst die UTF-8-Länge des Aufgabenprompts
einschließlich einer etwaigen Schemaanweisung. Muse liefert hier keine
getrennten Tokenzahlen für Systemprompt, Tools und Workspace-Inhalte.
