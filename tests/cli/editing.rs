//! `unset`, `rename` and `run --only`.

use std::fs;

use crate::project::*;

const COMMENTED: &str = "# top\nexport A=1 # first\n\n# about B\nB='two\nlines'\nC=3\n";

fn commented_project() -> Project {
    let project = Project::new();
    project.write_env(COMMENTED);
    assert_success(&project.run(&["encrypt"]));
    project
}

fn names(project: &Project) -> String {
    stdout(&project.run(&["list"]))
}

#[test]
fn unset_removes_one_variable() {
    let project = commented_project();
    assert_success(&project.run(&["unset", "B"]));
    assert_eq!(names(&project), "A\nC\n");
    assert_eq!(project.value_of("C"), "3");
    assert_eq!(project.file_names(), [".env.age", "identity.txt"]);
}

#[test]
fn rename_keeps_order_and_value() {
    let project = commented_project();
    assert_success(&project.run(&["rename", "B", "SECOND"]));
    assert_eq!(names(&project), "A\nSECOND\nC\n");
    assert_eq!(project.value_of("SECOND"), "two\nlines");
}

#[test]
fn unset_and_rename_refuse_impossible_changes() {
    let project = Project::with_vault();
    let before = project.vault_bytes();
    for (arguments, expected) in [
        (&["unset", SECRET][..], "no such variable"),
        (&["unset", "MISSING"], "no such variable"),
        (&["rename", "MISSING", "NEW"], "no such variable"),
        (&["rename", "TOKEN", "PORT"], "already exists"),
        (&["rename", "TOKEN", SECRET], "invalid variable name"),
    ] {
        assert_failure_mentions(&project.run(arguments), expected);
        assert_eq!(project.vault_bytes(), before);
    }
}

#[test]
fn run_only_passes_the_selected_variables() {
    let project = commented_project();
    let output =
        project.run(&["run", "--only", "A,C", "--", "sh", "-c", "echo ${A-none} ${B-none} ${C-none}"]);
    assert_success(&output);
    assert_eq!(stdout(&output), "1 none 3\n");
}

#[test]
fn run_only_with_an_unknown_name_does_not_start_the_command() {
    let project = Project::with_vault();
    for only in ["TOKEN,MISSING", "", "TOKEN,"] {
        let output = project.run(&["run", "--only", only, "--", "touch", "started"]);
        assert!(!output.status.success());
        assert_hides_secret(&output);
    }
    let misplaced = format!("TOKEN,{SECRET}");
    let output = project.run(&["run", "--only", &misplaced, "--", "touch", "started"]);
    assert_failure_mentions(&output, "name 2 of --only");
    assert!(fs::metadata(project.path("started")).is_err());
}
