//! Thin HTTP client for submitting proofs to a self-hosted sp1-cluster.
//!
//! This module has **zero** compile-time dependency on sp1-cluster crates.
//! It communicates over plain HTTP with the cluster's REST API:
//!
//! - `POST /v1/proof`              — upload ELF + stdin, create proof request
//! - `GET  /v1/proof/:id`          — poll proof status
//! - `GET  /v1/proof/:id/result`   — get proof metadata with timing info (JSON)
//! - `GET  /v1/proof/:id/download` — download completed proof bytes (binary)
//!
//! The only serialization requirement is that `SP1Stdin` is bincode-encoded
//! before sending, matching the format the cluster's workers expect.

use std::time::{Duration, Instant};

use reqwest::multipart;
use sp1_sdk::SP1Stdin;

#[derive(Debug)]
pub(crate) enum ClusterError {
    /// The proof request failed (worker error, OOM, etc.)
    ProofFailed(String),
    /// HTTP / network error communicating with the cluster.
    Http(String),
    /// The proof did not complete within the deadline.
    Timeout(Duration),
    /// Data serialization error.
    Serialization(String),
}

impl std::fmt::Display for ClusterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ProofFailed(msg) => write!(f, "Proof failed: {msg}"),
            Self::Http(msg) => write!(f, "HTTP error: {msg}"),
            Self::Timeout(d) => write!(f, "Proof timed out after {d:?}"),
            Self::Serialization(msg) => write!(f, "Serialization error: {msg}"),
        }
    }
}

impl std::error::Error for ClusterError {}

/// A proof that was returned by the cluster.
pub(crate) struct ClusterProof {
    /// The unique proof ID assigned by the cluster.
    pub(crate) proof_id: String,
    /// The raw proof bytes (format depends on the proof mode).
    pub(crate) proof_bytes: Vec<u8>,
    /// How long the proof took from submission to completion (client-side measurement).
    pub(crate) elapsed: Duration,
    /// Server-reported duration in seconds (accurate timing from the cluster).
    pub(crate) server_duration_secs: Option<f64>,
}

/// HTTP client for a self-hosted sp1-cluster.
///
/// # Example
///
/// ```ignore
/// let prover = ClusterProver::new("http://cluster-api:3000".to_string());
/// let proof = prover.prove(elf, &stdin, "groth16", Duration::from_secs(3600)).await?;
/// ```
pub(crate) struct ClusterProver {
    /// Base URL of the cluster HTTP API (e.g., `http://localhost:3000`).
    base_url: String,
    /// Reusable HTTP client with sensible defaults.
    client: reqwest::Client,
}

