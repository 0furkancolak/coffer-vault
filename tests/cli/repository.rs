//! `doctor`, the git diff driver and shell completions.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Output;

use crate::project::*;

const PROBLEMS: i32 = 3;

impl Project {
    fn git(&self, arguments: &[&str]) -> Output {
        let output = self
            .prepare("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
            .args(arguments)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert_success(&output);
        output
    }

    fn doctor(&self) -> (Option<i32>, String) {
        let output = self.run(&["doctor"]);
        assert_hides_secret(&output);
        (output.status.code(), stdout(&output))
    }
}

#[test]
fn doctor_is_content_with_a_clean_project() {
    let project = Project::with_vault();
    let (code, report) = project.doctor();
    assert_eq!(code, Some(0), "{report}");
    assert!(report.contains("skipped"), "{report}");

    project.git(&["init", "-q"]);
    fs::write(project.path(".gitignore"), ".env\nidentity.txt\n").unwrap();
    project.git(&["add", "."]);
    project.git(&["commit", "-qm", "clean"]);
    let (code, report) = project.doctor();
    assert_eq!(code, Some(0), "{report}");
    assert!(!report.contains("problem") && !report.contains("skipped"), "{report}");
}

#[test]
fn doctor_finds_plaintext_in_git() {
    let project = Project::with_vault();
    project.git(&["init", "-q"]);
    let (code, report) = project.doctor();
    assert_eq!(code, Some(PROBLEMS));
    assert!(report.contains(".env is not ignored by git"), "{report}");

    project.write_env(&format!("TOKEN={SECRET}\n"));
    fs::write(project.path(".env.local"), "A=1\n").unwrap();
    fs::write(project.path(".env.example"), "A=\n").unwrap();
    project.git(&["add", ".env", ".env.local", ".env.example", ".env.age"]);
    let (code, report) = project.doctor();
    assert_eq!(code, Some(PROBLEMS));
    assert!(report.contains(".env is tracked by git"), "{report}");
    assert!(report.contains(".env.local is tracked by git"), "{report}");
    assert!(!report.contains(".env.example is") && !report.contains(".env.age is tracked"), "{report}");

    project.git(&["commit", "-qm", "oops"]);
    project.git(&["rm", "-q", "--cached", ".env", ".env.local"]);
    project.git(&["commit", "-qm", "removed"]);
    fs::write(project.path(".gitignore"), ".env*\n").unwrap();
    let (code, report) = project.doctor();
    assert_eq!(code, Some(PROBLEMS));
    assert!(report.contains(".env is in the git history"), "{report}");
}

#[test]
fn doctor_reports_unusable_keys_and_vaults() {
    let project = Project::with_vault();
    fs::set_permissions(project.path("identity.txt"), fs::Permissions::from_mode(0o644)).unwrap();
    let (code, report) = project.doctor();
    assert_eq!(code, Some(PROBLEMS));
    assert!(report.contains("accessible to other users"), "{report}");

    fs::set_permissions(project.path("identity.txt"), fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(project.path(".env.age"), "broken").unwrap();
    fs::write(project.path(".coffer-vault-x.tmp"), "").unwrap();
    let (code, report) = project.doctor();
    assert_eq!(code, Some(PROBLEMS));
    assert!(report.contains("cannot open .env.age") && report.contains(".coffer-vault-x.tmp"), "{report}");
}

#[test]
fn git_diff_shows_names_through_textconv() {
    let project = Project::with_vault();
    project.git(&["init", "-q"]);
    fs::write(project.path(".gitattributes"), "*.age diff=coffer-vault\n").unwrap();
    project.git(&["config", "diff.coffer-vault.textconv", &format!("'{BINARY}' textconv")]);
    project.git(&["add", ".env.age", ".gitattributes"]);
    project.git(&["commit", "-qm", "vault"]);
    assert_success(&project.run(&["rename", "PORT", "HTTP_PORT"]));

    let diff = project.git(&["diff"]);
    assert_hides_secret(&diff);
    let text = stdout(&diff);
    assert!(text.contains("-PORT\n+HTTP_PORT\n") && text.contains(" TOKEN\n"), "{text}");

    fs::remove_file(project.path("identity.txt")).unwrap();
    let without_key = stdout(&project.git(&["diff", "--cached", "HEAD"]));
    assert_eq!(without_key, "");
    let output = project.run(&["textconv", ".env.age"]);
    assert_success(&output);
    assert_eq!(stdout(&output), "(this vault cannot be opened here)\n");
}

#[test]
fn completions_are_printed_for_each_shell() {
    let project = Project::new();
    for shell in ["bash", "zsh", "fish"] {
        let output = project.run(&["completions", shell]);
        assert_success(&output);
        assert!(stdout(&output).contains("add-recipient"), "{shell}");
    }
}
