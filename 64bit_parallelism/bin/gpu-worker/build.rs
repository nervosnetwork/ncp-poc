use sp1_build::{BuildArgs, build_program_with_args};

fn main() {
    let args =
        BuildArgs { elf_name: Some("elf_compiled_guest-worker".to_string()), ..Default::default() };
    build_program_with_args("../guest-worker", args);
}
