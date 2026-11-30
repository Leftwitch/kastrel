//! Developer tool: run Kastrel's Archipelago proxy on its own.
//!
//! `cargo run -p kastrel-core --example ap_proxy -- <host> <port> <slot> [password] [local port]`
//!
//! Point a game (or `ap_probe`) at `127.0.0.1:<local port>`; slot and password given there do
//! not matter. Prints what Kastrel reads along.
use kastrel_core::archipelago::client::{Status, Target};
use kastrel_core::archipelago::proxy::Proxy;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("usage: ap_proxy <host> <port> <slot> [password] [local port]");
        std::process::exit(2);
    }
    let target = Target { host: args[0].clone(), port: args[1].parse().expect("port"), slot: args[2].clone(), password: args.get(3).cloned().unwrap_or_default() };
    let local: u16 = args.get(4).and_then(|p| p.parse().ok()).unwrap_or(0);
    let proxy = match Proxy::start(target, local, std::env::temp_dir().join("kastrel-ap-probe")) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    println!("proxy listening on 127.0.0.1:{}", proxy.port);
    let feed = proxy.feed();
    let (mut seen, mut rev, mut last) = (0usize, 0u64, None);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if feed.revision() == rev {
            continue;
        }
        rev = feed.revision();
        let st = feed.state();
        if last.as_ref() != Some(&st.status) {
            match &st.status {
                Status::Connected => println!("game connected as slot {}: {} items, {}/{} checks, {} hints", st.slot, st.items.len(), st.checked, st.locations, st.hints.len()),
                other => println!("status: {other:?}"),
            }
            last = Some(st.status.clone());
            seen = seen.min(st.log.len());
        }
        for l in st.log.iter().skip(seen) {
            println!("[{}] {}", l.time.format("%H:%M:%S"), l.text());
        }
        seen = st.log.len();
    }
}
