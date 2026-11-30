//! The local proxy between the game and the Archipelago server.
//!
//! The game's Archipelago mod is pointed at `127.0.0.1:<port>` instead of the real server.
//! For every connection from the game, the proxy opens one to the real server and passes
//! everything through, with two changes: the slot name and password of the game's login are
//! replaced by the profile's (so what is typed in the game does not matter), and Kastrel reads
//! along to feed the companion window. That way a slot has a single connection: the game's.
//!
//! The proxy only listens on this computer and only while Kastrel runs.
use super::client::{cmd, fetch_packages, net_err, parse_packets, refused, Cmd, Feed, Shared, Status, Target, Tracker};
use super::ws;
use crate::Result;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::Message;

const POLL: Duration = Duration::from_millis(25);
const MAX_MESSAGE: usize = 256 << 20;
/// Marks the data storage request Kastrel adds, so its answer is not passed on to the game.
const MARK: &str = "kastrel";

pub struct Proxy {
    feed: Feed,
    /// Where the game has to connect: `127.0.0.1:<port>`.
    pub port: u16,
    pub target: Target,
    games: Arc<AtomicUsize>,
}

struct Ctx {
    target: Target,
    cache_dir: PathBuf,
    shared: Arc<Shared>,
    say: Mutex<Receiver<Cmd>>,
    games: Arc<AtomicUsize>,
}

/// A port on this computer that is free right now.
pub fn free_port() -> Result<u16> {
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| net_err("No free local port", e))?;
    Ok(l.local_addr().map_err(|e| net_err("No free local port", e))?.port())
}

impl Proxy {
    /// Listen on `port` (the profile's fixed port, so saves and configs that remember the
    /// address keep working).
    pub fn start(target: Target, port: u16, cache_dir: PathBuf) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|e| net_err(&format!("The local port {port} cannot be used"), e))?;
        let port = listener.local_addr().map_err(|e| net_err("Local port", e))?.port();
        listener.set_nonblocking(true).map_err(|e| net_err("Local port", e))?;
        let shared = Shared::new(Status::Waiting);
        let (say, rx) = channel();
        let games = Arc::new(AtomicUsize::new(0));
        let ctx = Arc::new(Ctx { target: target.clone(), cache_dir, shared: shared.clone(), say: Mutex::new(rx), games: games.clone() });
        std::thread::Builder::new()
            .name("kastrel-ap-proxy".into())
            .spawn(move || {
                while !ctx.shared.stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let ctx = ctx.clone();
                            let _ = std::thread::Builder::new().name("kastrel-ap-relay".into()).spawn(move || {
                                ctx.games.fetch_add(1, Ordering::Relaxed);
                                relay(stream, &ctx);
                                // a later connection may already have taken over the display
                                if ctx.games.fetch_sub(1, Ordering::Relaxed) == 1 {
                                    ctx.shared.update(|s| {
                                        if !matches!(s.status, Status::Failed(_)) {
                                            s.status = Status::Waiting;
                                        }
                                    });
                                }
                            });
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(80)),
                    }
                }
            })
            .map_err(|e| net_err("Local proxy", e))?;
        Ok(Self { feed: Feed { shared, cmd: say }, port, target, games })
    }

    pub fn feed(&self) -> Feed {
        self.feed.clone()
    }

    /// The game is connected through the proxy right now.
    pub fn game_connected(&self) -> bool {
        self.games.load(Ordering::Relaxed) > 0
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.feed.shared.stop.store(true, Ordering::Relaxed);
    }
}

fn is_timeout(e: &tungstenite::Error) -> bool {
    matches!(e, tungstenite::Error::Io(io) if matches!(io.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut))
}

