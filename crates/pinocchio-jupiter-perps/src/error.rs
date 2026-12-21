use pinocchio::program_error::ProgramError;

/// Errors returned by `pinocchio-jupiter-perps` zero-copy parsers and CPI builders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum PerpsError {
    /// Account owner does not match `PERPHjGBqRHArX4DySjwM6UJHiR3sWAatqfdBS2qQJu`.
    InvalidAccountOwner = 6000,
    /// Account data is shorter than the minimum expected wire layout.
    AccountDataTooSmall = 6001,
    /// First 8 bytes do not match the expected Anchor account discriminator.
    InvalidDiscriminator = 6002,
    /// UTF-8 string field (e.g. `Pool::name`) contains invalid UTF-8 bytes.
    InvalidUtf8 = 6003,
    /// A `bool` or `Option` tag byte is neither `0` nor `1`.
    InvalidBoolOrOptionTag = 6004,
    /// An enum discriminant byte is out of range for the IDL enum.
    InvalidEnumVariant = 6005,
    /// Arithmetic overflow when computing variable-length field bounds.
    LengthOverflow = 6006,
}

impl From<PerpsError> for ProgramError {
    #[inline(always)]
    fn from(err: PerpsError) -> Self {
        ProgramError::Custom(err as u32)
    }
}
