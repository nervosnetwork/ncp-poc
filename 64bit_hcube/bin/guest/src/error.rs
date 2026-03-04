#[derive(Debug, thiserror::Error)]
pub enum GuestError {
    #[error("Failed to deserialize guest input")]
    InputDeserializationError,
    #[error("VM execution failed: {0}")]
    VmExecutionError(String),
    #[error("Failed to decode protobuf trace for VM")]
    TraceDecodingError(),
    #[error("Failed to load program ELF for VM")]
    ProgramLoadError(),
    #[error("Unsupported script version: {0}")]
    UnsupportedScriptVersion(u8),
    #[error("Failed to serialize guest output")]
    OutputSerializationError,
    #[error("Invalid ELF magic bytes")]
    InvalidElfMagic,
}
