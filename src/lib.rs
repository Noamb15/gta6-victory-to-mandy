//! Moves GTA VI saves between the two PC emulators Victory and Mandy (Leonida launcher), both ways.
//!
//! Both emulators keep the game's saves in the same Xbox layout with the same bytes:
//!   <data>\7952987A\saves\<user>\<scid>\<Name>~<FNV-1a 64>\v<N>\{0, 1, manifest}
//! so nothing is decrypted or changed. Only the zip around the files differs:
//!   - Victory's F1 > IMPORT SAVE takes a zip with paths that start with "saves/" (and folder entries);
//!   - Mandy's Saves > Restore takes a zip with paths that start at the user folder, without folder entries.
//! The emulator the saves go to keeps its own profile ("Player") and game settings.

pub mod files;
pub mod layout;
pub mod transfer;

use std::fmt;

/// An error. `User` errors are problems the user can fix and are shown as-is.
#[derive(Debug)]
pub enum Error {
    User(String),
    Other(String),
}

impl Error {
    pub fn user(msg: impl Into<String>) -> Self {
        Error::User(msg.into())
    }
    pub fn other(msg: impl Into<String>) -> Self {
        Error::Other(msg.into())
    }
    pub fn is_user(&self) -> bool {
        matches!(self, Error::User(_))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::User(m) | Error::Other(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Other(e.to_string())
    }
}

impl From<zip::result::ZipError> for Error {
    fn from(e: zip::result::ZipError) -> Self {
        Error::Other(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Where log lines go (the console, a window, or a log file).
pub type Log<'a> = &'a mut dyn FnMut(&str);

/// A path as text, with Windows separators.
pub fn show_path(p: &std::path::Path) -> String {
    p.to_string_lossy().replace('/', "\\")
}
