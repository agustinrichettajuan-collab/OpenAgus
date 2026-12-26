//! The files the editors make go with the map: through a real host over the loopback.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use openmapper_collab::{files, Client, Event, File, FileStore, Host, HostConfig, MapInfo, Msg, Part, State};

#[derive(Default)]
struct Folder(Mutex<BTreeMap<String, Vec<u8>>>);

impl FileStore for Folder {
    fn bundle(&self, path: &str) -> Vec<String> {
        let dir = files::key(path).rsplit_once('\\').map(|d| d.0.to_string()).unwrap_or_default();
        self.0.lock().unwrap().keys().filter(|k| files::key(k).starts_with(&dir)).cloned().collect()
    }
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap().iter().find(|(k, _)| files::key(k) == files::key(path)).map(|(_, v)| v.clone())
    }
    fn write(&self, path: &str, data: &[u8]) -> bool {
        self.0.lock().unwrap().insert(path.into(), data.to_vec());
        true
    }
}

fn next(c: &Client) -> Msg {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        for e in c.poll() {
            match e {
                Event::Msg(Msg::Peers(_)) => {}
                Event::Msg(m) => return m,
                Event::Closed(why) => panic!("closed: {why}"),
            }
        }
        assert!(Instant::now() < until, "nothing came");
        std::thread::sleep(Duration::from_millis(5));
    }
}

const ROAD: &str = "Splines\\openMapper\\Calle.sli";
const PIC: &str = "Splines\\openMapper\\texture\\a.dds";

fn session(folder: Arc<Folder>) -> (Host, Client, Client) {
    let cfg = HostConfig { bind: "127.0.0.1:0".parse().unwrap(), password: "p".into(), work: 10, map: MapInfo { folder: "M".into(), name: "M".into(), geo: String::new() }, files: Some(folder), ..Default::default() };
    let h = Host::start(cfg, vec![State { part: Part::Global, version: 0, data: Some(b"g".to_vec()) }]).unwrap();
    let join = |n: &str| Client::connect(&h.addr().to_string(), n, "p", true).unwrap().0;
    let (a, b) = (join("Ana"), join("Bruno"));
    (h, a, b)
}

#[test]
fn a_guest_gets_what_a_road_needs() {
    let f = Arc::new(Folder::default());
    f.write(ROAD, b"road");
    f.write(PIC, &vec![7u8; 300_000]);
    let (_h, a, _b) = session(f);
    a.send(Msg::WantBundles(vec![ROAD.into(), "..\\x.sli".into()]));
    let Msg::FileList { files: list, .. } = next(&a) else { panic!() };
    assert_eq!(list.len(), 2);
    a.send(Msg::WantFiles(list.iter().map(|l| l.0.clone()).chain(["Splines\\openMapper\\none.sli".to_string()]).collect()));
    let Msg::Files(got) = next(&a) else { panic!() };
    assert_eq!(got.len(), 3);
    for (p, h) in &list {
        let g = got.iter().find(|g| g.path == *p).unwrap();
        assert!(g.hash == *h && files::hash(g.data.as_ref().unwrap()) == *h);
    }
    assert!(got[2].data.is_none(), "one that is not there is said to be so");
}

#[test]
fn many_files_come_a_message_at_a_time() {
    let f = Arc::new(Folder::default());
    let names: Vec<String> = (0..9).map(|i| format!("Sceneryobjects\\openMapper\\B\\texture\\{i}.dds")).collect();
    for n in &names {
        f.write(n, &vec![n.len() as u8; 300 << 10]);
    }
    let (_h, a, _b) = session(f);
    let mut left = names.clone();
    let mut messages = 0;
    while !left.is_empty() {
        a.send(Msg::WantFiles(left.clone()));
        let Msg::Files(got) = next(&a) else { panic!() };
        assert!(!got.is_empty());
        left.retain(|l| !got.iter().any(|g| g.path == *l));
        messages += 1;
    }
    assert_eq!(messages, 3);
}

#[test]
fn a_guests_file_reaches_the_host_and_the_others_are_told() {
    let f = Arc::new(Folder::default());
    f.write(ROAD, b"the host's");
    let (_h, a, b) = session(f.clone());
    let file = |path: &str, base: Option<u64>, d: &[u8]| File { path: path.into(), hash: files::hash(d), base, data: Some(d.to_vec()) };
    a.send(Msg::Files(vec![file(PIC, None, b"new"), file("Splines\\Generic\\a.sli", None, b"no"), file("Splines\\openMapper\\..\\..\\a.txt", None, b"no")]));
    assert_eq!(next(&b), Msg::FilesChanged(vec![(PIC.into(), files::hash(b"new"))]));
    assert_eq!(f.0.lock().unwrap().len(), 2, "nothing outside its folders");
    // another road of the same name: the host's stays, and the guest gets it
    a.send(Msg::Files(vec![file(ROAD, None, b"the guest's")]));
    let Msg::Files(back) = next(&a) else { panic!() };
    assert_eq!(back[0].data.as_deref(), Some(b"the host's".as_slice()));
    // changed by who knew it: taken
    a.send(Msg::Files(vec![file(ROAD, Some(files::hash(b"the host's")), b"changed")]));
    assert_eq!(next(&b), Msg::FilesChanged(vec![(ROAD.into(), files::hash(b"changed"))]));
    assert_eq!(f.read(ROAD).unwrap(), b"changed");
}
