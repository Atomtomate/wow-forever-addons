//! The app's Connect this PC without a window, to try a hub by hand (`docs/CONTRACT.md` §3.4):
//!
//! `FF_CONFIG_DIR=<new folder> cargo run -p forever-friends-core --example connect -- '<link>'
//! [--to http://127.0.0.1:PORT] [--undo]`
//!
//! It reads the link as the app does, asks, redeems, shows the member and then says That's me
//! (no game folder, so nothing is installed) or, with `--undo`, Undo. `--to` replaces the origin
//! after the link is read: a hub on loopback writes its https `PUBLIC_URL` into the link. The
//! code is never printed. Exit 0 when it went through, 1 otherwise.
use forever_friends_core::clock::{CancelFlag, Clock, SystemClock, SystemSleeper};
use forever_friends_core::config::ConfigDir;
use forever_friends_core::connect::{self, Attempt, Failure, Parsed};
use forever_friends_core::key::OsKeys;
use forever_friends_core::link::Env;
use forever_friends_core::transport::ureq::UreqTransport;
use std::process::ExitCode;
use std::time::Duration;

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let undo = args
        .iter()
        .position(|a| a == "--undo")
        .map(|i| args.remove(i))
        .is_some();
    let to = args
        .iter()
        .position(|a| a == "--to")
        .filter(|i| i + 1 < args.len())
        .map(|i| {
            args.remove(i);
            args.remove(i)
        });
    let Some(folder) = std::env::var_os("FF_CONFIG_DIR") else {
        eprintln!("Set FF_CONFIG_DIR to a new folder: this program writes a link there.");
        return ExitCode::FAILURE;
    };
    let Parsed::Link(mut link) = connect::parse(&args) else {
        eprintln!("{}", connect::INVALID);
        return ExitCode::FAILURE;
    };
    link.origin = to.unwrap_or(link.origin);
    println!("Connect this PC to {}?", link.origin);
    let (dir, transport) = (ConfigDir::new(folder), UreqTransport::new(Duration::from_secs(20)));
    let env = Env {
        transport: &transport,
        user_agent: &forever_friends_core::service::user_agent(),
        clock: &SystemClock,
        sleeper: &SystemSleeper::new(CancelFlag::new()),
        keys: &OsKeys,
    };
    let at = match Attempt::new(&OsKeys, link, SystemClock.now_unix()) {
        Ok(at) => at,
        Err(e) => return fail(&e.to_string()),
    };
    println!("Connect");
    match connect::redeem(&env, &dir, &at, "EXAMPLE-PC") {
        Ok(member) if undo => {
            println!(
                "Connected as {member}. Undo: the hub {}.",
                if connect::forget(&env, &dir) {
                    "forgot it"
                } else {
                    "was not asked"
                }
            );
            ExitCode::SUCCESS
        }
        Ok(member) => {
            println!(
                "Connected as {member}. That's me: {:?}",
                connect::confirm(&dir, &member, "")
            );
            ExitCode::SUCCESS
        }
        Err(Failure::Retry(t) | Failure::Final(t)) => fail(&t),
        Err(Failure::Cancelled) => fail("Cancelled."),
    }
}

fn fail(text: &str) -> ExitCode {
    eprintln!("{text}");
    ExitCode::FAILURE
}
