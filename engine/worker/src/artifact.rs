use std::{path::MAIN_SEPARATOR, str::FromStr, sync::Arc};

use reearth_flow_common::{
    dir,
    uri::{Protocol, Uri},
};
use reearth_flow_storage::resolve::StorageResolver;
use tokio::sync::Semaphore;
use tracing::info;
use walkdir::WalkDir;

use reearth_flow_worker::errors::{self, Error};
use reearth_flow_worker::types::job_complete_event::JobCompleteEvent;
use reearth_flow_worker::types::metadata::Metadata;

/// Writes the run's diagnostics into the local job root so `upload_artifact`
/// sweeps it to GCS alongside the logs, giving completed jobs a durable copy
/// independent of the database driver.
pub(crate) fn write_diagnostics_artifact(
    job_id: uuid::Uuid,
    event: &JobCompleteEvent,
) -> errors::Result<()> {
    let root = dir::get_job_root_dir_path("workers", job_id).map_err(|e| {
        Error::failed_to_upload_artifact(format!("Failed to get job root dir: {e}"))
    })?;
    std::fs::create_dir_all(&root).map_err(Error::failed_to_upload_artifact)?;
    let json = serde_json::to_vec(event).map_err(Error::failed_to_upload_artifact)?;
    std::fs::write(root.join("diagnostics.json"), json).map_err(Error::failed_to_upload_artifact)
}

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
    let uris = WalkDir::new(local_artifact_root_path.clone())
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| {
            e.path().is_file()
                && !e
                    .path()
                    .starts_with(local_artifact_root_path.join("assets"))
                && !e
                    .path()
                    .starts_with(local_artifact_root_path.join("previous-artifacts"))
                && !e
                    .path()
                    .starts_with(local_artifact_root_path.join("previous-temp-artifacts"))
                && !e
                    .path()
                    .starts_with(local_artifact_root_path.join("previous-feature-store"))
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
                match result {
                    Err(object_store::Error::AlreadyExists { .. }) => {
                        info!(
                            "Artifact at {:?} was already uploaded by an earlier attempt",
                            location
                        );
                        Ok(())
                    }
                    result => result.map_err(Error::failed_to_upload_artifact),
                }
            }
        })
        .collect::<Vec<_>>();
    futures::future::try_join_all(futures).await?;
    Ok(())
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
    use reearth_flow_worker::types::job_complete_event::JobResult;

    #[test]
    fn write_diagnostics_artifact_lands_in_the_job_root() {
        let job_id = uuid::Uuid::new_v4();
        let event = JobCompleteEvent::new(uuid::Uuid::new_v4(), job_id, JobResult::Success);

        write_diagnostics_artifact(job_id, &event).unwrap();

        let root = dir::get_job_root_dir_path("workers", job_id).unwrap();
        let raw = std::fs::read(root.join("diagnostics.json")).unwrap();
        let back: JobCompleteEvent = serde_json::from_slice(&raw).unwrap();
        assert_eq!(back.job_id, job_id);
        let _ = std::fs::remove_dir_all(root);
    }
}
