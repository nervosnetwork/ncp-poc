//! Worker Protocol - Type-safe message passing between host and GPU workers.
//!
//! Uses serde + bincode for serialization with a simple length-prefixed wire format:
//! `[length: 4 bytes LE][payload: N bytes]`

use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Messages sent from the host to workers
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HostMessage {
    /// Task with serialized trace data and whether to generate proof
    Task { payload: Vec<u8>, generate_proof: bool },
    /// Request graceful shutdown
    Shutdown,
}

/// Messages sent from workers back to the host
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WorkerMessage {
    /// Worker is initialized and ready for tasks
    Ready,
    /// Proof completed successfully (serialized SP1ProofWithPublicValues)
    Success(Vec<u8>),
    /// Proving failed with error message
    Error(String),
}

// ============== Sync I/O (for gpu-worker) ==============

/// Write a message to a sync writer (blocking I/O)
pub fn write_message<W: Write, T: Serialize>(writer: &mut W, msg: &T) -> io::Result<()> {
    let payload =
        bincode::serialize(msg).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    writer.write_all(&(payload.len() as u32).to_le_bytes())?;
    writer.write_all(&payload)?;
    writer.flush()
}

/// Read a message from a sync reader (blocking I/O)
pub fn read_message<R: Read, T: for<'de> Deserialize<'de>>(reader: &mut R) -> io::Result<T> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf)?;
    let len = u32::from_le_bytes(len_buf) as usize;

    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload)?;

    bincode::deserialize(&payload).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

// ============== Async I/O (for host) ==============

/// Write a message to an async writer
pub async fn write_message_async<W: AsyncWrite + Unpin, T: Serialize>(
    writer: &mut W,
    msg: &T,
) -> io::Result<()> {
    let payload =
        bincode::serialize(msg).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    writer.write_all(&(payload.len() as u32).to_le_bytes()).await?;
    writer.write_all(&payload).await?;
    writer.flush().await
}

/// Read a message from an async reader
pub async fn read_message_async<R: AsyncRead + Unpin, T: for<'de> Deserialize<'de>>(
    reader: &mut R,
) -> io::Result<T> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_le_bytes(len_buf) as usize;

    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload).await?;

    bincode::deserialize(&payload).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
