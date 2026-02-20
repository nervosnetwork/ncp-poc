use sp1_build::BuildArgs;

fn main() {
    let args = BuildArgs {
        rustflags: vec!["-C".to_string(), "llvm-args=-inline-threshold=4328".to_string()],
        ..Default::default()
    };

    sp1_build::build_program_with_args("../guest", args);
    // sp1_build::build_program("../guest");
}
