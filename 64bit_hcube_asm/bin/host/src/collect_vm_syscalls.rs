use ckb_mock_tx_types::Resource;
use ckb_script::{types::Machine, ScriptGroup, TransactionScriptsVerifier};
use ckb_vm_syscall_tracer::{
    generated::traces::Syscalls, BinaryLocator, BinaryLocatorCollector, Collector, CollectorResult,
    SyscallBasedCollector,
};

use crate::vefier_context::VerifierGroupContext;

/// Run the syscall collector for one script group. Root VM for this script is always
/// [CollectorKey] `{ vm_id: 0, generation_id: 0 }` in the returned traces.
pub fn collect_vm_syscalls_for_group(
    base: &VerifierGroupContext,
    group: &ScriptGroup,
) -> CollectorResult<(BinaryLocator, Syscalls)> {
    let collector: BinaryLocatorCollector<SyscallBasedCollector> =
        BinaryLocatorCollector::default();
    let verifier: TransactionScriptsVerifier<Resource, _, Machine> =
        TransactionScriptsVerifier::new_with_generator(
            base.verifier_resolve_transaction.clone(), // Arc clone is cheap
            base.verifier_resource.clone(),
            base.verifier_consensus.clone(),
            base.verifier_tx_env.clone(),
            BinaryLocatorCollector::<SyscallBasedCollector>::syscall_generator,
            collector.clone(),
        );
    match collector.collect(&verifier, group) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("collect_vm_syscalls_for_group: {}", err);
            std::process::exit(254);
        }
    }
}
