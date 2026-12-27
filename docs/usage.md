# Coffer Vault: usage

[Main page](../README.md) | [Türkçe](usage.tr.md)

## Running it

```console
$ coffer-vault init
Private key written to /home/user/.config/coffer-vault/identity.txt. Public key:
age1pq1dujyzr54ynu23wawq4fu94gct054xgdux...

$ cat .env
# db
export DB_URL="postgres://u:demo@h/x" # c
PORT=8080

$ coffer-vault encrypt
Encrypted 2 variables to .env.age for 1 recipients.
Deleted plaintext .env.

$ coffer-vault list
DB_URL
PORT

$ coffer-vault set PORT
Value for PORT:
Updated PORT in .env.age.

$ coffer-vault run -- sh -c 'echo $PORT'
9999
```

After writing the vault, `encrypt` **deletes** the readable `.env` file. `--keep-source` leaves it in place.

| Command | What it does |
| --- | --- |
| `init` | Creates a private key file (mode 0600, on Windows accessible only to you) and prints the public key. It never overwrites an existing key. |
| `init --passphrase` | Does the same and protects the file with a passphrase asked on the terminal. |
| `protect` | Sets or changes the passphrase of an existing key file. |
| `public-key` | Prints the public key. |
| `encrypt [SOURCE]` | Encrypts the source (default `.env`). An existing vault is replaced only with `--force`. |
| `rekey -r KEY` | Encrypts an existing vault to a new list of recipients. |
| `recipients` | Prints the public keys that can open the vault. |
| `add-recipient KEY` | Lets another key open the vault. |
| `remove-recipient KEY` | Removes a key. Your own key cannot be removed. |
| `set NAME` | Changes a variable, or adds it at the end. The value comes from a hidden prompt or stdin. Empty input is refused, and `--empty` stores an empty value on purpose. |
| `set NAME --also NAME2` | Asks for several variables one after another on the terminal and stores them in a single write. |
| `set NAME --from-file PATH` | Reads the value from a file. The file is not deleted, and a reminder says that it is still plaintext. |
| `generate NAME` | Creates and stores a random value without showing it. `--length` is between 8 and 1024 (default 32). `--alphabet` can be `alphanumeric` (default), `hex`, `url-safe` or `symbols`. An existing name is changed only with `--replace`. |
| `unset NAME` | Deletes the variable and the comment on its line. |
| `rename OLD NEW` | Changes the name. Value, order and comments stay the same. It fails if the new name already exists. |
| `merge SOURCE` | Takes new and changed variables of the source into the vault, then deletes the source. |
| `list` | Prints the names in the order of the file. `--json` adds the time of the last change. |
| `browse` | Shows the names in a full-screen list where you can search, change and delete. |
| `envs` | Lists the environments that have a vault in the folder. |
| `diff OTHER` | Compares the vault with another vault or a `.env` file. |
| `check [FILE]` | Compares the names in the vault with a file (default `.env.example`). |
| `run -- COMMAND` | Runs the command with the variables of the vault added to its environment. `--only NAME1,NAME2` passes only these. `--require NAME1,NAME2` does not start the command if one of them is missing or empty. |
| `doctor` | Looks for common mistakes. |
| `textconv FILE` | Prints the names in a vault for `git diff`. |
| `completions SHELL` | Prints a completion script (`bash`, `zsh`, `fish` and others). |

`--file` chooses the vault (default `.env.age`). `--identity` or `COFFER_VAULT_IDENTITY` chooses the private key.

### Environments

`--env prod` selects the file `.env.prod.age`. `encrypt` then also reads `.env.prod` by default. The name of an environment can contain letters, digits, `-` and `_`.

```console
$ coffer-vault --env prod encrypt
Encrypted 2 variables to .env.prod.age for 1 recipients.
Deleted plaintext .env.prod.

$ coffer-vault envs
(default)
prod

$ coffer-vault diff prod
different DB_URL
same PORT
extra DEBUG
missing SENTRY_DSN
```

