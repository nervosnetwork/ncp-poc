use derive_more::{Display, From};

// Use this Result type throughout the SP1 project instead of the standard library's Result.
// This ensures all errors are handled as Sp1Error.
pub type Result<T> = core::result::Result<T, Sp1Error>;

#[derive(Debug, Display, From)]
#[display("{self:?}")]
pub enum Sp1Error {
    // For each module with specific error variants, add a comment above the variants, for example:
    // - fs
    //   Fs(fs::Error)

    // -- Externals
    #[from]
    Io(std::io::Error),
}

impl Sp1Error {}

impl std::error::Error for Sp1Error {}