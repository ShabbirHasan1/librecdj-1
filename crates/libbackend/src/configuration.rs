use std::{env, path::PathBuf};

use crate::error::BackendError;

pub struct Configuration {
    pub library_path: PathBuf,
    pub history_path: Option<PathBuf>,
    pub playlist_path: Option<PathBuf>,
}

impl Configuration {
    pub fn new_from_env() -> Result<Self, BackendError> {
        let library_path = env::var("LIBRARY")
            .map(PathBuf::from)
            .map_err(|_| BackendError::LibraryEnvironmentVariableNotSet)?;

        let history_path = env::var("HISTORY").ok().map(PathBuf::from);
        let playlist_path = env::var("PLAYLIST").ok().map(PathBuf::from);

        Ok(Self {
            library_path,
            history_path,
            playlist_path,
        })
    }
}
