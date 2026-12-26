<p align="center"><img src="assets/logo/logo.svg" width="160" alt="coffer-vault logo"></p>

# coffer-vault

[Türkçe, with the full documentation](README.md)

A small command line tool that keeps a `.env` file encrypted with [age](https://age-encryption.org) and hands its variables to a single command, without writing them to disk in plaintext.

- Values are never printed, logged or taken as arguments. Commands show names only.
- A vault is an ordinary age file, so `age -d` opens it too.
- Several people, several environments and passphrase-protected keys are supported.

## Install

**macOS and Linux**, with [Homebrew](https://brew.sh). The Mac package runs on Apple Silicon and Intel:

```sh
brew install 0furkancolak/tap/coffer-vault
```

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install coffer-vault
```

Installers are on [the page of the latest release](https://github.com/0furkancolak/coffer-vault/releases/latest): `-setup.exe` for Windows, `.deb` for Debian and Ubuntu. The Windows file is not signed, so Windows warns when it is opened.

Packages for Macs (Apple Silicon and Intel), Windows (x86_64) and x86_64 Linux (glibc 2.35 or newer) are on the [releases page](https://github.com/0furkancolak/coffer-vault/releases). Unpack one and put `coffer-vault` in a folder on your `PATH`:

```sh
tar xzf coffer-vault-*-x86_64-unknown-linux-gnu.tar.gz    # on a Mac: unzip coffer-vault-*-apple-darwin.zip
sudo mkdir -p /usr/local/bin    # may be missing on a new Mac
sudo install coffer-vault-*/coffer-vault /usr/local/bin/
```

The Mac package is signed and approved by Apple. The Windows package is not signed, so Windows warns when a copy downloaded by hand is opened.

From source, with Rust 1.89 or newer:

```sh
cargo install --locked --git https://github.com/0furkancolak/coffer-vault
```

## Examples

```sh
coffer-vault init                        # create a private key, print the public key
coffer-vault encrypt                     # .env becomes .env.age, then .env is deleted
coffer-vault list                        # names only
coffer-vault set PORT                    # asks for the value without showing it
coffer-vault generate SESSION_KEY        # store a random value
coffer-vault run -- ./server             # only this command gets the variables
coffer-vault --env prod encrypt          # .env.prod becomes .env.prod.age
coffer-vault diff prod                   # same, different, missing or extra names
coffer-vault run --overlay prod --require DB_URL -- ./server
coffer-vault add-recipient "$(cat colleague.pub)"
coffer-vault browse                      # full-screen list
coffer-vault doctor                      # look for common mistakes
```

`encrypt` deletes the plaintext file once the vault is known to be readable with your key. `--keep-source` keeps it. `coffer-vault help <command>` explains every option. `check`, `diff` and `doctor` exit with 3 when they find something, so they fit into CI.

## Limits

- It was developed on Linux. On macOS 27.3, Apple M4, the tests and most commands were run, the hidden prompts and `browse` on a pseudo terminal. Not tried on macOS: installing a ready package, core dumps, and a power failure during a write. The Intel half of the Mac package was tried with Rosetta, not on a real Intel Mac.
- **On Windows nobody has used it by hand.** The tests run on a Windows Server 2022 machine of GitHub, the hidden prompts and `browse` on a pseudo console.
- Windows cannot turn a process into another one, so `run` waits for the command, passes on its exit code and ends it when coffer-vault itself is ended. It clears the memory it gives back before that. Copies on the stack and the copy of the environment that Windows makes may remain.
- On Windows the private key is refused if anybody but you, SYSTEM and the administrators can open the file. FAT and exFAT disks have no access lists, so the key cannot be used there. Of two variables whose names differ only in case, a command receives one. There is no completion script for PowerShell.
- The Windows console does not say what was pasted. `browse` takes keys that arrive very quickly for pasted text, which can go wrong over a slow remote desktop. `--from-file` is safer for values with several lines.
- On macOS, `init` and `encrypt` cannot create a new file on an exFAT disk. They fail and leave `.env` in place. Existing vaults can be edited there.
- Deleting a file does not erase its disk blocks, backups or git history.
- Removed recipients can still open old copies of a vault, so change the secrets as well.
- The private key is stored in plaintext unless you set a passphrase. On macOS and Linux, values are not wiped from memory.
- age does not prove who wrote a vault. Somebody with your public key and write access can replace it.
- Classic and hybrid keys cannot be mixed in one vault, a rule of age. SSH and plugin keys are not supported.
- There is no `$EDITOR` mode and no automatic loading when you enter a folder, on purpose.

The [Turkish README](README.md) has the complete list.

## License

[Apache-2.0](LICENSE). The licenses of the libraries are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Please report security problems as described in [SECURITY.md](SECURITY.md).
