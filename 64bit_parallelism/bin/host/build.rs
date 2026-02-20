use sp1_build::{BuildArgs, build_program_with_args};

fn main() {
    // Build guest-worker ELF (needed for verifying key in aggregation)

    let compilation_args = BuildArgs {
        rustflags: vec!["-C".to_string(), "llvm-args=-inline-threshold=4328".to_string()],
        ..Default::default()
    };

    let worker_guest_args = BuildArgs {
        elf_name: Some("elf_compiled_guest-worker".to_string()),
        rustflags: compilation_args.rustflags.clone(),
        ..Default::default()
    };

    let aggregator_guest_args = BuildArgs {
        elf_name: Some("elf_compiled_guest-aggregator".to_string()),
        rustflags: compilation_args.rustflags.clone(),
        ..Default::default()
    };

    build_program_with_args("../guest-worker", worker_guest_args);
    build_program_with_args("../guest-aggregator", aggregator_guest_args);
}
