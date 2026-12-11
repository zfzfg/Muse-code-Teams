//! Native Rust MSP v1 client for Muse Code (`muse serve` over stdio).
//!
//! Modules:
//! - [`locator`] – CLI path resolution (config -> PATH -> install fallback)
//! - [`process`] – Windows `.cmd` spawn, env hygiene, Job Objects
//! - [`protocol`] – UUIDv7, verbatim paths, model/effort validation
//! - [`client`] – JSON-RPC connection, handshake, turns, approvals
//! - [`catalog`] – read-only `model/list` probing

pub mod catalog;
pub mod client;
pub mod locator;
pub mod process;
pub mod protocol;

pub use client::{
    connect_default, ConnectConfig, InitializeInfo, MspConnection, MspNotification, RpcError,
    ServerRequest,
};
pub use protocol::{
    canonical_workspace, find_model, model_selection, new_uuid_v7, normal_path, parse_model_list,
    validate_effort_for_model, validate_reasoning_effort, ModelEntry, VALID_EFFORTS,
};
