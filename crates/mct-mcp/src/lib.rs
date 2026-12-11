//! MCT MCP Streamable HTTP server (external + delegated scopes).

pub mod protocol;
pub mod server;
pub mod tools;

pub use protocol::{Scope, PAUSED_ERROR_CODE, PAUSED_MESSAGE};
pub use server::{build_router, McpRuntime, McpState};
pub use tools::ToolContext;
