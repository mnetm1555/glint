pub mod auth;
pub mod boost;
pub mod config;
pub mod ely;
pub mod folder;
pub mod install;
pub mod launch;
pub mod meta;
pub mod mods;
pub mod neoforge;
pub mod net;
pub mod packs;
pub mod paths;
mod secrets;
pub mod supporter;
pub mod system;

pub type Result<T> = std::result::Result<T, String>;

/// Turns any displayable error into a sentence that says what was being done.
pub trait Context<T> {
    fn context(self, what: impl std::fmt::Display) -> Result<T>;
}
impl<T, E: std::fmt::Display> Context<T> for std::result::Result<T, E> {
    fn context(self, what: impl std::fmt::Display) -> Result<T> {
        self.map_err(|e| format!("{what}: {e}"))
    }
}