impl ClusterProver {
    /// Create a new cluster prover pointed at the given base URL.
    ///
    /// The URL should include the scheme and port but no trailing path,
    /// e.g. `http://cluster-api:3000`.
    pub(crate) fn new(base_url: String) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(300)) // 5-minute timeout per HTTP request
            .build()
            .expect("Failed to build HTTP client");
        Self { base_url: base_url.trim_end_matches('/').to_string(), client }
    }

    /// Submit a proof request, poll until completion, and return the proof.
    ///
    /// # Arguments
    ///
    /// * `elf` — The raw guest ELF binary.
    /// * `stdin` — The populated `SP1Stdin` (will be bincode-serialized).
    /// * `mode` — Proof mode: `"core"`, `"compressed"`, `"groth16"`, or `"plonk"`.
    /// * `timeout` — Maximum wall-clock time to wait for the proof.
    pub(crate) async fn prove(
        &self,
        elf: &[u8],
        stdin: &SP1Stdin,
        mode: &str,
        timeout: Duration,
    ) -> Result<ClusterProof, ClusterError> {
        let start = Instant::now();

        // ── 1. Serialize SP1Stdin with bincode ──────────────────────────
        // This must match the format workers expect: they call
        //   download_raw → zstd decompress → bincode::deserialize::<SP1Stdin>
        let stdin_bytes = bincode::serialize(stdin).map_err(|e| {
            ClusterError::Serialization(format!("Failed to bincode-serialize SP1Stdin: {e}"))
        })?;

        println!("DEBUG: ELF size: {} bytes, stdin size: {} bytes", elf.len(), stdin_bytes.len());

        // ── 2. Build a multipart form with ELF + stdin + mode ───────────
        let form = multipart::Form::new()
            .part(
                "elf",
                multipart::Part::bytes(elf.to_vec())
                    .file_name("guest.elf")
                    .mime_str("application/octet-stream")
                    .unwrap(),
            )
            .part(
                "stdin",
                multipart::Part::bytes(stdin_bytes)
                    .file_name("stdin.bin")
                    .mime_str("application/octet-stream")
                    .unwrap(),
            )
            .text("mode", mode.to_string())
            .text("timeout_secs", timeout.as_secs().to_string());

        // ── 3. POST /v1/proof ───────────────────────────────────────────
        let submit_url = format!("{}/v1/proof", self.base_url);
        let response = self
            .client
            .post(&submit_url)
            .multipart(form)
            .send()
            .await
            .map_err(|e| ClusterError::Http(format!("POST /v1/proof failed: {e}")))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(ClusterError::Http(format!("POST /v1/proof returned {status}: {body}")));
        }

        let submit_resp: serde_json::Value = response
            .json()
            .await
            .map_err(|e| ClusterError::Http(format!("Failed to parse submit response: {e}")))?;

        let proof_id = submit_resp["proof_id"]
            .as_str()
            .ok_or_else(|| ClusterError::Http("Response missing 'proof_id' field".to_string()))?
            .to_string();

        println!("Proof request submitted: {proof_id}");

        // ── 4. Poll GET /v1/proof/:id until completed ───────────────────
        let status_url = format!("{}/v1/proof/{}", self.base_url, proof_id);
        let poll_interval = Duration::from_secs(2);

        loop {
            if start.elapsed() > timeout {
                return Err(ClusterError::Timeout(timeout));
            }

            tokio::time::sleep(poll_interval).await;

            let response = self
                .client
                .get(&status_url)
                .send()
                .await
                .map_err(|e| ClusterError::Http(format!("GET status failed: {e}")))?;

            let status_resp: serde_json::Value = response
                .json()
                .await
                .map_err(|e| ClusterError::Http(format!("Failed to parse status: {e}")))?;

            let status = status_resp["status"].as_str().unwrap_or("unknown");

            match status {
                "completed" => break,
                "pending" => continue,
                "failed" => {
                    return Err(ClusterError::ProofFailed(format!(
                        "Proof {proof_id} failed on the cluster"
                    )));
                }
                "cancelled" => {
                    return Err(ClusterError::ProofFailed(format!(
                        "Proof {proof_id} was cancelled"
                    )));
                }
                other => {
                    return Err(ClusterError::Http(format!("Unexpected proof status: {other}")));
                }
            }
        }

        // ── 5. GET /v1/proof/:id/result to fetch timing metadata ─────────
        let result_url = format!("{}/v1/proof/{}/result", self.base_url, proof_id);
        let response = self
            .client
            .get(&result_url)
            .send()
            .await
            .map_err(|e| ClusterError::Http(format!("GET result failed: {e}")))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(ClusterError::Http(format!("GET result returned {status}: {body}")));
        }

        let result_resp: serde_json::Value = response
            .json()
            .await
            .map_err(|e| ClusterError::Http(format!("Failed to parse result JSON: {e}")))?;

        let server_duration_secs = result_resp["duration_secs"].as_f64();

        // ── 6. GET /v1/proof/:id/download to fetch proof bytes ───────────
        let download_url = format!("{}/v1/proof/{}/download", self.base_url, proof_id);
        let response = self
            .client
            .get(&download_url)
            .send()
            .await
            .map_err(|e| ClusterError::Http(format!("GET download failed: {e}")))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(ClusterError::Http(format!("GET download returned {status}: {body}")));
        }

        let proof_bytes = response
            .bytes()
            .await
            .map_err(|e| ClusterError::Http(format!("Failed to read proof bytes: {e}")))?
            .to_vec();

        let elapsed = start.elapsed();

        if let Some(server_secs) = server_duration_secs {
            println!(
                "Proof {proof_id} completed: server duration {server_secs:.2}s, client elapsed {elapsed:?} ({} bytes)",
                proof_bytes.len()
            );
        } else {
            println!("Proof {proof_id} completed in {elapsed:?} ({} bytes)", proof_bytes.len());
        }

        Ok(ClusterProof { proof_id, proof_bytes, elapsed, server_duration_secs })
    }
}