/// One connection of the game, until either side ends it.
fn relay(tcp: TcpStream, ctx: &Ctx) {
    // sockets accepted from a non-blocking listener can inherit that mode
    let _ = tcp.set_nonblocking(false);
    let _ = tcp.set_nodelay(true);
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(10)));
    let cfg = WebSocketConfig::default().max_message_size(Some(MAX_MESSAGE)).max_frame_size(Some(MAX_MESSAGE));
    // a client that tries TLS first fails here and comes back in plain text
    let Ok(mut game) = tungstenite::accept_with_config(tcp, Some(cfg)) else { return };
    // on the socket itself: on Windows a timeout belongs to the handle it was set on
    let _ = game.get_ref().set_read_timeout(Some(POLL));

    ctx.shared.update(|s| s.status = Status::Connecting);
    let mut server = match ws::Client::connect(&ctx.target.host, ctx.target.port) {
        Ok(s) => s,
        Err(e) => {
            ctx.shared.update(|s| s.status = Status::Reconnecting(e.message.clone()));
            let _ = game.close(None);
            return;
        }
    };
    server.set_poll(POLL);
    let mut tracker = Tracker::new(ctx.shared.clone(), ctx.cache_dir.clone());
    // data storage keys the game itself subscribed to
    let mut game_keys: HashSet<String> = HashSet::new();

    let problem: Option<String> = 'run: loop {
        if ctx.shared.stop.load(Ordering::Relaxed) {
            break None;
        }
        // game -> server
        match game.read() {
            Ok(Message::Text(text)) => {
                let out = match parse_packets(text.as_str()) {
                    Ok(mut packets) => {
                        for p in &mut packets {
                            match cmd(p) {
                                // whatever the game was told: the profile decides who logs in
                                "Connect" => {
                                    p["name"] = json!(ctx.target.slot);
                                    p["password"] = json!(ctx.target.password);
                                }
                                "SetNotify" => {
                                    if let Some(keys) = p.get("keys").and_then(|k| k.as_array()) {
                                        game_keys.extend(keys.iter().filter_map(|k| k.as_str().map(String::from)));
                                    }
                                }
                                _ => {}
                            }
                        }
                        Value::Array(packets).to_string()
                    }
                    Err(_) => text.as_str().to_string(),
                };
                if let Err(e) = server.send(&out) {
                    break Some(e.message);
                }
            }
            Ok(Message::Close(_)) => break None,
            Ok(_) => {}
            Err(e) if is_timeout(&e) => {}
            Err(_) => break None,
        }
        // server -> game
        match server.read() {
            Ok(Some(text)) => {
                let Ok(packets) = parse_packets(&text) else {
                    if game.send(Message::text(text)).is_err() {
                        break None;
                    }
                    continue;
                };
                let mut keep = Vec::with_capacity(packets.len());
                let mut dropped = false;
                for p in packets {
                    let mut pass = true;
                    match cmd(&p) {
                        "RoomInfo" => {
                            let missing = tracker.room_info(&p);
                            if !missing.is_empty() {
                                // over a connection of its own: the game asks for its tables itself
                                if let Ok(dp) = fetch_packages(&ctx.target.host, ctx.target.port, &missing) {
                                    tracker.data_package(&dp);
                                }
                            }
                        }
                        "Connected" => {
                            let keys = tracker.connected(&p);
                            let ask = json!([{"cmd": "Get", "keys": keys, MARK: 1}, {"cmd": "SetNotify", "keys": keys}]);
                            if let Err(e) = server.send(&ask.to_string()) {
                                break 'run Some(e.message);
                            }
                        }
                        "ConnectionRefused" => {
                            let e = refused(&p, &ctx.target.slot);
                            ctx.shared.update(|s| s.status = Status::Failed(e));
                        }
                        "Retrieved" if p.get(MARK).is_some() => {
                            tracker.packet(&p);
                            pass = false;
                        }
                        "SetReply" => {
                            tracker.packet(&p);
                            let key = p.get("key").and_then(|k| k.as_str()).unwrap_or("");
                            pass = !tracker.owns_key(key) || game_keys.contains(key);
                        }
                        _ => tracker.packet(&p),
                    }
                    if pass {
                        keep.push(p);
                    } else {
                        dropped = true;
                    }
                }
                // untouched messages go on exactly as they came
                let out = if !dropped {
                    Some(text)
                } else if keep.is_empty() {
                    None
                } else {
                    Some(Value::Array(keep).to_string())
                };
                if let Some(out) = out {
                    if game.send(Message::text(out)).is_err() {
                        break None;
                    }
                }
            }
            Ok(None) => {}
            Err(e) => break Some(e.message),
        }
        // the companion's chat line
        if let Ok(rx) = ctx.say.try_lock() {
            while let Ok(Cmd::Say(text)) = rx.try_recv() {
                if let Err(e) = server.send(&json!([{"cmd": "Say", "text": text}]).to_string()) {
                    break 'run Some(e.message);
                }
            }
        }
    };
    server.close();
    let _ = game.close(None);
    let _ = game.flush();
    if let Some(p) = problem {
        log::warn!("Archipelago proxy: connection to the server ended: {p}");
    }
}

#[cfg(test)]
mod tests {
    use super::super::client::tests::{fake_server, item_send, wait_until};
    use super::*;

    /// Stands in for the game's Archipelago mod.
    fn game_client(port: u16) -> tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>> {
        let (ws, _) = tungstenite::connect(format!("ws://127.0.0.1:{port}")).unwrap();
        if let tungstenite::stream::MaybeTlsStream::Plain(s) = ws.get_ref() {
            s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        }
        ws
    }

    fn next(ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>) -> Vec<Value> {
        loop {
            if let Message::Text(t) = ws.read().unwrap() {
                return serde_json::from_str(t.as_str()).unwrap();
            }
        }
    }

