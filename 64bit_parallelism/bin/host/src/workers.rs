//! Simple Multi-GPU Worker Pool
//!
//! Each worker runs as a SEPARATE minimal binary (gpu-worker) with only prover logic.
//! Workers are reused for multiple tasks via stdin/stdout pipes.

use std::process::Stdio;

use futures::stream::{self, StreamExt};
use ncp_types::ScriptGroupTrace;
use ncp_types::error::HostError;
use ncp_types::protocol::{HostMessage, WorkerMessage, read_message_async, write_message_async};
use sp1_sdk::{SP1ProofWithPublicValues, SP1PublicValues};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::Mutex;

/// Result from worker - either a full proof or just public values (execute-only mode)
pub enum WorkerResult {
    Proof(SP1ProofWithPublicValues),
    PublicValues(SP1PublicValues),
}

/// Path to the gpu-worker binary (relative to host binary)
fn worker_binary_path() -> Result<std::path::PathBuf, HostError> {
    let exe = std::env::current_exe()
        .map_err(|e| HostError::ProcessSpawnError(format!("current_exe: {e}")))?;

    // gpu-worker should be in same directory as ckb-host
    let dir =
        exe.parent().ok_or_else(|| HostError::ProcessSpawnError("exe has no parent".into()))?;

    Ok(dir.join("gpu-worker"))
}

/// A single GPU worker process
struct Worker {
    id: usize,
    child: Child,
    stdin: ChildStdin,
    stdout: ChildStdout,
}

/// Pool of GPU workers - each worker handles one GPU
pub struct GpuWorkerPool {
    workers: Vec<Mutex<Worker>>,
}

impl GpuWorkerPool {
    /// Spawn N worker processes (one per GPU, or mock provers for testing)
    pub async fn new(num_workers: usize, mock: bool) -> Result<Self, HostError> {
        let worker_bin = worker_binary_path()?;

        if !worker_bin.exists() {
            return Err(HostError::ProcessSpawnError(format!(
                "gpu-worker binary not found at {:?}. Build it with: cargo build -p gpu-worker --release",
                worker_bin
            )));
        }

        let mut workers = Vec::with_capacity(num_workers);

        for i in 0..num_workers {
            // Run the gpu-worker binary, Command is tokio's async process spawner
            // Worker uses SP1's native with_device_id(gpu_id) API for GPU selection
            let mut cmd = Command::new(&worker_bin);
            cmd.arg(i.to_string()) // GPU device ID or worker ID passed as arg
                .stdin(Stdio::piped()) // Host to write tasks to worker
                .stdout(Stdio::piped()) // Worker writes results back to host
                .stderr(Stdio::inherit()) // debugging eprint
                .kill_on_drop(true);

            // Pass mock mode as env var
            if mock {
                cmd.env("SP1_MOCK", "1");
            }

            let mut child =
                cmd.spawn().map_err(|e| HostError::ProcessSpawnError(format!("spawn {i}: {e}")))?;

            // Extract pipe handles from the child, take moves ownership so we can use them independently
            let stdin = child.stdin.take().unwrap();
            let mut stdout = child.stdout.take().unwrap();

            // Wait for worker to signal READY (after prover initialization)
            println!("[Pool] Waiting for worker {} to initialize prover...", i);
            let ready_msg: WorkerMessage = read_message_async(&mut stdout).await.map_err(|e| {
                HostError::ProcessSpawnError(format!("worker {i} failed to initialize: {e}"))
            })?;

            // Validate signal, we expect READY after prover initialization
            if !matches!(ready_msg, WorkerMessage::Ready) {
                return Err(HostError::ProcessSpawnError(format!(
                    "worker {i} sent unexpected signal: {:?}",
                    ready_msg
                )));
            }

            println!("[Pool] Worker {} ready (PID {:?})", i, child.id());

            // Stores the worker in the pool
            workers.push(Mutex::new(Worker { id: i, child, stdin, stdout }));
        }

        Ok(GpuWorkerPool { workers })
    }

    /// Prove all traces in parallel using available workers
    pub async fn prove_all(
        &self,
        traces: Vec<ScriptGroupTrace>,
        generate_proof: bool,
    ) -> Vec<Result<WorkerResult, String>> {
        let num_workers = self.workers.len();

        // Process traces with bounded concurrency (one per worker)
        // Basically we create a stream of tasks, each task is sending one trace to a worker and waiting for the result,
        // then we buffer_unordered with the number of workers to run up to that many tasks in parallel and get results as they come
        stream::iter(traces.into_iter().enumerate())
            .map(|(i, trace)| {
                // for eaxch trace create a future
                let worker = &self.workers[i % num_workers];
                async move {
                    // queueing, if worker 0 is busy, the next task for 0 waits at the Mutex
                    let mut w = worker.lock().await;
                    prove_on_worker(&mut w, trace, generate_proof).await
                }
            })
            .buffer_unordered(num_workers) // starts polling up to n futures at once
            .collect()
            .await
    }

    /// Shutdown all workers gracefully, then force kill if needed
    pub async fn shutdown(&self) {
        for worker in &self.workers {
            let mut w = worker.lock().await;
            
            // Try graceful shutdown first
            let _ = write_message_async(&mut w.stdin, &HostMessage::Shutdown).await;
            
            // Give it a moment to exit gracefully
            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
            
            // Force kill the process to ensure GPU resources are released
            // This is necessary because SP1's CUDA cleanup can hang
            if let Err(e) = w.child.kill().await {
                eprintln!("[Pool] Warning: failed to kill worker {}: {}", w.id, e);
            }
            
            // Wait for the process to fully terminate
            let _ = w.child.wait().await;
        }
        
        // Also kill any orphaned sp1-gpu-server processes
        // These are spawned by the CudaProver and may not be cleaned up properly
        #[cfg(unix)]
        {
            let _ = tokio::process::Command::new("pkill")
                .args(["-9", "sp1-gpu-server"])
                .output()
                .await;
        }
    }
}

// ============== Worker Communication ==============

/// Send a task to worker and get result
async fn prove_on_worker(
    w: &mut Worker,
    trace: ScriptGroupTrace,
    generate_proof: bool,
) -> Result<WorkerResult, String> {
    let id = w.id;

    // Send proving task
    let msg = HostMessage::Task { payload: trace.to_raw_bytes(), generate_proof };
    write_message_async(&mut w.stdin, &msg).await.map_err(|e| format!("w{id}: send task: {e}"))?;

    // Read response
    let response: WorkerMessage = read_message_async(&mut w.stdout)
        .await
        .map_err(|e| format!("w{id}: read response: {e}"))?;

    match response {
        WorkerMessage::Success(data) => {
            if generate_proof {
                // Deserialize as full proof
                bincode::deserialize::<SP1ProofWithPublicValues>(&data)
                    .map(WorkerResult::Proof)
                    .map_err(|e| format!("w{id}: deserialize proof: {e}"))
            } else {
                // Deserialize as public values only (execute mode)
                bincode::deserialize::<SP1PublicValues>(&data)
                    .map(WorkerResult::PublicValues)
                    .map_err(|e| format!("w{id}: deserialize public values: {e}"))
            }
        }
        WorkerMessage::Error(e) => Err(e),
        WorkerMessage::Ready => Err(format!("w{id}: unexpected Ready message")),
    }
}
