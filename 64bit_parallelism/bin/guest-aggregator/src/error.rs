#[derive(Debug, thiserror::Error)]
pub enum AggregatorError {
    #[error("Failed to deserialize guest input")]
    InputDeserializationError,
    #[error("Failed to serialize guest output")]
    OutputSerializationError,
}
