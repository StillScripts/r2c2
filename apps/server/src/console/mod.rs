mod domains;
mod edge_sync;
mod inspire;
mod mcp;
mod sites;

use laravel::schedule::{self, Schedule};

use crate::media;
use crate::models::Connection;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.call(media::sweep_uploads).hourly();
    schedule.call(Connection::sweep).hourly();
    schedule.call(crate::domains::check_pending).every_minute();
}
