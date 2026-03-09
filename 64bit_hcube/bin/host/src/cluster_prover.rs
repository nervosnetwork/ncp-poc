//! Thin HTTP client for submitting proofs to a self-hosted sp1-cluster.
//!
//! This module has no compile-time dependency on sp1-cluster crates.
//! To make the project work, we had to make patches in ckb-vm and ckb-vm-contrib and have our project compile them from source. For sp1-cluster, this is not the case.
//! We have patched it, but when we compile the source code for ncp, we don't have to compile sp1-cluster.
//! This was a deliberate strategic choice in order to avoid compiling sp1-cluster in the cases where we would run a local CUDA prover.
//!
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
    /// Internal error
    ProofFailed(String),
    /// HTTP / network error communicating with the cluster.
    Http(String),
    /// The proof did not complete within the deadline.
    Timeout(Duration),
    /// Serialization error.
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
    pub(crate) proof_id: String,
    pub(crate) proof_bytes: Vec<u8>, // raw proof bytes
    pub(crate) elapsed: Duration,
    pub(crate) server_duration_secs: Option<f64>,
}

pub(crate) struct ClusterProver {
    base_url: String, // base URL of the cluster HTTP API (e.g., `http://localhost:3000`).
    client: reqwest::Client,
}

impl ClusterProver {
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

        let form = self.build_proof_form(elf, stdin, mode, timeout)?;
        let proof_id = self.submit_proof_request(form).await?;
        self.poll_until_completed(&proof_id, start, timeout).await?;
        let server_duration_secs = self.fetch_proof_result(&proof_id).await?;
        let proof_bytes = self.download_proof(&proof_id).await?;

        let elapsed = start.elapsed();
        self.log_completion(&proof_id, elapsed, server_duration_secs, proof_bytes.len());

        Ok(ClusterProof { proof_id, proof_bytes, elapsed, server_duration_secs })
    }

    fn build_proof_form(
        &self,
        elf: &[u8],
        stdin: &SP1Stdin,
        mode: &str,
        timeout: Duration,
    ) -> Result<multipart::Form, ClusterError> {
        let stdin_bytes = bincode::serialize(stdin).map_err(|e| {
            ClusterError::Serialization(format!("Failed to bincode-serialize SP1Stdin: {e}"))
        })?;

        println!("DEBUG: ELF size: {} bytes, stdin size: {} bytes", elf.len(), stdin_bytes.len());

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

        Ok(form)
    }

    async fn submit_proof_request(&self, form: multipart::Form) -> Result<String, ClusterError> {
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
        Ok(proof_id)
    }

    async fn poll_until_completed(
        &self,
        proof_id: &str,
        start: Instant,
        timeout: Duration,
    ) -> Result<(), ClusterError> {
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
                "completed" => return Ok(()),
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
    }

    async fn fetch_proof_result(&self, proof_id: &str) -> Result<Option<f64>, ClusterError> {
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

        Ok(result_resp["duration_secs"].as_f64())
    }

    async fn download_proof(&self, proof_id: &str) -> Result<Vec<u8>, ClusterError> {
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

        Ok(proof_bytes)
    }

    fn log_completion(
        &self,
        proof_id: &str,
        elapsed: Duration,
        server_duration_secs: Option<f64>,
        proof_size: usize,
    ) {
        if let Some(server_secs) = server_duration_secs {
            println!(
                "Proof {proof_id} completed: server duration {server_secs:.2}s, client elapsed {elapsed:?} ({proof_size} bytes)"
            );
        } else {
            println!("Proof {proof_id} completed in {elapsed:?} ({proof_size} bytes)");
        }
    }
}
