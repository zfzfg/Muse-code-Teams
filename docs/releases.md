# Debian-Releases

`pnpm tauri build` erzeugt unter Linux das Debian-Paket in
`target/release/bundle/deb/`. Für denselben Build wie auf GitHub verwende
Debian 12 (amd64), die [Tauri-Systemabhängigkeiten][tauri] und die im
[Workflow](../.github/workflows/release.yml) festgelegten Tool-Versionen.

GitHub Actions baut und testet das Paket bei Pushes auf `main`, bei Pull
Requests und bei manuell gestarteten Läufen. Das Paket steht im Workflow-Lauf
als Artefakt `muse-code-teams-debian-amd64` bereit. Ein Push eines Tags
`v<VERSION>`, der zur Version in `src-tauri/tauri.conf.json` passt, hängt
das geprüfte Paket automatisch an ein GitHub Release.

Ein erfolgreicher Build auf `main` speichert die kompilierten Rust-Abhängigkeiten
für Folgeläufe und Release-Tags. Neuere Pushes auf denselben Branch ersetzen
noch laufende Builds. Jeder Release durchläuft den Debian-Installationstest.

Das heruntergeladene Paket lässt sich mit `sudo apt install ./DATEINAME.deb`
installieren. Die App startet aus dem Anwendungsmenü oder mit
`muse-code-teams`. Für Agenten-Aufgaben wird eine separat installierte
Muse-CLI benötigt. Ihren Pfad kann man in den Einstellungen hinterlegen.

[tauri]: https://v2.tauri.app/start/prerequisites/#linux
