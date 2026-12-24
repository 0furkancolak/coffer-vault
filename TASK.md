# coffer-vault

.env dosyalarını şifreli saklar (direnv + age).

## Requirements

- Encrypt a `.env` file to one or more recipients with the `age` crate. Do not write cryptographic primitives.
- Commands: create an identity (file mode 0600), encrypt, edit a value, list variable names without values, and `run -- <command>` that passes the variables only to that child process.
- Write files atomically so a failure never loses the previous version. Never leave plaintext on disk.
- Parse quoting, comments and `export` correctly, and reject malformed lines with a line number.
- Values never appear in logs, errors or process arguments.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
