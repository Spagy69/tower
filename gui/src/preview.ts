// Development preview: runs the app in a plain browser with a mocked backend (no Tauri, no
// hardware). `npm run dev`, then open http://localhost:1420/preview.html. The UI smoke test
// (scripts/ui-smoke.ts) drives the same page.
//
// Query parameters:
//   ?gateway=running|searching|busy|refused|lost|off   the local gateway (running by default)
//   &link=connected|connecting|failed|mismatch          the broker link (connected by default)
//   &nodes=0..5                                          how many nodes (5 by default)
//   &pairing=open|joined                                 a pairing window open, or a join to confirm
//   &simulated=1                                         the simulated mode's banner
//   &mqtt=empty|quiet                                    no MQTT messages, or no new ones
//   &lang=en|cs  &theme=system|light|dark

import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import type {
  GatewayState,
  LanguagePref,
  LinkState,
  MqttMessage,
  Node,
  PairingResult,
  PairingState,
  Settings,
  Snapshot,
  ThemePref,
} from "./lib/types";
import pkg from "../package.json";

const params = new URLSearchParams(location.search);
const now = () => Math.floor(Date.now() / 1000);
const PORT = "/dev/cu.usbmodem14101";

function gateway(): GatewayState {
  switch (params.get("gateway")) {
    case "searching":
      return { state: "searching", reason: "No Radio Dongle among 2 serial ports." };
    case "busy":
      return { state: "busy", port: PORT, error: "Resource busy" };
    case "refused":
      return { state: "refused", port: PORT, reason: "It runs the radio_button firmware, not the gateway." };
    case "lost":
      return { state: "lost", error: "The embedded broker could not bind 127.0.0.1:1883" };
    case "off":
      return { state: "off" };
    default:
      return { state: "running", port: PORT, addr: "0x00a1b2c3", serial_up: true };
  }
}

function link(): LinkState {
  switch (params.get("link")) {
    case "connecting":
      return { state: "connecting", target: "127.0.0.1:1883", error: "Connection refused" };
    case "failed":
      return { state: "failed", target: "127.0.0.1:1883", error: "Not authorized" };
    case "mismatch":
      return { state: "schema_mismatch", theirs: 4, ours: 5 };
    default:
      return { state: "connected", target: "127.0.0.1:1883" };
  }
}

function node(num: number, kind: string, name: string, sleeping: boolean, silentS: number): Node {
  const heard = now() - silentS;
  return {
    addr: `0x${num.toString(16).padStart(8, "0")}`,
    addr_num: num,
    name,
    kind,
    sleeping,
    unnamed: false,
    last_seen: silentS,
    rssi: -58 - (num % 7) * 6,
    uplinks: 40 + (num % 13),
    queued: num === 0xab12 ? 1 : 0,
    pending: [],
    states: { heartbeat: { value: 900, ts: heard } },
    heard_ts: heard,
  };
}

const ALL_NODES: Node[] = [
  node(0xab10, "button", "kitchen", true, 3),
  node(0xab11, "climate", "living room", true, 140),
  node(0xab12, "thermostat", "bedroom", false, 25),
  node(0xab13, "motion", "hallway", true, 2400),
  node(0xab14, "control", "garage", false, 9000),
];
let nodes: Node[] = ALL_NODES.slice(0, Number(params.get("nodes") ?? ALL_NODES.length));

let pairing: PairingState =
  params.get("pairing") === "open"
    ? { state: "open", remaining: 87 }
    : params.get("pairing") === "joined"
      ? { state: "idle", joined: "0x0000cd34", sas: "004321" }
      : { state: "idle" };

