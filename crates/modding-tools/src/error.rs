use thiserror::Error;

#[derive(Debug, Error)]
pub enum ToolError {
    /// Its author has to correct the `tool.yml`.
    #[error("invalid tool.yml: {0}")]
    Recipe(String),
    #[error("unexpected answer about the last version: {0}")]
    Release(String),
    #[error("the last version of this tool has no file '{0}'")]
    MissingFile(String),
    #[error("the last version of this tool has several files '{0}'")]
    SeveralFiles(String),
    #[error("the download of this tool is too large")]
    TooLarge,
    #[error("not enough free space for this tool")]
    NoSpace,
    #[error("the ZIP of this tool has an unsafe name: {0}")]
    UnsafeName(String),
    #[error("the ZIP of this tool cannot be read: {0}")]
    Archive(#[from] zip::result::ZipError),
    #[error("the download of this tool has no program '{0}'")]
    MissingProgram(String),
    #[error("invalid tool name")]
    InvalidName,
    #[error("this tool is not installed")]
    NotInstalled,
    #[error("close the tool '{0}' first")]
    InUse(String),
    #[error("this folder already has the tool '{0}'")]
    AlreadyThere(String),
    #[error("operation_cancelled")]
    Cancelled,
    #[error("cannot write the files of the tool: {0}")]
    Io(#[from] std::io::Error),
}
