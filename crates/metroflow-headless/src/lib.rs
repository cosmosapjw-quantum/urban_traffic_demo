//! Standalone research backend. No PyO3, foreign runtime or subprocess.
pub mod access;
pub mod input;
pub mod kinetics;
pub mod preflight;
pub mod prepare;
pub mod queue;
pub mod receipt;

pub mod active_kinetic;
pub mod active_network;

pub mod gap_clock;

pub mod pair_dynamics;

pub mod marked_transport;

pub mod service_feasibility;

pub mod terminal_synthesis;

pub mod akm3;

pub mod two_speed;

pub mod akm4_footprint;

pub mod akm4_marked_rank;

pub mod akm4_adaptive_split;

pub mod e7_audit;

pub mod e6_audit;

pub mod k04_audit;
pub mod k05_audit;

pub mod k06_audit;
pub mod k06_receipt_audit;