const settings: Settings = {
  version: 1,
  theme: (params.get("theme") as ThemePref | null) ?? "system",
  language: (params.get("lang") as LanguagePref | null) ?? "en",
  gateway: { mode: "local", port: "", reset_on_attach: true },
  broker: {
    bind: "127.0.0.1:1883",
    username: "",
    password: "",
    tls_identity: "",
    tls_identity_password: "",
    allow_plaintext: false,
  },
  remote: { host: "", port: 1883, tls: false, ca: "", client_identity: "", username: "", password: "" },
  prefix: "tower",
  api: { enabled: false, port: 8686, allow_lan: false, allow_control: false, token: "" },
  retention_days: 30,
  mqtt_log_size: 1000,
  notifications: { node_lost: true, gateway_lost: true, pairing: true },
  check_for_updates: true,
  autostart: false,
};

const g = gateway();
const l = link();
const online = g.state === "running" && l.state === "connected";

function snapshot(): Snapshot {
  return {
    app: {
      version: pkg.version,
      data_dir: "/Users/preview/Library/Application Support/com.hardwario.tower",
      simulated: params.get("simulated") === "1",
      system_language: "en",
    },
    settings,
    first_run: false,
    gateway: g,
    link: l,
    broker: { state: "listening", addr: "127.0.0.1:1883", tls: false, login: false },
    status: online
      ? {
          state: "online",
          schema: 5,
          gateway: "0x00a1b2c3",
          firmware: "radio_gateway",
          firmware_version: pkg.version,
          session_id: 7,
          wire: "f00d",
          serial_port: PORT,
          serial_up: true,
        }
      : null,
    stats: online ? { uptime: 93784, nodes: nodes.length, uplinks: 1234, queued: 1, rssi: -101, channel: 3 } : null,
    pairing: online ? pairing : null,
    nodes,
  };
}

/** The pairing window the mock runs: a countdown, then a join after 4 s. */
let pairingTimer: ReturnType<typeof setInterval> | undefined;
let pairingDone: ((r: PairingResult) => void) | undefined;

function setPairing(p: PairingState) {
  pairing = p;
  void emit("pairing", p);
}

function endPairing(r: PairingResult) {
  clearInterval(pairingTimer);
  setPairing(r.joined ? { state: "idle", joined: r.joined, sas: r.sas } : { state: "idle" });
  pairingDone?.(r);
  pairingDone = undefined;
}

function startPairing(windowS: number): Promise<PairingResult> {
  let left = windowS;
  setPairing({ state: "open", remaining: left });
  pairingTimer = setInterval(() => {
    left -= 1;
    if (windowS - left < 4) {
      setPairing({ state: "open", remaining: left });
      return;
    }
    nodes = [...nodes, node(0xcd34, "climate", "climate:0", true, 0)];
    void emit("nodes", nodes);
    endPairing({ joined: "0x0000cd34", sas: "004321" });
  }, 1000);
  return new Promise((resolve) => (pairingDone = resolve));
}

const LOG = [
  "12:00:01 serial: opened /dev/cu.usbmodem14101",
  "12:00:01 gateway: radio_gateway, session 7",
  "12:00:02 node 0x0000ab10: NodeInfo radio_button",
];

/** The MQTT ring the mock keeps: the retained tree at start, then a state or an event every 2 s. */
const mqttMode = params.get("mqtt");
let mqttSeq = 0;
let mqtt: MqttMessage[] = [];

function directionOf(topic: string): MqttMessage["direction"] {
  if (!topic.startsWith("tower/")) return "other";
  const rest = topic.slice("tower/".length);
  return /^(gateway\/cmd|nodes\/[^/]+\/(set\/[^/]+|shell\/req))$/.test(rest) ? "to_gateway" : "from_gateway";
}

function mqttMessage(
  topic: string,
  payload: string,
  opts: { retained?: boolean; ours?: boolean; qos?: number } = {},
): MqttMessage {
  const size = new TextEncoder().encode(payload).length;
  return {
    seq: ++mqttSeq,
    ts_ms: Date.now(),
    topic,
    payload,
    size,
    truncated: false,
    retained: opts.retained ?? false,
    qos: opts.qos ?? 1,
    direction: directionOf(topic),
    ours: opts.ours ?? false,
  };
}

