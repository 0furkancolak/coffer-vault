# coffer-vault

.env dosyalarını şifreli saklar (direnv + age).

## Requirements

- Encrypt a `.env` file to one or more recipients with the `age` crate. Do not write cryptographic primitives.
- Commands: create an identity (file mode 0600), encrypt, edit a value, list variable names without values, and `run -- <command>` that passes the variables only to that child process.
- Write files atomically so a failure never loses the previous version. Never leave plaintext on disk.
- Parse quoting, comments and `export` correctly, and reject malformed lines with a line number.
- Values never appear in logs, errors or process arguments.

### Second iteration

- `unset NAME` and `rename OLD NEW`, keeping comments and order.
- `run --only NAME1,NAME2` passes only the selected variables to the command.
- `check` compares the names in the vault with a file such as `.env.example`. It prints missing and extra names, never values, and has a meaningful exit code for pre-commit and CI.
- `merge <file>` adds new and changed variables of a plaintext `.env` to the vault, prints which names were added or changed, and deletes the source as safely as `encrypt` does.
- The identity file can be protected with a passphrase through age's own support: `init --passphrase` for a new one and `protect` for an existing one. Without a terminal the error says so.
- Existing vault files keep opening. A full disk or a kill in the middle of any new command loses nothing.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
