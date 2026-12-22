/// The engine this was built as: the Cargo version, plus the commit as build
/// metadata (`<version>+<sha>`) when the build set `REEARTH_FLOW_ENGINE_COMMIT`.
/// It identifies what produced an output, so builds of one version from different commits differ.
pub const ENGINE_VERSION: &str = env!("REEARTH_FLOW_ENGINE_BUILD_VERSION");

pub mod builder_dag;
pub mod cache;
pub mod dag_schemas;
pub mod diagnostics;
pub mod epoch;
pub mod errors;
pub mod event;
pub mod executor;
pub mod executor_operation;
pub mod feature_store;
pub mod forwarder;
pub mod incremental;
pub mod kvs;
pub mod node;
pub mod schema_infer;
pub mod schema_sample;
pub mod shutdown;
