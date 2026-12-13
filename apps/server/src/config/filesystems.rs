use laravel::config::filesystems::{Filesystems, LocalDisk, S3Disk};
use laravel::config::{self, Env};

/// The disk that holds what the edge Worker serves (ADR-043).
pub const EDGE_DISK: &str = "edge";

/// The R2 bucket when it's configured; otherwise a local disk, so a fresh checkout can still
/// upload. Tests replace it with `storage::fake(EDGE_DISK)`.
#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);
    let setting = |key: &str| env.get::<String>(key).filter(|value| !value.is_empty());

    match (
        setting("R2_ENDPOINT"),
        setting("R2_BUCKET"),
        setting("R2_ACCESS_KEY_ID"),
        setting("R2_SECRET_ACCESS_KEY"),
    ) {
        (Some(endpoint), Some(bucket), Some(key), Some(secret)) => filesystems.add_disk(
            EDGE_DISK,
            S3Disk::new(bucket, "auto")
                .endpoint(endpoint)
                .path_style()
                .credentials(key, secret),
        ),
        _ => filesystems.add_disk(EDGE_DISK, LocalDisk::new("storage/app/edge").mount("/_edge")),
    };

    filesystems
}
