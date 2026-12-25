#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    #[cfg(unix)]
    forbid_core_dumps();
    keepo::ui::run();
}

/// A crash dump would write the open vault to disk. One byte, not zero: Linux still hands dumps
/// to a crash collector when the limit is zero.
#[cfg(unix)]
fn forbid_core_dumps() {
    use rustix::process::{Resource, Rlimit, setrlimit};
    let limit = Rlimit { current: Some(1), maximum: Some(1) };
    if let Err(e) = setrlimit(Resource::Core, limit) {
        eprintln!("Não foi possível desligar os despejos de memória: {e}");
    }
}
