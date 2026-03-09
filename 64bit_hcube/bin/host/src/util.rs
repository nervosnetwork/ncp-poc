//! Debug utilities for testing and inspecting trace data.
//!
//! This module is only compiled when the `debug-utils` feature is enabled:
//! ```bash
//! cargo build --features debug-utils
//! ```

#![cfg(feature = "debug-utils")]
#![allow(dead_code)]

use bytes::Bytes;
use ckb_script::{ScriptGroupType, ScriptVersion};
use ckb_types::{packed::RawTransaction, prelude::Entity};
use ncp_types::ScriptGroupTraces;

/// Print the values being sent to the guest
fn print_host_input(tx: &RawTransaction, script_traces: &[ScriptGroupTraces]) {
    println!("\n=== Sending to SP1 Guest ===");
    println!("\n--- Host: Values being sent ---");
    println!("  Transaction bytes: {}", tx.as_bytes().len());
    println!("  Number of traces: {}", script_traces.len());
    for (i, trace) in script_traces.iter().enumerate() {
        let version_str = match trace.script_version {
            ScriptVersion::V0 => "V0",
            ScriptVersion::V1 => "V1",
            ScriptVersion::V2 => "V2",
        };
        let type_str = match trace.script_group_type {
            ScriptGroupType::Lock => "Lock",
            ScriptGroupType::Type => "Type",
        };
        println!("  Trace {}:", i);
        println!("    script_version: {}", version_str);
        println!("    script_group_type: {}", type_str);
        println!("    script_hash: {}", hex::encode(trace.script_hash.as_slice()));
        println!("    trace_data_len: {} bytes", trace.machine_trace_data.len());
        println!("    program_elf_len: {} bytes", trace.machine_program_elf.len());
    }
}

/// Test that all traces replay correctly (exit code 0).
fn test_all_traces(traces: &[ScriptGroupTraces]) {
    println!("\n=== Testing all traces ===");
    let mut all_passed = true;
    for (i, trace) in traces.iter().enumerate() {
        let mut machine = init_machine(trace);
        let result = machine.run().unwrap();
        let status = if result == 0 { "PASS" } else { "FAIL" };
        println!("Trace {}: result={} [{}]", i, result, status);
        if result != 0 {
            all_passed = false;
        }
    }

    if all_passed {
        println!("All {} traces passed!", traces.len());
    } else {
        println!("ERROR: Some traces failed!");
    }
}

/// Test that a corrupted trace fails (exit code != 0).
fn test_corrupted_trace(traces: &[ScriptGroupTraces]) {
    println!("\n=== Testing with corrupted trace ===");
    let Some(first_trace) = traces.first() else {
        println!("No traces to corrupt");
        return;
    };

    let mut corrupted_trace = first_trace.clone();
    let mut trace_bytes = corrupted_trace.machine_trace_data.to_vec();

    if trace_bytes.len() <= 100 {
        println!("Trace too short to corrupt");
        return;
    }

    // Flip a byte in the middle of the trace data
    trace_bytes[100] ^= 0xFF;
    corrupted_trace.machine_trace_data = Bytes::from(trace_bytes);

    let mut machine = init_machine(&corrupted_trace);
    let result = machine.run().unwrap();
    if result != 0 {
        println!("Corrupted trace correctly failed with result={}", result);
    } else {
        println!("ERROR: Corrupted trace unexpectedly passed!");
    }
}
