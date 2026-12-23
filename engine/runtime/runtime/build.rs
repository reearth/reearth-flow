use std::env;

const COMMIT_VAR: &str = "REEARTH_FLOW_ENGINE_COMMIT";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed={COMMIT_VAR}");

    let version = env::var("CARGO_PKG_VERSION").expect("cargo sets CARGO_PKG_VERSION");
    let commit = env::var(COMMIT_VAR).unwrap_or_default();
    let commit = commit.trim();

    // Semver build metadata: two builds of one version differ, and neither is newer.
    let build_version = if commit.is_empty() {
        version
    } else {
        assert!(
            commit
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "{COMMIT_VAR} must hold only ASCII letters, digits and '-', got {commit:?}"
        );
        format!("{version}+{commit}")
    };
    println!("cargo::rustc-env=REEARTH_FLOW_ENGINE_BUILD_VERSION={build_version}");
}
