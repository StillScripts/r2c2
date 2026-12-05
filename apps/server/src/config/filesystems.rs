use laravel::config::filesystems::{Filesystems, LocalDisk};
use laravel::config::{self, Env};

#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);

    // What the edge Worker serves, under the keys in `packages/core/src/keys.ts`. Local until
    // `port-edge-sync-to-laravel` points it at the R2 bucket.
    filesystems.add_disk("edge", LocalDisk::new("storage/app/edge"));

    filesystems
}
