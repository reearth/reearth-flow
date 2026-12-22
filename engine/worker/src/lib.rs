mod action_log_parser;
pub mod errors;
pub mod logger;
pub mod pubsub;
#[cfg(feature = "new-geometry")]
pub mod render_view;
pub mod types;
mod user_facing_log_handler;
pub mod wrapper;

/// The engine this worker was built as: the Cargo version, plus the commit as
/// build metadata (`<version>+<sha>`) when the build set `REEARTH_FLOW_ENGINE_COMMIT`.
/// It identifies what produced an output, so builds of one version from different commits differ.
pub const ENGINE_VERSION: &str = env!("REEARTH_FLOW_ENGINE_BUILD_VERSION");
