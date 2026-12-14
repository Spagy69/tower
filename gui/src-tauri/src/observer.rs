//! The service's Observer calls as webview events (docs/gui/design.md, *Events*). The payloads
//! are the hub's own serde types, so the front end's `lib/types.ts` mirrors `tower_hub::state`.

use std::collections::VecDeque;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter};
use tower_hub::payload::{self, Pairing, ShellRsp};
use tower_hub::state::{
    BrokerState, EventSample, GatewayState, LinkState, NodeState, ServiceState, StateSample,
};
use tower_hub::{Observer, Settings};

/// The gateway log lines kept for the Nodes page's "Gateway log".
const LOG_LINES: usize = 200;

pub struct AppObserver {
    app: AppHandle,
    log: Mutex<VecDeque<String>>,
}

impl AppObserver {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            log: Mutex::new(VecDeque::with_capacity(LOG_LINES)),
        }
    }

    /// The last `limit` lines the dongle logged, oldest first.
    pub fn gateway_log(&self, limit: usize) -> Vec<String> {
        let log = self.log.lock().unwrap_or_else(|e| e.into_inner());
        log.iter()
            .skip(log.len().saturating_sub(limit))
            .cloned()
            .collect()
    }

    fn emit<T: serde::Serialize + Clone>(&self, event: &str, payload: T) {
        if let Err(e) = self.app.emit(event, payload) {
            tracing::debug!("emitting {event}: {e}");
        }
    }
}

/// The gateway's retained status and statistics, sent together on every refresh.
#[derive(Clone, serde::Serialize)]
struct Status {
    status: Option<payload::Status>,
    stats: Option<payload::Stats>,
}

impl Observer for AppObserver {
    fn refresh(&self, state: &ServiceState) {
        let s = state.snapshot();
        self.emit(
            "gateway-status",
            Status {
                status: s.status,
                stats: s.stats,
            },
        );
    }

    fn gateway(&self, _: &ServiceState, gateway: &GatewayState) {
        self.emit("gateway-state", gateway);
    }

    fn link(&self, _: &ServiceState, link: &LinkState) {
        self.emit("link-state", link);
    }

    fn broker(&self, _: &ServiceState, broker: &BrokerState) {
        self.emit("broker-state", broker);
    }

    fn registry(&self, _: &ServiceState, nodes: &[NodeState]) {
        self.emit("nodes", nodes);
    }

    fn node_state(&self, _: &ServiceState, sample: &StateSample) {
        self.emit("node-state", sample);
    }

    fn node_event(&self, _: &ServiceState, event: &EventSample) {
        self.emit("node-event", event);
    }

    fn pairing(&self, _: &ServiceState, pairing: &Pairing) {
        self.emit("pairing", pairing);
    }

    fn shell(&self, _: &ServiceState, node: u32, rsp: &ShellRsp) {
        #[derive(Clone, serde::Serialize)]
        struct Shell<'a> {
            addr: u32,
            #[serde(flatten)]
            rsp: &'a ShellRsp,
        }
        self.emit("shell-response", Shell { addr: node, rsp });
    }

    fn gateway_log(&self, _: &ServiceState, line: &str) {
        {
            let mut log = self.log.lock().unwrap_or_else(|e| e.into_inner());
            if log.len() == LOG_LINES {
                log.pop_front();
            }
            log.push_back(line.to_string());
        }
        self.emit("gateway-log", line);
    }

    fn settings_changed(&self, _: &ServiceState, _old: &Settings, new: &Settings) {
        self.emit("settings-changed", new);
    }
}
