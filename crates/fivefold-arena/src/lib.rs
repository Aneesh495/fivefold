pub mod acceptance;
pub mod arena;
pub mod audit;
pub mod proof_suite;

pub use acceptance::{
    run_full_acceptance_campaign, run_integrated_demo, write_proof_bundle, DemoOutput,
    HardwareEnvironment,
};
pub use arena::{run_arena_campaign, ArenaConfig};
pub use audit::run_audit_suite;
pub use proof_suite::generate_and_verify_proof_batch;