`missing` is a name that exists only on the other side, `extra` one that exists only in the selected vault. No value is printed. The exit code is 0 if they are the same and 3 if they differ. A plain name is read as an environment. For a file you can give a path such as `./name`.

`run` can stack vaults. If a name occurs more than once, the last `--overlay` wins, and the values of the vaults win over those of your shell. This example reads `.env.age` first and `.env.prod.age` second:

```sh
coffer-vault run --overlay prod --require DB_URL,PORT -- ./server
```

`--only` and `--require` are applied after all layers have been joined.

### Full-screen list

`coffer-vault browse` shows the names and the times of their last change. The arrow keys or `j`/`k` move, `/` searches, `s` changes a value, `n` adds a variable, `r` renames, `d` deletes after asking, and `q` quits. Neither a value nor its length is shown.

### With git

`git diff` cannot show anything useful for an encrypted file. With the following setting it shows which names were added and removed. The program does not make this setting by itself:

```sh
echo '*.age diff=coffer-vault' >> .gitattributes
git config diff.coffer-vault.textconv "coffer-vault textconv"
```

`coffer-vault doctor` checks whether the key and the vault open, whether git tracks a readable `.env` or has one in its history, whether git ignores that file, and whether readable or half-written files are left on the disk. It exits with 3 if it finds a problem and changes nothing.

### Shell completion

```sh
coffer-vault completions zsh > ~/.zfunc/_coffer-vault   # ~/.zfunc has to be in fpath
eval "$(coffer-vault completions bash)"                 # also works with bash 3.2 on macOS
```

### Taking variables from another `.env` file

```console
$ coffer-vault merge .env
added NEW
changed PORT
Merged into .env.age: 1 added, 1 changed.
Deleted plaintext .env.
```

If a name exists on both sides, the value of the source wins. The other variables, comments and recipients of the vault stay the same. Comments in the source are not taken over and are deleted with it. `--keep-source` keeps the source.

### Checking the names

```console
$ coffer-vault check
missing SENTRY_DSN
extra PORT
1 names are missing from the vault, 1 are extra.
```

`missing` is a name that is in the example file and not in the vault, `extra` one that is only in the vault. The exit code is 0 if the names are the same, 3 if they differ, 1 if the check was not possible and 2 for wrong usage. It can therefore be a pre-commit or CI step. Because the vault has to be opened, a private key must be available where it runs.

### A key with a passphrase

If a key was created with `init --passphrase` or protected with `protect`, every command that opens the vault asks for the passphrase once. It is read only from the terminal, so pipes such as `echo value | coffer-vault set NAME` work as well. Without a terminal (cron, CI) the command says so and fails. A separate key without a passphrase can be used there. A key whose passphrase is forgotten cannot be recovered.

### Several people

A public key has about 2000 characters, so it is convenient to read it from a file. `-r` uses only the keys that you list, so you have to include your own:

```sh
coffer-vault init > me.pub
coffer-vault encrypt -r "$(cat me.pub)" -r "$(cat sam.pub)"
```

If you created the key earlier, `coffer-vault public-key > me.pub` prints its public part.

`coffer-vault add-recipient "$(cat kim.pub)"` adds a person to an existing vault, and `remove-recipient` removes one. `rekey` replaces the whole list. The new list takes the place of the old one and the content stays the same:

```sh
coffer-vault rekey -r "$(cat me.pub)" -r "$(cat sam.pub)" -r "$(cat kim.pub)"
```

If somebody is missing from the new list, the command fails. `--drop-recipients` removes people on purpose. You cannot remove your own key. If the command fails, the old vault stays as it was.

## Installing from an archive

On macOS, `brew install 0furkancolak/tap/coffer-vault` installs the program. On Windows, the `-setup.exe` or Scoop does. For x86-64 Linux there is also a `.tar.gz`. Unpack it and put the program in a folder on your `PATH`:

```sh
tar xzf coffer-vault-*-x86_64-unknown-linux-gnu.tar.gz
sudo install coffer-vault-*/coffer-vault /usr/local/bin/
```

