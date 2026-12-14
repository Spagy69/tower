# tower-hub: rules for agents

The headless service of the host side: what TOWER Playground runs behind its window (and later
`tower` headless, D26). Its design is [docs/architecture.md](../../docs/architecture.md), *The
service*; its work, [gui/TASKS.md](../../gui/TASKS.md) (GT1 onwards).

- **A library never prints.** A notice is a `tracing` event (the app writes them to its log); an
  outcome the caller acts on is a return value (a start error, a refusal), never a log line the
  caller would have to parse.
- **No Tauri, no UI.** Nothing here depends on the app; what the window needs reaches it through
  the `Observer` and the service's methods. A type the IPC carries is plain data with serde.
- **The MQTT API is the data path.** What the service shows and acts on comes from the broker as
  a client (the topics of [docs/cli/mqtt-api.md](../../docs/cli/mqtt-api.md), parsed with
  `tower_mqtt::topics` and `tower_mqtt::payload`), never from the gateway engine's private event
  feed: anything the app can do, an outside tool can do too. The supervisor reads only what the
  broker cannot carry (the start, a refusal, the device's log lines).
- **The data folder is shared with the CLI** (`tower_host::paths`): `settings.json` is saved
  atomically with mode 0600 and keeps keys it does not know; one instance per folder holds
  `tower.lock`.
- No backward compatibility while TOWER has no users: `settings.json` has no upgrade ladder (a
  file of another version loads field by field).

## Checks

From the repo root (`just check` runs every gate):

```sh
cargo clippy -p tower-hub --all-targets -- -D warnings
cargo test -p tower-hub          # tempfile data folders; no hardware
```