    #[test]
    fn game_plays_through_the_proxy_with_the_profiles_login() {
        let (server_port, logins) = fake_server(item_send());
        let tmp = tempfile::tempdir().unwrap();
        let target = Target { host: "127.0.0.1".into(), port: server_port, slot: "Justin".into(), password: "pw".into() };
        let proxy = Proxy::start(target, 0, tmp.path().to_path_buf()).unwrap();
        let feed = proxy.feed();
        assert_eq!(feed.state().status, Status::Waiting);
        assert!(!proxy.game_connected());

        let mut game = game_client(proxy.port);
        assert_eq!(next(&mut game)[0]["cmd"], "RoomInfo");
        // the game logs in with whatever it has; slot and password come from the profile
        game.send(Message::text(json!([{"cmd": "Connect", "name": "typed in the game", "password": "", "game": "Lethal Company", "uuid": "u", "version": {"major": 0, "minor": 6, "build": 0, "class": "Version"}, "items_handling": 7, "tags": [], "slot_data": true}]).to_string())).unwrap();
        let first = next(&mut game);
        assert_eq!(first[0]["cmd"], "Connected");
        assert_eq!(first.iter().map(|p| p["cmd"].as_str().unwrap()).collect::<Vec<_>>(), vec!["Connected", "ReceivedItems", "PrintJSON", "RoomUpdate"]);
        assert_eq!(logins.lock().unwrap().last().unwrap(), &("Justin".to_string(), "pw".to_string(), "Lethal Company".to_string()));
        assert!(proxy.game_connected());

        // Kastrel read along, including what it asked the server for itself
        let st = wait_until(&feed, "companion data", |st| st.status == Status::Connected && !st.hints.is_empty() && st.checked == 2 && st.players.iter().any(|p| p.status == 30));
        assert_eq!(st.items.len(), 1);
        assert_eq!(st.log[0].text(), "Mag sent Shovel to Justin (Shop Item 1)");
        assert_eq!(st.hints[0].item, "Shovel");

        // the answers to Kastrel's own request stay with Kastrel; the game's own traffic passes
        game.send(Message::text(json!([{"cmd": "Say", "text": "hello"}]).to_string())).unwrap();
        let echo = next(&mut game);
        assert_eq!((echo.len(), echo[0]["cmd"].as_str(), echo[0]["message"].as_str()), (1, Some("PrintJSON"), Some("hello")));
        game.send(Message::text(json!([{"cmd": "Get", "keys": ["_read_hints_0_1"]}]).to_string())).unwrap();
        let own = next(&mut game);
        assert_eq!(own[0]["cmd"], "Retrieved", "the game's own request is answered: {own:?}");
        assert!(own[0].get(MARK).is_none());

        // chat typed in the companion window goes out over the game's connection
        feed.say("from the companion");
        let relayed = next(&mut game);
        assert_eq!(relayed[0]["message"], "from the companion");

        // the game leaves: the proxy waits for the next one
        game.close(None).unwrap();
        drop(game);
        wait_until(&feed, "waiting again", |st| st.status == Status::Waiting);
        assert!(!proxy.game_connected());
        // and a second start works on the same proxy
        let mut again = game_client(proxy.port);
        assert_eq!(next(&mut again)[0]["cmd"], "RoomInfo");
    }

    #[test]
    fn refused_login_reaches_game_and_companion() {
        let (server_port, _) = fake_server(vec![]);
        let tmp = tempfile::tempdir().unwrap();
        let target = Target { host: "127.0.0.1".into(), port: server_port, slot: "Justin".into(), password: "wrong".into() };
        let proxy = Proxy::start(target, 0, tmp.path().to_path_buf()).unwrap();
        let mut game = game_client(proxy.port);
        next(&mut game);
        game.send(Message::text(json!([{"cmd": "Connect", "name": "x", "password": "pw", "game": "Lethal Company", "tags": []}]).to_string())).unwrap();
        assert_eq!(next(&mut game)[0]["cmd"], "ConnectionRefused");
        let st = wait_until(&proxy.feed(), "failure", |st| matches!(st.status, Status::Failed(_)));
        assert!(matches!(st.status, Status::Failed(e) if e.title == "Wrong password"));
    }

    #[test]
    fn fixed_port_is_kept_and_a_taken_one_is_reported() {
        let port = free_port().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let target = Target { host: "127.0.0.1".into(), port: 1, slot: "a".into(), password: String::new() };
        let p = Proxy::start(target.clone(), port, tmp.path().to_path_buf()).unwrap();
        assert_eq!(p.port, port);
        assert!(Proxy::start(target, port, tmp.path().to_path_buf()).is_err());
    }
}
