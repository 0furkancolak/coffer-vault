//! Every command that replaces the vault, stopped in the middle of the write.

use crate::project::*;

const CHANGES: [&str; 7] = [
    "set TOKEN --empty",
    "unset TOKEN",
    "rename TOKEN NEW",
    "merge .env",
    "generate NEW",
    "set TOKEN --from-file .env",
    "encrypt --force --drop-recipients",
];

/// A file size limit of zero stops the program while it writes the new version.
#[test]
fn a_killed_or_failed_change_loses_nothing() {
    for change in CHANGES {
        for (ignore_signal, expected) in [("", KILLED_BY_SIZE_LIMIT), ("trap '' XFSZ;", 1)] {
            let project = Project::with_vault();
            project.write_env("PORT=1\nNEW=2\n");
            let before = project.vault_bytes();

            // The trailing command keeps the shell from replacing itself with the program.
            let script = format!(r#"{ignore_signal} ulimit -c 0; ulimit -f 0; "$0" {change}; exit $?"#);
            let output = project.shell(&script);
            assert_eq!(output.status.code(), Some(expected), "{change}: {}", stderr(&output));
            assert_eq!(project.vault_bytes(), before, "{change}");
            assert_eq!(project.value_of("TOKEN"), SECRET, "{change}");
            assert!(project.path(".env").exists(), "{change}");
        }
    }
}
