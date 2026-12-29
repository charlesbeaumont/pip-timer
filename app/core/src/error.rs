use std::fmt;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    Storage(rusqlite::Error),
    /// The sync server answered, but not with success.
    Http(u16),
    /// The sync server could not be reached. Normal, and solves itself.
    Offline(String),
    /// The sync server answered with something Pip does not understand.
    Answer(String),
    Keychain(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Storage(e) => write!(f, "Could not read or save entries: {e}"),
            Error::Http(401) => write!(f, "The sync token was not accepted"),
            Error::Http(status) => write!(f, "Sync failed (HTTP {status})"),
            Error::Offline(e) => write!(f, "Could not reach the sync server: {e}"),
            Error::Answer(e) => write!(f, "Sync failed: {e}"),
            Error::Keychain(e) => write!(f, "Could not use the Keychain: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Storage(e)
    }
}
