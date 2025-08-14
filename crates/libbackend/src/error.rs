#[derive(thiserror::Error, Debug)]
pub enum BackendError {
    #[error(
        r#"Environment variable LIBRARY is not set.
Example:
$ LIBRARY="/home/user/Musik" librecdj"#
    )]
    LibraryEnvironmentVariableNotSet,
}
