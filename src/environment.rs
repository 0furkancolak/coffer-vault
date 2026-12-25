//! Named environments: `prod` keeps its vault in `.env.prod.age`.

#[cfg(test)]
mod tests;

use std::path::PathBuf;

const PLAINTEXT_NAME: &str = ".env";
const VAULT_EXTENSION: &str = ".age";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentName(String);

impl EnvironmentName {
    /// Dots and slashes are refused, so a name always stays one part of one file name.
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let is_allowed = |character: char| character.is_ascii_alphanumeric() || "-_".contains(character);
        if text.is_empty() || !text.chars().all(is_allowed) {
            return Err("only letters, digits, - and _ are allowed");
        }
        Ok(Self(text.to_owned()))
    }

    pub fn vault_path(&self) -> PathBuf {
        format!("{PLAINTEXT_NAME}.{}{VAULT_EXTENSION}", self.0).into()
    }
}

/// The plaintext file that belongs to an environment, or to none.
pub fn plaintext_path(environment: Option<&EnvironmentName>) -> PathBuf {
    match environment {
        Some(name) => format!("{PLAINTEXT_NAME}.{}", name.0).into(),
        None => PLAINTEXT_NAME.into(),
    }
}

/// Anything that cannot be an environment name is a path; `./prod` is the file named prod.
pub fn vault_path_of(name_or_path: &str) -> PathBuf {
    EnvironmentName::parse(name_or_path).map_or_else(|_| name_or_path.into(), |name| name.vault_path())
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VaultFile {
    Default,
    Named(String),
}

/// Recognises the vaults that `--env` and the default path refer to.
pub fn vault_file(file_name: &str) -> Option<VaultFile> {
    let environment = file_name.strip_prefix(PLAINTEXT_NAME)?.strip_suffix(VAULT_EXTENSION)?;
    if environment.is_empty() {
        return Some(VaultFile::Default);
    }
    let name = EnvironmentName::parse(environment.strip_prefix('.')?).ok()?;
    Some(VaultFile::Named(name.0))
}
