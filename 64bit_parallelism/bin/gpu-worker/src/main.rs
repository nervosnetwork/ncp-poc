//! Minimal GPU Worker Binary
//!
//! This binary ONLY does proving
//! Protocol: stdin -> prove -> stdout (using typed HostMessage/WorkerMessage)

use ncp_dto::ScriptGroupTrace;
use ncp_types::protocol::{HostMessage, WorkerMessage, read_message, write_message};
use sp1_sdk::{Elf, MockProver, ProveRequest, Prover, ProverClient, SP1Stdin, include_elf};

const GUEST_ELF: Elf = include_elf!("ckb-guest-worker");

// Using #[tokio::main] ensures the runtime context is active during Drop
// This is required by SP1's CUDA client which spawns tasks during cleanup
#[tokio::main]
async fn main() {
    // Check for mock mode via environment variable
    let mock_mode = std::env::var("SP1_MOCK").is_ok();

    // Parse worker ID from args (GPU device ID in CUDA mode, just an ID in mock mode)
    let worker_id: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);

    if mock_mode {
        eprintln!("[Mock{worker_id}] Initializing mock prover...");
        run_mock(worker_id).await;
    } else {
        eprintln!("[GPU{worker_id}] Initializing CUDA prover...");
        run_cuda(worker_id).await;
    }
}

/// Run with MockProver (for testing without GPU)
async fn run_mock(worker_id: u32) {
    let prover = MockProver::new().await;
    let pk = prover.setup(GUEST_ELF).await.expect("setup failed");
    eprintln!("[Mock{worker_id}] Ready");
    run_loop(&prover, &pk).await;
}

/// Run with CudaProver (production)
async fn run_cuda(worker_id: u32) {
    let prover = ProverClient::builder().cuda().with_device_id(worker_id).build().await;
    let pk = prover.setup(GUEST_ELF).await.expect("setup failed");
    eprintln!("[GPU{worker_id}] Ready");
    run_loop(&prover, &pk).await;
}

/// Main proving loop - works with any prover implementing Prover trait
async fn run_loop<P: Prover>(prover: &P, pk: &P::ProvingKey) {
    let mut stdin = std::io::stdin().lock();
    let mut stdout = std::io::stdout().lock();

    // Signal to host that we're ready
    let _ = write_message(&mut stdout, &WorkerMessage::Ready);

    loop {
        // Read next message from host
        let msg: HostMessage = match read_message(&mut stdin) {
            Ok(m) => m,
            Err(_) => break, // EOF or error, exit gracefully
        };

        match msg {
            HostMessage::Task { payload, generate_proof } => {
                // Deserialize the trace
                let trace_result = rkyv::from_bytes::<ScriptGroupTrace, rkyv::rancor::Error>(&payload)
                    .map_err(|e| e.to_string());

                let result: Result<Vec<u8>, String> = match trace_result {
                    Ok(trace) => {
                        // Input serialization for SP1 prover
                        let input = match rkyv::to_bytes::<rkyv::rancor::Error>(&trace) {
                            Ok(bytes) => bytes.into_vec(),
                            Err(e) => {
                                let response = WorkerMessage::Error(e.to_string());
                                let _ = write_message(&mut stdout, &response);
                                continue;
                            }
                        };
                        let mut sp1_stdin = SP1Stdin::new();
                        sp1_stdin.write_vec(input);

                        if generate_proof {
                            // Generate actual proof
                            prover.prove(pk, sp1_stdin).compressed().await
                                .map_err(|e| e.to_string())
                                .and_then(|proof| bincode::serialize(&proof).map_err(|e| e.to_string()))
                        } else {
                            // Execute only (no proof)
                            prover.execute(GUEST_ELF, sp1_stdin).await
                                .map_err(|e| e.to_string())
                                .and_then(|(public_values, report)| {
                                    eprintln!("Execution report: SP1 cycles: {}", report.total_instruction_count());
                                    bincode::serialize(&public_values).map_err(|e| e.to_string())
                                })
                        }
                    }
                    Err(e) => Err(e),
                };

                // Send response
                let response = match result {
                    Ok(data) => WorkerMessage::Success(data),
                    Err(e) => WorkerMessage::Error(e),
                };
                let _ = write_message(&mut stdout, &response);
            }
            HostMessage::Shutdown => break,
        }
    }
}
