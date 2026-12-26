//! Named vaults, comparing them and layering them for `run`.

use std::fs;

use crate::project::*;

const DIFFERENT: i32 = 3;

fn project_with_environments() -> Project {
    let project = Project::with_vault();
    fs::write(project.path(".env.prod"), "PORT=80\nONLY_PROD='p q'\n").unwrap();
    assert_success(&project.run(&["--env", "prod", "encrypt"]));
    project
}

#[test]
fn an_environment_has_its_own_vault() {
    let project = project_with_environments();
    assert_eq!(project.file_names(), [".env.age", ".env.prod.age", "identity.txt"]);
    assert_eq!(stdout(&project.run(&["envs"])), "(default)\nprod\n");
    assert_eq!(stdout(&project.run(&["list"])), "TOKEN\nPORT\n");
    assert_eq!(stdout(&project.run(&["list", "--env", "prod"])), "PORT\nONLY_PROD\n");
}

#[test]
fn environment_names_cannot_leave_the_directory() {
    let project = Project::with_vault();
    for name in ["../x", "a/b", "", ".", "a.b", SECRET.replace('-', "/").as_str()] {
        let output = project.run(&["--env", name, "list"]);
        assert_eq!(output.status.code(), Some(2), "{name}");
        assert!(stderr(&output).contains("--env <NAME>"), "{}", stderr(&output));
        assert!(name.len() < 3 || !stderr(&output).contains(name));
    }
    assert!(!project.run(&["--env", "prod", "--file", "x.age", "list"]).status.success());
}

#[test]
fn diff_shows_names_and_whether_values_are_equal() {
    let project = project_with_environments();
    let output = project.run(&["diff", "prod"]);
    assert_eq!(output.status.code(), Some(DIFFERENT));
    assert_eq!(stdout(&output), "extra TOKEN\ndifferent PORT\nmissing ONLY_PROD\n");
    assert_hides_secret(&output);

    fs::write(project.path("plain.env"), format!("TOKEN={SECRET}\nPORT=8080\n")).unwrap();
    let equal = project.run(&["diff", "plain.env"]);
    assert_eq!(equal.status.code(), Some(0));
    assert_eq!(stdout(&equal), "same TOKEN\nsame PORT\n");
    assert_failure_mentions(&project.run(&["diff", &format!("./{SECRET}")]), "cannot read");
}

#[test]
fn later_overlays_win() {
    let project = project_with_environments();
    let probe = probe();
    let show = ["run", "--overlay", "prod", "--", &probe, "show", "PORT", "ONLY_PROD", "TOKEN"];
    assert_eq!(stdout(&project.run(&show)), format!("80 p q {SECRET}\n"));

    let reversed =
        ["--env", "prod", "run", "--overlay", "./.env.age", "--", &probe, "show", "PORT", "ONLY_PROD"];
    assert_eq!(stdout(&project.run(&reversed)), "8080 p q\n");

    let only = ["run", "--overlay", "prod", "--only", "ONLY_PROD", "--", &probe, "show", "ONLY_PROD", "PORT"];
    assert_eq!(stdout(&project.run(&only)), "p q none\n");
}

#[test]
fn a_missing_overlay_does_not_start_the_command() {
    let project = Project::with_vault();
    let output = project.run(&["run", "--overlay", "prod", "--", &probe(), "create", "started"]);
    assert_failure_mentions(&output, "cannot read .env.prod.age");
    assert!(!project.path("started").exists());
}

#[test]
fn run_checks_required_names_first() {
    let project = Project::with_vault();
    assert_success(&project.run(&["set", "EMPTY", "--empty"]));
    assert_success(&project.run(&["run", "--require", "TOKEN,PORT", "--", &probe(), "show"]));
    for (required, position) in [("TOKEN,MISSING", "2"), ("EMPTY", "1"), (SECRET, "1"), ("TOKEN,A,B", "2, 3")]
    {
        let output = project.run(&["run", "--require", required, "--", &probe(), "create", "started"]);
        assert_failure_mentions(&output, &format!("--require are missing or empty: {position}"));
    }
    let hidden =
        project.run(&["run", "--only", "PORT", "--require", "TOKEN", "--", &probe(), "create", "started"]);
    assert_failure_mentions(&hidden, "missing or empty: 1");
    assert!(!project.path("started").exists());
}
