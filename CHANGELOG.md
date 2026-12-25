# Changelog

## 0.1.0 (not released yet)

First version.

- Encrypts a `.env` file to one or more [age](https://age-encryption.org) keys and deletes the plaintext after checking that it can be recovered.
- Adds, changes, generates, renames and removes variables without writing plaintext to disk, one by one or in the full-screen `browse`.
- Hands all or selected variables to a single command with `run`, from one vault or from several layered ones.
- Keeps separate vaults for environments, and compares names and values without showing any value.
- Manages who can open a vault. Hybrid post-quantum keys and classic X25519 keys both work.
- Protects the private key file with a passphrase if wanted.
- Finds common mistakes with `doctor`, shows names in `git diff`, and prints shell completions.
