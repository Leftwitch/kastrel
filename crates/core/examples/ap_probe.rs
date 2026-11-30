//! Developer tool: look at an Archipelago room from the command line.
//!
//! `cargo run -p kastrel-core --example ap_probe -- <host> <port> [slot] [password] [--watch]`
//!
//! Without a slot it prints the room's games; with one it logs in as a viewer and lists the
//! players. `--watch` keeps the connection open and prints the log as it arrives.
use kastrel_core::archipelago::client::{probe, Session, Status, Target};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let watch = args.iter().position(|a| a == "--watch").map(|i| args.remove(i)).is_some();
    if args.len() < 2 {
        eprintln!("usage: ap_probe <host> <port> [slot] [password] [--watch]");
        std::process::exit(2);
    }
    let target = Target {
        host: args[0].clone(),
        port: args[1].parse().expect("port"),
        slot: args.get(2).cloned().unwrap_or_default(),
        password: args.get(3).cloned().unwrap_or_default(),
    };
    match probe(&target) {
        Ok(p) => {
            println!("password required: {}", p.password_required);
            println!("compressed connection: {}", p.compressed);
            println!("games: {}", p.games.join(", "));
            for pl in &p.players {
                println!("  slot {:>3}  {:<24} {}", pl.slot, pl.name, pl.game);
            }
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    if !watch || target.slot.is_empty() {
        return;
    }
    let dir = std::env::temp_dir().join("kastrel-ap-probe");
    let session = Session::start(target, dir);
    let s = session.feed();
    let (mut seen, mut rev) = (0usize, 0u64);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if s.revision() == rev {
            continue;
        }
        rev = s.revision();
        let st = s.state();
        if let Status::Failed(e) = &st.status {
            eprintln!("{e}");
            return;
        }
        if seen == 0 && st.status == Status::Connected {
            println!("connected as slot {}: {} items, {}/{} checks, {} hints", st.slot, st.items.len(), st.checked, st.locations, st.hints.len());
        }
        for l in st.log.iter().skip(seen) {
            println!("[{}] {}", l.time.format("%H:%M:%S"), l.text());
        }
        seen = st.log.len();
    }
}
