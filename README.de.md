<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="">

<h1>Coffer Vault</h1>

Hält Ihre `.env`-Datei mit age verschlüsselt und gibt die Variablen nur an den Befehl, den Sie starten.

[Website (Englisch)](https://coffer-vault.nafru.com/en/) | [Download](https://github.com/0furkancolak/coffer-vault/releases/latest) | [Sponsern](https://github.com/sponsors/nafrucom)

[English](README.md) | [Türkçe](README.tr.md) | Deutsch

[![Version](https://img.shields.io/github/v/release/0furkancolak/coffer-vault)](https://github.com/0furkancolak/coffer-vault/releases/latest)
[![CI](https://github.com/0furkancolak/coffer-vault/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/coffer-vault/actions/workflows/ci.yml)
[![Lizenz](https://img.shields.io/badge/Lizenz-Apache--2.0-blue)](LICENSE)

</div>

![Coffer Vault listet die Namen in einem Tresor, vergleicht sie ohne Anzeige der Werte mit dem Produktionstresor und startet damit einen Befehl](docs/ekran.png)

## Warum

Datenbankadresse, API-Schlüssel und Sitzungsgeheimnis liegen im Klartext in Ihrem Projektordner. Die Datei kann aus Versehen in einen Commit oder in ein Backup geraten, und wenn jemand aus dem Team sie braucht, wandert sie durch den Chat.

Coffer Vault verschlüsselt die Datei mit [age](https://age-encryption.org) und löscht die lesbare Fassung. Die Variablen werden nur übergeben, während Sie einen Befehl ausführen, und nur an diesen Befehl. Die verschlüsselte Datei kann in Git liegen, und alle im Team öffnen sie mit dem eigenen Schlüssel.

## Funktionen

- **Nur Namen sind sichtbar.** Kein Befehl gibt einen Wert aus oder nimmt ihn als Argument entgegen. Werte kommen aus einer verdeckten Eingabe, einer Pipe oder einer Datei.
- **Eine gewöhnliche age-Datei.** Auch `age -d` öffnet den Tresor. Eigene Kryptografie enthält das Projekt nicht.
- **Bearbeiten ohne Klartext auf der Festplatte.** `set`, `generate`, `rename`, `unset`, `merge` und die Vollbildliste `browse` ändern den Tresor direkt.
- **Mehrere Umgebungen.** `--env prod` verwendet `.env.prod.age`, `diff prod` vergleicht zwei Tresore anhand der Namen, und `--overlay` legt sie übereinander.
- **Mehrere Personen.** `add-recipient` und `remove-recipient` bestimmen, wessen Schlüssel den Tresor öffnet.
- **Prüfungen für die CI.** `check` vergleicht die Namen mit `.env.example`, `doctor` sucht nach häufigen Fehlern. Beide enden mit Exit-Code 3, wenn etwas nicht stimmt.
- **Vorsichtiges Schreiben.** Das Original `.env` wird erst gelöscht, nachdem der neue Tresor mit Ihrem Schlüssel geöffnet und verglichen wurde. Bricht das Schreiben ab, bleibt der alte Tresor erhalten.

## Installation

**macOS und Linux** mit [Homebrew](https://brew.sh):

```sh
brew install 0furkancolak/tap/coffer-vault
```

**Windows** mit [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install coffer-vault
```

**Installationsprogramme und Archive** finden Sie auf [der Seite der neuesten Version](https://github.com/0furkancolak/coffer-vault/releases/latest):

| System | Datei |
| --- | --- |
| Windows (x86_64) | `-setup.exe`, installiert nur für Ihr Benutzerkonto und trägt das Programm in `PATH` ein |
| Debian und Ubuntu (x86_64) | `.deb` |
| Andere Linux-Systeme (x86_64, glibc 2.35 oder neuer) | `.tar.gz` |

Das Mac-Paket ist signiert und von Apple beglaubigt. Die Windows-Dateien sind nicht signiert, deshalb warnt Windows, wenn Sie eine von Hand heruntergeladene Datei öffnen. Ob ein Download unbeschädigt ist, können Sie mit der Datei `SHA256SUMS` auf derselben Seite prüfen.

**Aus dem Quellcode** mit Rust 1.89 oder neuer:

```sh
git clone https://github.com/0furkancolak/coffer-vault
cd coffer-vault
cargo install --locked --path .
```

## Schnellstart

```sh
coffer-vault init                      # privaten Schlüssel anlegen, öffentlichen ausgeben
coffer-vault encrypt                   # aus .env wird .env.age, danach wird .env gelöscht
coffer-vault run -- ./server           # die Variablen nur an diesen Befehl geben
coffer-vault set PORT                  # Wert hinzufügen oder ändern, mit verdeckter Eingabe
coffer-vault list                      # die Namen ausgeben
coffer-vault doctor                    # nach häufigen Fehlern suchen
```

`encrypt` **löscht** die lesbare `.env`, sobald der Tresor geschrieben ist. Mit `--keep-source` bleibt sie liegen.

Ihr privater Schlüssel liegt in `~/.config/coffer-vault/identity.txt`. Bewahren Sie eine sichere Kopie davon auf. `init --passphrase` schützt diese Datei mit einer Passphrase. Sind alle Schlüssel eines Tresors verloren oder ist die Passphrase vergessen, lässt sich nichts wiederherstellen.

Um eine Person aus dem Team aufzunehmen, verwenden Sie den öffentlichen Schlüssel, den `coffer-vault public-key` auf ihrem Rechner ausgibt:

```sh
coffer-vault add-recipient "$(cat team.pub)"
```

## Grenzen

- **Ohne Passphrase liegt der private Schlüssel im Klartext auf der Festplatte.**
- **Entfernte Personen können alte Kopien eines Tresors weiterhin öffnen.** Verlässt jemand das Team, müssen auch die Geheimnisse geändert werden.
- **Das Löschen von `.env` beseitigt nicht jede Spur.** Festplattenblöcke, Backups, Snapshots und der Git-Verlauf können alte Kopien enthalten. `doctor` meldet eine lesbare `.env` im Git-Verlauf, bereinigt ihn aber nicht.
- **age beweist nicht, wer einen Tresor geschrieben hat.** Wer Ihren öffentlichen Schlüssel kennt und Schreibzugriff hat, kann den Tresor durch einen eigenen ersetzen.
- Die Umgebung eines laufenden Befehls können andere Prozesse desselben Benutzerkontos und root lesen. Unter macOS und Linux werden Werte nicht aus dem Arbeitsspeicher gelöscht.
- Auf einem exFAT-Laufwerk kann macOS weder Tresor noch Schlüssel neu anlegen, und Windows kann einen Schlüssel dort nicht verwenden.
- SSH- und Plugin-Schlüssel werden nicht unterstützt. Klassische `age1...`-Schlüssel und die neueren `age1pq`-Schlüssel passen nicht in denselben Tresor.
- Das Bearbeiten in `$EDITOR` und das automatische Laden beim Betreten eines Ordners fehlen mit Absicht.
- **Unter Windows hat es noch niemand von Hand benutzt.** Die Tests laufen dort auf einem Rechner von GitHub mit Windows Server 2022. Der Intel-Teil des Mac-Pakets wurde nur mit Rosetta gestartet, nie auf einem echten Intel-Mac benutzt.

Einzelheiten zu jedem System stehen in der [vollständigen Liste](docs/usage.md#limits).

## Dokumentation

- [Referenz auf Englisch](docs/usage.md): alle Befehle und Optionen, Umgebungen, git diff, Passphrasen, das Format der `.env`-Datei, die Funktionsweise und sämtliche Grenzen. Eine deutsche Fassung gibt es nicht.
- [Änderungen](CHANGELOG.md) (Englisch)
- [Sicherheit](SECURITY.md) (Englisch)

## Mitmachen

Fehler und Ideen können Sie als [Issue](https://github.com/0furkancolak/coffer-vault/issues) melden. Bevor Sie eine Änderung einreichen, sollten `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` und `cargo test --locked` fehlerfrei durchlaufen. Sicherheitslücken gehören nicht in ein öffentliches Issue. Wie Sie sie vertraulich melden, steht in [SECURITY.md](SECURITY.md).

## Unterstützen

Coffer Vault ist kostenlos. Wenn Ihnen das Programm hilft, können Sie die Arbeit über [GitHub Sponsors](https://github.com/sponsors/nafrucom) unterstützen. Alle Funktionen bleiben in jedem Fall kostenlos.

## Lizenz

[Apache-2.0](LICENSE). Die Lizenzen der enthaltenen Bibliotheken stehen in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Entwickelt von [Nafru](https://nafru.com). Für alles andere gibt es die [Kontaktseite](https://nafru.com/de/kontakt).
