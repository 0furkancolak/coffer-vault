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

### Third iteration

- Environments: `--env prod` selects `.env.prod.age`, and `envs` lists the environments that exist.
- `diff` compares the vault with another vault or a `.env` file. It prints names and whether values are equal, never values.
- `generate NAME` stores a random value of a chosen length and alphabet without showing it. The randomness comes from the operating system.
- `recipients`, `add-recipient` and `remove-recipient`. Nobody can remove their own key.
- Classic `age1...` (X25519) recipients and identities work next to the hybrid ones.
- `set` can read a value from a file and can ask for several variables in one write.
- `run --overlay` layers several vaults in a documented order, and `run --require` refuses to start when a name is missing or empty.
- `doctor` finds common mistakes: an unusable key or vault, plaintext tracked or not ignored by git, leftover files.
- `textconv` lets `git diff` show names only. The README explains the setup, the program never changes the git configuration.
- `list --json` includes when each variable last changed, if that is known.
- `browse` is a full-screen list with search, set, rename and unset. It shows no value and no value length.
- `completions` prints shell completion scripts.
- The rules above stay as they are: no value on the screen, in logs, errors or arguments, no plaintext on disk (so no `$EDITOR`), variables only for the child process (so no automatic loading), no cryptography written here.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
