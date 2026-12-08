use std::{
    path::{Path, MAIN_SEPARATOR},
    str::FromStr,
    sync::Arc,
};

use reearth_flow_common::{
    dir,
    uri::{Protocol, Uri},
};
use reearth_flow_runtime::feature_store::is_feature_writer_disabled;
use reearth_flow_storage::resolve::StorageResolver;
use tokio::sync::Semaphore;
use tracing::info;
use walkdir::WalkDir;

use reearth_flow_worker::errors::{self, Error};
use reearth_flow_worker::types::metadata::Metadata;

pub(crate) async fn upload_artifact(
    storage_resolver: &Arc<StorageResolver>,
    metadata: &Metadata,
) -> errors::Result<()> {
    let local_artifact_root_path =
        dir::get_job_root_dir_path("workers", metadata.job_id).map_err(|e| {
            Error::failed_to_upload_artifact(format!("Failed to get job root dir: {e}"))
        })?;
    let remote_artifact_root_path = Uri::from_str(metadata.artifact_base_url.as_str())
        .map_err(Error::failed_to_upload_artifact)?;
    // temp-artifacts is only needed by incremental runs, which require the feature store.
    let skip_temp_artifacts = is_feature_writer_disabled();
    if skip_temp_artifacts {
        info!("Feature writer is disabled; skipping upload of temp-artifacts");
    }
    let uris = WalkDir::new(local_artifact_root_path.clone())
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| {
            e.path().is_file()
                && should_upload(e.path(), &local_artifact_root_path, skip_temp_artifacts)
        })
        .filter_map(|entry| entry.path().as_os_str().to_str().map(String::from))
        .map(|entry| Uri::from_str(entry.as_str()))
        .flat_map(Result::ok)
        .collect::<Vec<_>>();
    let local_artifact_root_path = Uri::from_str(
        local_artifact_root_path
            .to_string_lossy()
            .to_string()
            .as_str(),
    )
    .map_err(Error::failed_to_upload_artifact)?;

    let semaphore = Arc::new(Semaphore::new(5));

    let futures = uris
        .iter()
        .map(|uri| {
            let local_artifact_root_path = local_artifact_root_path.clone();
            let remote_artifact_root_path = remote_artifact_root_path.clone();
            let semaphore = semaphore.clone();
            async move {
                let _permit_guard = semaphore
                    .acquire_owned()
                    .await
                    .map_err(Error::failed_to_upload_artifact)?;

                let storage = storage_resolver
                    .resolve(uri)
                    .map_err(Error::failed_to_upload_artifact)?;
                let bytes = storage
                    .get(uri.path().as_path())
                    .await
                    .map_err(Error::failed_to_upload_artifact)?;
                let bytes = bytes
                    .bytes()
                    .await
                    .map_err(Error::failed_to_upload_artifact)?;

                let s = uri.to_string();
                let s = s.replace(&local_artifact_root_path.to_string(), "");
                let s = s.trim_start_matches(MAIN_SEPARATOR).to_string();
                let location = remote_artifact_root_path
                    .join(metadata.job_id.to_string())
                    .map_err(Error::failed_to_upload_artifact)?;
                let location = location.join(s).map_err(Error::failed_to_upload_artifact)?;
                let root_storage = storage_resolver
                    .resolve(&location)
                    .map_err(Error::failed_to_upload_artifact)?;

                info!("Uploading artifact from {:?} to {:?}", uri, location);
                let path = location.path();
                let result = match location.protocol() {
                    Protocol::Google => root_storage.put_if_not_exists(path.as_path(), bytes).await,
                    Protocol::File | Protocol::Ram | Protocol::Http | Protocol::Https => {
                        root_storage.put(path.as_path(), bytes).await
                    }
                };
                result.map_err(Error::failed_to_upload_artifact)?;
                Ok(())
            }
        })
        .collect::<Vec<_>>();
    futures::future::try_join_all(futures).await?;
    Ok(())
}

const EXCLUDED_SUBDIRS: &[&str] = &[
    "assets",
    "previous-artifacts",
    "previous-temp-artifacts",
    "previous-feature-store",
];

fn should_upload(path: &Path, job_root: &Path, skip_temp_artifacts: bool) -> bool {
    if EXCLUDED_SUBDIRS
        .iter()
        .any(|subdir| path.starts_with(job_root.join(subdir)))
    {
        return false;
    }
    !(skip_temp_artifacts && path.starts_with(job_root.join("temp-artifacts")))
}

/// Builds the remote artifact job root URI (e.g., GCS) for the given job.
pub(crate) fn artifact_job_root_uri(
    metadata: &Metadata,
    job_id: uuid::Uuid,
) -> errors::Result<Uri> {
    let base = Uri::from_str(metadata.artifact_base_url.as_str())
        .map_err(Error::failed_to_upload_artifact)?;
    base.join(job_id.to_string())
        .map_err(Error::failed_to_upload_artifact)
}

/// Builds the remote artifact job subdirectory URI (e.g., GCS) for the given job.
pub(crate) fn artifact_job_subdir_root_uri(
    metadata: &Metadata,
    job_id: uuid::Uuid,
    subdir: &str,
) -> errors::Result<Uri> {
    let job_root = artifact_job_root_uri(metadata, job_id)?;
    job_root
        .join(subdir)
        .map_err(Error::failed_to_upload_artifact)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_should_upload() {
        let root = Path::new("/jobs/job-1");
        let temp = root.join("temp-artifacts/x/a.gml");
        assert!(should_upload(&root.join("artifacts/out.zip"), root, true));
        assert!(!should_upload(&root.join("assets/in.zip"), root, false));
        assert!(should_upload(&temp, root, false));
        assert!(!should_upload(&temp, root, true));
    }
}
