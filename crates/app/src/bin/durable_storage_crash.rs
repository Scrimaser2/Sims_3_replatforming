#![forbid(unsafe_code)]

use replatform_persistence::{snapshot, DurableSaveStore};
use replatform_simulation::{demo_world, SimulationContext, SimulationSeed};
use std::env;
use std::path::PathBuf;

fn usage() -> ! {
    eprintln!("usage: replatform-durable-storage-crash <baseline|commit> <root> <slot>");
    std::process::exit(2);
}

fn main() {
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| usage());
    let root = PathBuf::from(args.next().unwrap_or_else(|| usage()));
    let slot = args.next().unwrap_or_else(|| usage());
    if args.next().is_some() || !matches!(mode.as_str(), "baseline" | "commit") {
        usage();
    }

    let store = DurableSaveStore::new(root).expect("crash harness storage root should initialize");
    let world = demo_world();
    let context = SimulationContext::new(SimulationSeed(42));
    store
        .save(&slot, snapshot(&world, &context, None, None))
        .expect("crash harness save should complete");

    if mode == "baseline" {
        println!("baseline committed");
    } else {
        println!("commit completed");
    }
}
