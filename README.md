<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="">

<h1>Coffer Vault</h1>

Keeps your `.env` file encrypted with age and hands the variables only to the command you run.

[Website](https://coffer-vault.nafru.com/en/) | [Download](https://github.com/0furkancolak/coffer-vault/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

English | [Türkçe](README.tr.md) | [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/0furkancolak/coffer-vault)](https://github.com/0furkancolak/coffer-vault/releases/latest)
[![CI](https://github.com/0furkancolak/coffer-vault/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/coffer-vault/actions/workflows/ci.yml)
[![Licence](https://img.shields.io/badge/Licence-Apache--2.0-blue)](LICENSE)

</div>

![Coffer Vault lists the names in a vault, compares them with the production vault without showing values, and runs a command with them](docs/ekran.png)

## Why

The database URL, an API key and the session secret all sit in your project folder as plain text. The file can be committed by accident or end up in a backup, and when a colleague needs it, it travels through chat.

Coffer Vault encrypts the file with [age](https://age-encryption.org) and deletes the readable one. The variables are handed over only while you run a command, and only to that command. The encrypted file can live in git, and each colleague opens it with their own key.

## Features

- **Names only.** No command prints a value or takes one as an argument. Values come from a hidden prompt, a pipe or a file.
- **An ordinary age file.** `age -d` opens a vault too. The project contains no cryptography of its own.
- **Edits without plaintext on disk.** `set`, `generate`, `rename`, `unset`, `merge` and the full-screen `browse` change the vault directly.
- **Several environments.** `--env prod` uses `.env.prod.age`, `diff prod` compares two vaults by name, and `--overlay` stacks one on another.
- **Several people.** `add-recipient` and `remove-recipient` decide whose key opens the vault.
- **Checks for CI.** `check` compares the names with `.env.example`, and `doctor` looks for common mistakes. Both exit with 3 when something is wrong.
- **Careful writing.** The original `.env` is deleted only after the new vault was opened with your key and compared. An interrupted write leaves the old vault in place.

## Install

**macOS and Linux**, with [Homebrew](https://brew.sh):

```sh
brew install 0furkancolak/tap/coffer-vault
```

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install coffer-vault
```

**Installers and archives** are on [the page of the latest release](https://github.com/0furkancolak/coffer-vault/releases/latest):

| System | File |
| --- | --- |
| Windows (x86_64) | `-setup.exe`, installs for your user and adds the program to `PATH` |
| Debian and Ubuntu (x86_64) | `.deb` |
| Other Linux (x86_64, glibc 2.35 or newer) | `.tar.gz` |

The Mac package is signed and notarized by Apple. The Windows files are not signed, so Windows warns when you open a copy you downloaded by hand. You can check a download against the `SHA256SUMS` file on the same page.

**From source**, with Rust 1.89 or newer:

```sh
git clone https://github.com/0furkancolak/coffer-vault
cd coffer-vault
cargo install --locked --path .
```

## Quick start

```sh
coffer-vault init                      # create your private key and print the public one
coffer-vault encrypt                   # turn .env into .env.age, then delete .env
coffer-vault run -- ./server           # give the variables to this command only
coffer-vault set PORT                  # add or change a value, asked without showing it
coffer-vault list                      # print the names
coffer-vault doctor                    # look for common mistakes
```

`encrypt` **deletes** the readable `.env` once the vault is written. `--keep-source` leaves it in place.

Keep a safe copy of your private key, which is in `~/.config/coffer-vault/identity.txt`. `init --passphrase` protects this file with a passphrase. A vault whose keys are all lost, or a forgotten passphrase, cannot be recovered.

To let a colleague in, add the public key that `coffer-vault public-key` prints on their computer:

```sh
coffer-vault add-recipient "$(cat colleague.pub)"
```

## Limits

- **The private key is stored in plaintext unless you set a passphrase.**
- **Removed people can still open old copies of a vault.** Change the secrets as well when somebody leaves.
- **Deleting `.env` does not erase every trace.** Disk blocks, backups, snapshots and the git history may still hold old copies. `doctor` reports a readable `.env` in the git history but does not clean it.
- **age does not prove who wrote a vault.** Somebody with your public key and write access can replace it with their own.
- The environment of a running command can be read by other processes of the same user and by root. On macOS and Linux, values are not wiped from memory.
- On an exFAT disk, macOS cannot create a new vault or key, and Windows cannot use a key.
- SSH and plugin keys are not supported, and classic `age1...` keys cannot share a vault with the newer `age1pq` keys.
- There is no editing in `$EDITOR` and no loading when you enter a folder, on purpose.
- **Nobody has used it by hand on Windows yet.** The tests run there on a Windows Server 2022 machine of GitHub. The Intel half of the Mac package was only started with Rosetta, never used on a real Intel Mac.

The [full list](docs/usage.md#limits) has the details for each system.

## Documentation

- [Usage](docs/usage.md): every command and option, environments, git diff, passphrases, the `.env` format, how it works and the full list of limits.
- [Changelog](CHANGELOG.md)
- [Security policy](SECURITY.md)

## Contributing

Bug reports and ideas are welcome as [issues](https://github.com/0furkancolak/coffer-vault/issues). Before you send a change, please run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. Security problems do not belong in a public issue. [SECURITY.md](SECURITY.md) describes how to report them privately.

## Support

Coffer Vault is free. If it helps you, you can support the work through [GitHub Sponsors](https://github.com/sponsors/nafrucom), and every feature stays free either way.

## Licence

[Apache-2.0](LICENSE). The licences of the included libraries are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Made by [Nafru](https://nafru.com). For anything else, use the [contact page](https://nafru.com/en/contact).
