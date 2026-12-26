# Changelog

## 0.2.0

- The licence is Apache-2.0 instead of MIT
- A setup program for Windows and a `.deb` package for Debian and Ubuntu
- The Mac package also runs on Macs with an Intel processor.
- Package for Windows (x86_64). There `run` stays until the command ends, and the private key has to be readable by its owner only.
- Installation with Homebrew and Scoop.

## 0.1.0

First version.

- Encrypts a `.env` file to one or more [age](https://age-encryption.org) keys and deletes the plaintext after checking that it can be recovered.
- Adds, changes, generates, renames and removes variables without writing plaintext to disk, one by one or in the full-screen `browse`.
- Hands all or selected variables to a single command with `run`, from one vault or from several layered ones.
- Keeps separate vaults for environments, and compares names and values without showing any value.
- Manages who can open a vault. Hybrid post-quantum keys and classic X25519 keys both work.
- Protects the private key file with a passphrase if wanted.
- Finds common mistakes with `doctor`, shows names in `git diff`, and prints shell completions.