For other Linux architectures you can build the program from source.

## How it works

**Encryption.** All of it is in the `age` crate, and this project contains no cryptographic code. `init` creates the hybrid (post-quantum) `age1pq` keys of age. Classic `age1...` (X25519) keys that you already have can be used too. A vault is an ordinary age file and can be opened with `age -d` (tried with age 1.3.2 on Linux and age 1.3.1 on macOS). age does not show for whom a file was encrypted. So that `set` can encrypt for everybody again, the list of recipients is kept as a comment in the first line of the encrypted text.

**Time of change.** The time of the last change of each variable is in the second line, also inside the encrypted text. `list --json` gives it as `changed_at` in Unix seconds, or `null` if it is unknown. Vaults written with versions before the first release can be opened, and their times stay `null` until the first change. A renamed variable counts as changed.

**Random values.** `generate` uses the random number generator of the operating system and chooses every character with the same probability.

**Writing.** New content is written to a temporary file in the same folder, flushed to disk and moved into the place of the old one. If this is interrupted, the old vault stays as it was. The temporary file, too, holds only encrypted text. A new vault is created with mode 0600, and on Windows only you are in its access list. Editing keeps the permissions of an existing vault. A lock on the folder puts simultaneous edits in order (on Windows the file `.coffer-vault.lock`, which is deleted afterwards). If the lock is not free within 10 seconds, the command fails.

**Deleting the readable file.** Before `encrypt` deletes `.env`, it opens the encrypted text with your key and verifies that the content is the same. If it cannot open it, it changes nothing. The source is read after the lock was taken and compared again just before it is deleted. If it changed in between, it is not deleted and the command fails.

**Replacing a vault.** `encrypt --force` does not write a source without variables over an existing vault. It also stops if one of the old recipients would lose access, and asks for `--drop-recipients` as confirmation.

**Passphrase.** The key file is encrypted in the passphrase format of age itself (scrypt), and the `age` command can use this file too (tried with age 1.3.2). Before `protect` replaces the old file, it verifies that the new one opens with the same passphrase.

**`run`.** coffer-vault replaces itself with the command (`exec`). No second process waits in between, and signals and the exit code belong directly to the command. The code is 127 if the command is not found and 126 if it cannot be started. If a variable also exists in the environment, the value of the vault wins. `--only` limits what comes from the vault and does not remove variables that your shell already defines. If the list has a name that is not in the vault, the command is not started.

On Windows a process cannot turn into another command. There coffer-vault waits until the command ends and passes on its exit code. Ctrl+C goes to the command, and if coffer-vault is ended, the command is ended too. While it waits it does not hold the key or the values: it overwrites the memory it gives back with zeros. `.cmd` files such as `npm` are found by their name.

**Keeping values secret.** No command takes a value as an argument. Error messages give the line number and the kind of problem without repeating the content of the line. If there is an extra argument, an invalid name or a missing source file, what you typed is not shown. Paths given with `--file` and `--identity` and names given with `--env` and `--overlay` do appear in error messages.

### The `.env` format

