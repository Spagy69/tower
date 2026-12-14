//! The service end to end, without hardware: the simulated dongle under the real bridge and the
//! embedded broker, the service's link reading the MQTT tree, RPCs through `gateway/cmd`. Each
//! test has a data folder of its own and a broker port of its own.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;
use tower_hub::settings::GatewayMode;
use tower_hub::simulate::Pace;
use tower_hub::state::{EventSample, GatewayState, LinkState};
use tower_hub::{
    Observer, Paths, RpcError, Service, ServiceConfig, ServiceState, Settings, Silent, StartError,
};
use tower_protocol::props;

/// A port nothing listens on right now.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .expect("a free port")
}

/// A data folder with settings written beforehand.
fn folder(edit: impl FnOnce(&mut Settings)) -> (tempfile::TempDir, Paths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::at(dir.path());
    let mut settings = Settings::default();
    settings.broker.bind = format!("127.0.0.1:{}", free_port());
    edit(&mut settings);
    settings.save(&paths.settings()).unwrap();
    (dir, paths)
}

fn start(paths: &Paths, simulated: bool, observer: Arc<dyn Observer>) -> Result<Service, StartError> {
    Service::start(ServiceConfig {
        paths: paths.clone(),
        simulated: simulated.then_some(Pace::FAST),
        program: "tower-hub-test".into(),
        version: "0".into(),
        observer,
    })
}

/// Wait up to `secs` for `done` to hold of the service's state.
fn wait_for(service: &Service, secs: u64, what: &str, done: impl Fn(&ServiceState) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while !done(service.state()) {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {what}; the state: {:#?}",
            service.state().snapshot()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Remembers the events it hears.
#[derive(Default)]
struct Events(Mutex<Vec<EventSample>>);

impl Observer for Events {
    fn node_event(&self, _state: &ServiceState, event: &EventSample) {
        self.0.lock().unwrap().push(event.clone());
    }
}

#[test]
fn a_simulated_network_shows_up_and_answers() {
    let (_dir, paths) = folder(|_| {});
    let events = Arc::new(Events::default());
    let service = start(&paths, true, events.clone()).unwrap();

    wait_for(&service, 10, "the gateway to run", |s| {
        matches!(s.gateway(), GatewayState::Running { .. })
    });
    wait_for(&service, 10, "the link", |s| {
        matches!(s.link(), LinkState::Connected { .. })
    });
    // The retained topics follow the connect.
    wait_for(&service, 10, "the gateway online", |s| {
        s.snapshot().status.is_some_and(|st| st.state == "online")
    });
    let status = service.state().snapshot().status.unwrap();
    assert_eq!(status.serial_port, tower_hub::simulate::PORT);

    // Every node introduces itself: the bridge learns its kind, names it and publishes its states.
    let all_kinds: BTreeSet<&str> = props::KINDS.iter().map(|k| k.name).collect();
    wait_for(&service, 15, "a named node of every kind with its states", |s| {
        let nodes = s.nodes();
        let kinds: BTreeSet<&str> = nodes.iter().map(|n| n.node.kind.as_str()).collect();
        kinds == all_kinds && nodes.iter().all(|n| !n.node.unnamed && !n.states.is_empty())
    });

    // A button or motion node reports an event now and then.
    wait_for(&service, 20, "an event", |_| !events.0.lock().unwrap().is_empty());

    // RPCs through gateway/cmd.
    let listed = service
        .rpc("node_list", json!({}), Duration::from_secs(5))
        .unwrap();
    assert_eq!(
        listed.as_array().map(Vec::len),
        Some(props::KINDS.len()),
        "{listed}"
    );
    match service.rpc("frobnicate", json!({}), Duration::from_secs(5)) {
        Err(RpcError::Failed(error)) => assert_eq!(error, "unknown op \"frobnicate\""),
        other => panic!("an unknown op is the gateway's error: {other:?}"),
    }

    // Pairing over the air: the window's answer is delayed until a node joins.
    let joined = service
        .rpc("node_add_ota", json!({"window": 10}), Duration::from_secs(15))
        .unwrap();
    assert!(joined["joined"].is_string(), "{joined}");
    assert_eq!(joined["sas"].as_str().map(str::len), Some(6), "{joined}");
    wait_for(&service, 10, "the joined node in the registry", |s| {
        s.nodes().len() == props::KINDS.len() + 1
    });

    assert!(service.shutdown(Duration::from_secs(5)));
}

#[test]
fn a_second_service_on_the_folder_is_refused() {
    // Remote mode at a closed port: no gateway, no broker; the lock is what is tested.
    let port = free_port();
    let (_dir, paths) = folder(|s| {
        s.gateway.mode = GatewayMode::Remote;
        s.remote.host = "127.0.0.1".into();
        s.remote.port = port;
    });
    let first = start(&paths, false, Arc::new(Silent)).unwrap();
    match start(&paths, false, Arc::new(Silent)) {
        Err(StartError::AlreadyRunning(holder)) => {
            assert_eq!(holder.program.as_deref(), Some("tower-hub-test"));
            assert_eq!(holder.pid, Some(std::process::id()));
        }
        other => panic!("the folder is in use: {:?}", other.err()),
    }
    assert!(first.shutdown(Duration::from_secs(5)));
    // Released with the first one.
    drop(first);
    let again = start(&paths, false, Arc::new(Silent)).unwrap();
    assert!(again.shutdown(Duration::from_secs(5)));
}

#[test]
fn remote_mode_without_a_broker_says_so() {
    let port = free_port();
    let (_dir, paths) = folder(|s| {
        s.gateway.mode = GatewayMode::Remote;
        s.remote.host = "127.0.0.1".into();
        s.remote.port = port;
    });
    let service = start(&paths, false, Arc::new(Silent)).unwrap();
    wait_for(&service, 10, "the link's connect error", |s| {
        matches!(s.link(), LinkState::Connecting { error: Some(_), .. })
    });
    assert_eq!(service.state().gateway(), GatewayState::Off);
    // Nothing is sent while the link is down: the answer is at once.
    let asked = Instant::now();
    assert_eq!(
        service.rpc("node_list", json!({}), Duration::from_secs(5)),
        Err(RpcError::LinkDown)
    );
    assert!(asked.elapsed() < Duration::from_secs(1));
    assert!(service.shutdown(Duration::from_secs(5)));
}

#[test]
fn settings_are_saved_and_say_when_they_apply() {
    let port = free_port();
    let (_dir, paths) = folder(|s| {
        s.gateway.mode = GatewayMode::Remote;
        s.remote.host = "127.0.0.1".into();
        s.remote.port = port;
    });
    let service = start(&paths, false, Arc::new(Silent)).unwrap();
    let mut settings = (*service.state().settings()).clone();

    settings.retention_days = 30;
    assert_eq!(
        service.save_settings(settings.clone()),
        Ok(tower_hub::Applied::Now)
    );
    assert_eq!(Settings::load(&paths.settings()).settings.retention_days, 30);

    settings.gateway.mode = GatewayMode::Local;
    assert_eq!(
        service.save_settings(settings.clone()),
        Ok(tower_hub::Applied::AtNextStart)
    );

    settings.prefix = "bad#prefix/".into();
    assert!(service.save_settings(settings).is_err());
    assert_eq!(
        service.state().settings().prefix,
        "tower/",
        "a refused change is not taken on"
    );
    assert!(service.shutdown(Duration::from_secs(5)));
}
