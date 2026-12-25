use std::process::ExitCode;

use app::migrations;

// mimalloc handles a server's many small, short-lived allocations across threads faster than the system allocator...
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();

    let mut app = app::configure();
    if migrations::needed_by(&arguments) {
        app = app.booted(async |_| migrations::refuse_pending().await);
    }

    app.run()
}
