use std::process::ExitCode;

use app::migrations;

// mimalloc handles a server's many small, short-lived allocations across threads faster than the system allocator...
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let mut app = app::configure();
    let arguments = std::env::args_os().skip(1);
    if migrations::needed_by(arguments.map(|argument| argument.to_string_lossy().into_owned())) {
        app = app.booted(async |_| migrations::refuse_pending().await);
    }

    app.run()
}