function pushMqtt(m: MqttMessage) {
  mqtt = [...mqtt, m].slice(-settings.mqtt_log_size);
  void emit("mqtt-messages", [m]);
}

if (mqttMode !== "empty") {
  const s = snapshot();
  if (s.status) mqtt.push(mqttMessage("tower/gateway/status", JSON.stringify(s.status), { retained: true }));
  if (s.stats) mqtt.push(mqttMessage("tower/gateway/stats", JSON.stringify(s.stats), { retained: true }));
  for (const n of nodes) {
    const { states: _states, heard_ts: _heard, addr_num: _num, pending: _pending, ...info } = n;
    mqtt.push(mqttMessage(`tower/nodes/${n.addr}`, JSON.stringify(info), { retained: true }));
    mqtt.push(
      mqttMessage(`tower/nodes/${n.addr}/state/heartbeat`, JSON.stringify({ value: 900, ts: now() }), {
        retained: true,
      }),
    );
  }
  mqtt.push({ ...mqttMessage("sensors/attic/raw", ""), payload: null, size: 6 });
  if (mqttMode !== "quiet") {
    let i = 0;
    setInterval(() => {
      const n = nodes[i++ % Math.max(nodes.length, 1)];
      if (!n) return;
      if (n.kind === "button") {
        pushMqtt(
          mqttMessage(
            `tower/nodes/${n.addr}/event/button`,
            JSON.stringify({ value: "click", count: 1, counter: 1200 + i, ts: now() }),
          ),
        );
      } else {
        const value = Math.round((20 + Math.sin(i / 3) * 2) * 10) / 10;
        pushMqtt(
          mqttMessage(`tower/nodes/${n.addr}/state/temperature`, JSON.stringify({ value, ts: now() }), {
            retained: true,
          }),
        );
      }
    }, 2000);
  }
}

mockIPC(
  async (cmd, args) => {
    const a = (args ?? {}) as Record<string, unknown>;
    switch (cmd) {
      case "plugin:app|version":
        return pkg.version;
      case "get_snapshot":
        return snapshot();
      case "start_pairing":
        return startPairing(Number(a.window_s));
      case "cancel_pairing":
        endPairing({ joined: null });
        return null;
      case "rename_node": {
        const name = String(a.name);
        if (nodes.some((n) => n.name === name && n.addr !== a.addr))
          throw { code: "failed", message: `name "${name}" is already used` };
        nodes = nodes.map((n) => (n.addr === a.addr ? { ...n, name, unnamed: false } : n));
        void emit("nodes", nodes);
        return null;
      }
      case "remove_node":
        nodes = nodes.filter((n) => n.addr !== a.addr);
        void emit("nodes", nodes);
        return null;
      case "reboot_gateway":
        return null;
      case "get_gateway_log":
        return LOG;
      case "get_mqtt_log": {
        const after = a.after == null ? 0 : Number(a.after);
        return mqtt.filter((m) => m.seq > after);
      }
      case "mqtt_publish": {
        const topic = String(a.topic);
        const retain = Boolean(a.retain);
        if (retain && directionOf(topic) === "to_gateway") {
          throw { code: "retain_forbidden", message: "retained request" };
        }
        if (!online) throw { code: "link_down", message: "the MQTT link is down" };
        pushMqtt(mqttMessage(topic, String(a.payload), { retained: false, ours: true, qos: Number(a.qos) }));
        return null;
      }
      case "clear_mqtt_log":
        mqtt = [];
        return null;
      case "save_settings":
        Object.assign(settings, a.settings);
        return { settings, applied: "now" };
      default:
        throw new Error(`preview: no mock for the command ${cmd}`);
    }
  },
  { shouldMockEvents: true },
);

const target = document.getElementById("app");
if (!target) throw new Error("#app missing");

export default mount(App, { target });
