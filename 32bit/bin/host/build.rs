use sp1_build::{BuildArgs, build_program_with_args};

fn main() {
    let args = BuildArgs {
        elf_name: Some("elf_compiled_guest".to_string()),
        rustflags: vec!["-C".to_string(), "llvm-args=-inline-threshold=4328".to_string()],
        ..Default::default()
    };
    build_program_with_args("../guest", args);
}
