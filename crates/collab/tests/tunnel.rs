//! Joining through the gateway a tunnel carries, with openOMSI's own forwarding on the peer's
//! side (the tunnel itself is left out: it only carries the WebSocket).

use std::time::{Duration, Instant};

use openmapper_collab::gateway::{self, Gateway};
use openmapper_collab::{Client, Event, Host, HostConfig, MapInfo, Msg, Part, State};

#[test]
fn a_peer_joins_and_edits_through_the_gateway() {
    let cfg = HostConfig { bind: "127.0.0.1:0".parse().unwrap(), password: "a long password".into(), work: 10, map: MapInfo { folder: "Testmap".into(), name: "Test".into(), geo: String::new() }, next_id: 1, max_peers: 8, ..Default::default() };
    // (a tile big enough to need many WebSocket messages)
    let tile: Vec<u8> = (0..3_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let h = Host::start(cfg, vec![State { part: Part::Tile(0, 0), version: 0, data: Some(tile.clone()) }]).unwrap();
    let gw = Gateway::start(h.addr()).unwrap();
    let url = format!("ws://{}{}", gw.addr(), gateway::PATH);
    let local = omsi_net::ws::tcp_forward(&url).unwrap();
    let (far, w) = Client::connect(&local.to_string(), "Far away", "a long password", true).unwrap();
    assert_eq!(w.states[0].data.as_deref(), Some(&tile[..]));
    let (near, _) = Client::connect(&h.addr().to_string(), "Near", "a long password", true).unwrap();
    far.send(Msg::Edit { seq: 1, base: vec![(Part::Tile(0, 0), 1)], states: vec![State { part: Part::Tile(0, 0), version: 0, data: Some(b"edited far away".to_vec()) }] });
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let got = near.poll().into_iter().any(|e| matches!(e, Event::Msg(Msg::Applied { states, .. }) if states[0].data.as_deref() == Some(&b"edited far away"[..])));
        if got {
            break;
        }
        assert!(Instant::now() < until, "the edit never came");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_gateway_opens_its_path_only() {
    let gw = Gateway::start("127.0.0.1:9".parse().unwrap()).unwrap();
    let r = tungstenite::connect(format!("ws://{}/somewhere", gw.addr()));
    assert!(r.is_err());
}

struct One(std::sync::Mutex<Vec<u8>>);

impl openmapper_collab::FileStore for One {
    fn bundle(&self, path: &str) -> Vec<String> {
        vec![path.into()]
    }
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        Some(self.0.lock().unwrap().clone())
    }
    fn write(&self, _: &str, data: &[u8]) -> bool {
        *self.0.lock().unwrap() = data.to_vec();
        true
    }
}

/// The largest file that is passed on goes both ways through the gateway.
#[test]
fn files_go_through_the_gateway() {
    use openmapper_collab::files;
    let noise = |k: u32| -> Vec<u8> { (0..files::LARGEST as u32).map(|i| (i.wrapping_mul(2_654_435_761).wrapping_add(k) >> 13) as u8).collect() };
    let store = std::sync::Arc::new(One(std::sync::Mutex::new(noise(1))));
    let cfg = HostConfig { bind: "127.0.0.1:0".parse().unwrap(), password: "a long password".into(), work: 10, files: Some(store.clone()), ..Default::default() };
    let h = Host::start(cfg, vec![State { part: Part::Global, version: 0, data: Some(b"g".to_vec()) }]).unwrap();
    let gw = Gateway::start(h.addr()).unwrap();
    let local = omsi_net::ws::tcp_forward(&format!("ws://{}{}", gw.addr(), gateway::PATH)).unwrap();
    let (far, _) = Client::connect(&local.to_string(), "Far away", "a long password", true).unwrap();
    let path = "Splines\\openMapper\\texture\\a.dds".to_string();
    far.send(Msg::WantFiles(vec![path.clone()]));
    let until = Instant::now() + Duration::from_secs(30);
    'got: loop {
        for e in far.poll() {
            match e {
                Event::Msg(Msg::Files(f)) => {
                    assert!(f[0].data.as_ref() == Some(&noise(1)));
                    break 'got;
                }
                Event::Closed(why) => panic!("{why}"),
                _ => {}
            }
        }
        assert!(Instant::now() < until, "the file never came");
        std::thread::sleep(Duration::from_millis(5));
    }
    let new = noise(2);
    let file = openmapper_collab::File { path, hash: files::hash(&new), base: Some(files::hash(&noise(1))), data: Some(new.clone()) };
    assert!(far.offer(Msg::Files(vec![file.clone()])).is_ok());
    // (a second waits until the first has gone: what is edited is not kept behind both)
    assert!(far.offer(Msg::Files(vec![file])).is_err());
    while *store.0.lock().unwrap() != new {
        assert!(Instant::now() < until, "the file never arrived");
        std::thread::sleep(Duration::from_millis(20));
    }
}