- `NAME=value`, with an optional `export` in front and spaces around `=`.
- `#` starts a comment at the beginning of a line or after a space. `COLOR=#fff` keeps its value.
- Text in single quotes is taken as it is. In double quotes, `\n`, `\r`, `\t`, `\\`, `\"`, `\$` and `` \` `` are resolved. Both kinds can span several lines.
- A line without an equals sign, an invalid name, an open quote, text after a closing quote and a repeated name are refused with their line number.

## Limits

- It was developed on Linux. On macOS 27.3, Apple M4, the tests and most of the commands here were run, and the hidden prompts and `browse` were tried in a pseudo terminal. Not tried on macOS: installing a ready package, core dumps, and a power failure during a write. There is no code specific to macOS, and the Keychain is not used. The Intel half of the Mac package was only started with Rosetta, never used on a real Intel Mac.
- **Nobody has used it by hand on Windows.** The tests run on a Windows Server 2022 machine of GitHub, where the hidden prompts and `browse` are tried in a pseudo console. A power failure during a write was not tried.
- If somebody other than you can open the key file on Windows, the program does not use it and prints the `icacls` command that corrects this. SYSTEM and Administrators do not count, because they can read every file anyway. FAT and exFAT disks have no access lists, so a key cannot be used there.
- Windows does not tell upper and lower case apart in environment variables. Of two variables whose names differ only in this, one reaches the command.
- The Windows console does not say what was pasted. `browse` takes keys that follow each other very quickly for pasted text. This can go wrong over a slow connection such as a remote desktop, and `--from-file` is safer for values with several lines.
- There is no PowerShell completion script for Windows.
- On an exFAT disk on macOS, `init` and `encrypt` cannot create new files. They fail with "Operation not supported" and `.env` stays in place. An existing vault can be edited there. exFAT also does not store file permissions, so APFS is the better choice.
- Classic `age1...` keys can be used but not created, for which `age-keygen` is needed. Because age does not allow it, classic and `age1pq` keys cannot be in the same vault. SSH and plugin keys cannot be used.
- Values cannot be edited together in `$EDITOR`, because this would mean writing plaintext to the disk.
- `git diff` shows only names, so a variable with a changed value does not appear as a difference. If the key has a passphrase, git asks for it again for every version. If the vault cannot be opened, a single line says so.
- The hidden `set` prompt and the passphrase prompts take one line. If you paste text with several lines, nothing is stored, the other lines are discarded before they reach the shell, and the command fails. The end of a paste is recognised by a silence of 0.1 seconds. Over a very slow connection, lines that arrive later can still end up in the shell. For values with several lines you can use `--from-file` or a pipe.
- In `browse`, Enter ends the value, so a value with several lines can only be pasted. Line ends are stored as `\n`, and a single line end at the end is dropped. This relies on a terminal that marks pasted text (bracketed paste). In one that does not, the first line end counts as Enter. If the program is ended with `kill` while `browse` or a hidden prompt is open, the terminal can be left in a bad state, which `reset` repairs. Ctrl+C does not cause this.
- `doctor` reports a readable `.env` in the git history but does not clean the history. Leaked values have to be changed.
- If a variable is changed with a version from before the first release, its time of change is not updated.
- `$VARIABLE` is not expanded and stays as it is.
- Unlike direnv, nothing is loaded when you enter a folder.
- Deleting `.env` does not overwrite its blocks on the disk. Old copies can remain in backups, snapshots of the file system and the git history.
- If `.env` has a second hard link, that copy stays in plaintext.
- If `.env` changes in the very short moment between the last comparison and the deletion, that change can be lost.
- Somebody removed with `rekey` or `remove-recipient` can still open the old copies of the vault that they have. The secret values have to be changed as well.
- `protect` does not overwrite the disk blocks of the old, unprotected file. Old copies in backups stay unprotected too.
- There is no command that removes a passphrase. `age -d` can do it.
- On macOS and Linux, values and the passphrase are not wiped from memory. On Windows the program clears its own memory, but copies on the stack and the copy of the environment that Windows makes when it starts the command can remain. Memory can end up in swap space or in a core dump.
- Other processes of the same user and root can read the environment of the command. The command also passes the variables on to its own child processes.
- age does not prove who wrote a file. Somebody who knows your public key and can write to the file can replace the vault with one of their own. The private key file is readable unless you set a passphrase.
- If the process is killed during a write, an encrypted leftover named `.coffer-vault-*.tmp` can remain in the folder. It is safe to delete. If `init` without a passphrase is killed, the leftover in the key folder holds a key that has not been used yet in plaintext, and it should be deleted too.
- The plaintext can have at most 1 MiB. A single line end at the end of a value read from a file or stdin is dropped.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The release steps are in [docs/YAYIN.md](YAYIN.md) (in Turkish), the changes in [CHANGELOG.md](../CHANGELOG.md), and the way to report security problems in [SECURITY.md](../SECURITY.md).
