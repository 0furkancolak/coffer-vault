//! `doctor`: common mistakes around a vault. It only looks and changes nothing.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use anyhow::Result;

use super::{DIFFERENCES_FOUND, Session};
use crate::{git, storage};

/// Endings of files that are meant to be shared.
const SHAREABLE: [&str; 5] = [".age", ".example", ".sample", ".template", ".dist"];

enum Finding {
    Ok(String),
    Problem(String),
    Note(String),
    Skipped(String),
}

pub fn doctor(session: &Session) -> Result<ExitCode> {
    let mut findings = check_key_and_vault(session);
    findings.extend(check_git(&session.plaintext));
    findings.extend(check_leftovers(session));

    let mut output = io::stdout().lock();
    for finding in &findings {
        let (label, text) = match finding {
            Finding::Ok(text) => ("ok", text),
            Finding::Problem(text) => ("problem", text),
            Finding::Note(text) => ("note", text),
            Finding::Skipped(text) => ("skipped", text),
        };
        writeln!(output, "{label:<8} {text}")?;
    }
    let has_problem = findings.iter().any(|finding| matches!(finding, Finding::Problem(_)));
    Ok(if has_problem { ExitCode::from(DIFFERENCES_FOUND) } else { ExitCode::SUCCESS })
}

fn check_key_and_vault(session: &Session) -> Vec<Finding> {
    if let Err(error) = session.identity() {
        return vec![
            Finding::Problem(format!("{error:#}")),
            Finding::Skipped("the vault, because there is no usable private key".into()),
        ];
    }
    let key = Finding::Ok(format!("private key {} is private and usable", session.identity_path.display()));
    let vault = match session.open_vault() {
        Ok(vault) => Finding::Ok(format!(
            "{} opens: {} variables, {} recipients",
            session.vault.display(),
            vault.document.entries().len(),
            vault.recipients.len()
        )),
        Err(error) => Finding::Problem(format!("{error:#}")),
    };
    vec![key, vault]
}

fn check_git(plaintext: &Path) -> Vec<Finding> {
    if !git::is_in_work_tree() {
        return vec![Finding::Skipped("git, because this is not a git work tree or git is missing".into())];
    }
    let shown = plaintext.display();
    let is_plaintext = |name: &String| !SHAREABLE.iter().any(|ending| name.ends_with(ending));
    let tracked: Vec<String> =
        git::tracked_files(&[".env", ".env.*"]).into_iter().filter(is_plaintext).collect();
    let mut findings: Vec<Finding> = tracked
        .iter()
        .map(|name| {
            Finding::Problem(format!(
                "{name} is tracked by git; remove it with git rm --cached and change its secret values"
            ))
        })
        .collect();
    if findings.is_empty() {
        findings.push(Finding::Ok("no plaintext .env file is tracked by git".into()));
    }
    if !tracked.iter().any(|name| Path::new(name) == plaintext) && git::is_in_history(plaintext) {
        findings.push(Finding::Problem(format!("{shown} is in the git history; change its secret values")));
    }
    findings.push(if git::is_ignored(plaintext) {
        Finding::Ok(format!("{shown} is ignored by git"))
    } else {
        Finding::Problem(format!("{shown} is not ignored by git; add it to .gitignore"))
    });
    findings
}

fn check_leftovers(session: &Session) -> Vec<Finding> {
    let mut findings = Vec::new();
    if session.plaintext.exists() {
        findings.push(Finding::Note(format!("{} is on disk in plaintext", session.plaintext.display())));
    }
    let mut directories =
        vec![storage::parent_directory(&session.vault), storage::parent_directory(&session.identity_path)];
    directories.dedup();
    for directory in directories {
        let files = fs::read_dir(directory).into_iter().flatten().flatten();
        for path in files.map(|file| file.path()).filter(|path| storage::is_temporary(path)) {
            let text = format!("{} was left by an interrupted write and can be deleted", path.display());
            findings.push(Finding::Note(text));
        }
    }
    findings
}
