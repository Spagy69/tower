# TASKS: the GUI

The one list of work on TOWER Playground, the desktop app (`gui/`, the service in `crates/hub`,
the rules engine in `crates/rules`): numbered **decisions** waiting for the maintainer and
numbered **tasks**. Items are numbered `GT` (tasks) and `GD` (decisions) so references stay
unambiguous next to the root [TASKS.md](../TASKS.md)'s `T` and `D`; the root's T36 points here,
and the monorepo-wide parts (the crate split, the workspace, CI, the release line) are the root's
T37 and T38. The design: [docs/architecture.md](../docs/architecture.md) (the host crates, the
service, build and release) and [docs/gui/design.md](../docs/gui/design.md) (the product and the
front end).

The rules are the root file's (AGENTS.md, "Tasks and sessions"): the task is added or set `in
progress` before the work, its checklist ticked as steps finish, marked `done` with the date and
its commits once resolved; a question for the maintainer becomes a decision with the options and
a recommendation; numbers are never reused or renumbered; every section lists its items by
number, highest first.

Task status: `open`, `in progress`, `waiting (GDn)` (blocked on a decision), `done`.

## In progress

### GT4. Phase 3: firmware

Status: in progress (2026-12-14), the Devices page first (flash and pair by cable from the app,
asked for after a board without TOWER firmware could not be paired); like the MQTT page it rests
on the device protocol and the flasher, not on the menu, so the official plan is unlikely to
change it. The images of a development build come from the checkout (`just gui-firmware`).

- [ ] `tower-flasher` in the app (UART and DFU), `target.rs` moved to `tower-host`
  - [x] The hub's `devices` module: the TOWER boards on USB (the gateway's port marked), `Describe`
        of a free port, reset, flash with progress (UART), cable pairing through the service's RPC
        (describe, `node_add`, `Provision`, the rollback); ports claimed so the supervisor keeps off
        them, and a nudge that retries a refused dongle after a flash; tests
  - [ ] DFU (the Core Module r1) and the DFU device list; `target.rs` into `tower-host`
- [ ] The Devices page: the USB list with `Describe` when free, `FlashWizard` (the bundled
      matched set or a file, confirm, progress, done or error with hints), Reset, Pair by cable
  - [x] Commands `list_devices`, `describe_device`, `reset_device`, `list_firmware`,
        `flash_firmware` (the `flash-progress` event), `pair_by_cable`
  - [x] The page: cards per board, the wizard (the set filtered to the board, "Show all"),
        progress, done ("Next: pair it") or the error with hints; pair by cable with a name;
        `en` + `cs`
  - [x] Unit tests, preview mocks, smoke cases
  - [x] A node's pairing from both records, the board's (`Describe`) and the gateway's registry:
        paired here, orphan (the gateway removed it), lost key (the board was wiped), elsewhere,
        or only the board's side while no gateway is online; the two broken ones in amber
  - [x] Tried with a board (2026-12-15, by the maintainer: `radio_gateway` flashed onto the
        Radio Dongle from the page, two boards paired, the pairing line now tells the states
        apart); Reset not reported yet
  - [ ] Later: Browse for a `.bin` (needs a file dialog plugin)
- [ ] The matched images bundled at build time (the `firmware` CI job's artifacts as Tauri
      resources; a dev build downloads the release's `tower-firmware-v<version>.zip`)
  - [x] Development builds: `just gui-firmware` builds the release's set into
        `gui/src-tauri/firmware/` (not committed), which a debug build reads
- [ ] The gateway pause while its dongle is flashed (the started engine cannot stop: its serial
      thread has to let the port go); the `wrong_firmware` / `schema_mismatch` banner actions
- [ ] The first-run card's "flash `radio_gateway`" step wired to the wizard

**Done when.** A fresh Core Module becomes a `radio_climate` node from the app alone and is
paired by cable; a dongle on another schema is reflashed from the banner. Deferred: the console.

### GT3. Phase 2: control and see

Status: in progress (2026-12-14), the MQTT ring and page first: they rest on the MQTT API,
not on the GUI's plan, so they are unlikely to change while the official plan is pending; the
rest of the phase after GT2.

- [ ] The node detail (State with `TopicInfo`, Controls with pending, Settings, live Events, the
      Remote shell, Danger)
- [ ] The property tables in the snapshot (`kinds`), `props.ts` (`widgetFor`, `health`,
      `groupByAccess`, `labelOf`), `PropertyWidget` and its five widgets, `pending.svelte.ts`
- [ ] `set_property` validation in the back end (range, settable, kind known, gateway down)
- [ ] The shell surface (`send_shell`, `drop_queued`, `list_queue`, `shell-response`,
      `shell-pending`)
- [x] The MQTT message ring in the hub (sequence numbers, both directions, secrets redacted;
      moved here from GT1, 2026-12-14; done 2026-12-14)
  - [x] The ring (`mqtt_log_size`), `#` on the embedded broker, `Observer::mqtt_message`
  - [x] Publishing through the hub (the bridge's retain refusals), clear; tests on the
        simulated dongle
- [ ] The MQTT page (the ring, filters, pins, the publish form, `mqtt_watch` on an external
      broker, export)
  - [x] The commands and the batched `mqtt-messages` event
  - [x] The page: head, toolbar (filter with wildcards, node, direction, retained,
        auto-scroll), pinned topics, the list, the publish form; `en` + `cs`
  - [x] Unit tests (topic filter, ring), preview mocks, smoke cases
  - [x] Tried with the dongle (2026-12-14: sets published from the page reached a node and its
        `state` confirmations came back; the hidden-row bug it found is fixed)
  - [ ] Later: export (needs a save dialog plugin), `mqtt_watch` (needs remote mode)
- [ ] Preview and smoke cases for every state of the phase

**Done when.** A relay is switched from the detail with the pending state clearing on the node's
report; a remote shell line runs; the MQTT page shows the `set` the GUI sent. Deferred: charts,
history, rules.

### GT2. Phase 1: the shell and the Nodes page

Status: in progress (2026-12-14). Order: the Tauri side on the hub service and the Nodes page
first, so the maintainer can try it with a Radio Dongle; then simulated mode, Settings, the
banners and the rest of the shell.

- [x] Milestone 1 built (2026-12-14): the Tauri side (the service in the app, `AppObserver`,
      the phase's commands, `logging.rs`, single instance, `--simulate`), the copied shell and
      style with the sidebar and every nav entry, the Nodes page (pairing, table, rename,
      remove, gateway card, banners), `en` + `cs` (a node is "uzel" in Czech); the preview's
      mocks and 16 smoke cases (Chrome and WebKit), unit tests of `status.ts` and `format.ts`;
      `tower-hub`: `NodeState.heard_ts`, `Service::shutdown(&self)`
- [x] Milestone 1 tried (2026-12-14), by the maintainer with a Radio Dongle (`radio_gateway`),
      a `radio_button` and a `radio_climate` board, all flashed from the checkout: **pairing
      over the air works** (the Climate Module board paired twice from the app, the SAS logged
      by the dongle; a window that ran out without the gesture logged as such), removing and
      cable pairing (`tower nodes add --port`, the app running) work, "Last heard" follows a
      tilt of either board
- [x] From that test: rumqttd off in the app's default log filter (as in the CLI: it logged the
      broker's start-up probe and the service's link at exit as errors); the log file without
      ANSI codes (`PlainFields`); the dongle's log lines in the log file, and a pairing window
      that closed without a join
- [ ] `docs/gui/design.md` and `docs/architecture.md` follow what the phase built: the IPC
      carries the hub's serde shapes (`GatewayState` / `LinkState` / `BrokerState` tagged by
      `state`) and Unix seconds, not the design's milliseconds; health from `heard_ts` and the
      node's `heartbeat`

- [ ] The copied shell and style (`app.css`, fonts, logos, `App.svelte`, the sidebar, the status
      block, badges, About); i18n `en` + `cs`; `src/preview.ts` mocking the phase's commands;
      `scripts/ui-smoke.ts` with the phase's cases (T38 left a placeholder page, a preview
      that mocks only the version, one smoke case and `src/repo.test.ts`)
- [ ] The app's own icon (`gui/src-tauri/icons`: T38 copied tower-bridge's as a placeholder)
- [ ] The `gui` CI job green (T38)
- [ ] The Tauri shell: the window (`main`, 1060 x 820, min 780 x 560), `logging.rs`, single
      instance, update notices, `AppObserver` turning Observer calls into events, the commands
      of the phase
- [ ] The Nodes page: the pairing panel (OTA window, SAS, cancel, errors with hints), the table
      (rename, remove with inline confirm), the gateway card
- [ ] The banners (every row but the API one) and the first-run card
- [ ] Settings General / Gateway / About
- [ ] Simulated mode (`--simulate`, "Try the demo")
- [ ] `gui/AGENTS.md` + `CLAUDE.md`, `gui/README.md`

**Done when.** A user with a dongle pairs a node, names it and sees it in the table; the same
flow runs in simulated mode in CI; every nav entry exists ("Coming in a later version" on the
unbuilt pages).


## Decisions

- **GD6. The Console in the GUI.** Options: (a) phase 7 (the CLI's `tower console` covers it;
  the GUI's value for beginners is flashing and pairing); (b) phase 3 with the Devices page.
  Recommendation: (a).

Design choices the documents state as the design, not as decisions (each with its alternative
in one line there): the API port 8181; REST timestamps in seconds, IPC timestamps in
milliseconds; enum values stored as text names; timers after sleep fire late in due order and
schedules are skipped beyond a 10 min grace; the broker's PKCS#12 password as a settings field;
the Rules editor inline on the page rather than a side panel; the MQTT explorer ring in the hub;
the service as an MQTT client of the bridge.

## Tasks

### GT8. Phase 7: finish

Status: open (after GT7; GD6)

- [ ] The Manual (`docs/gui/manual/<lang>.md`, `manual-screenshots.mjs`)
- [ ] `sk`, `de`, `pl` (GD1)
- [ ] The Console sub-view on Devices (GD6); the radio RSSI sparkline on the gateway card
- [ ] Dashboard customisation (hidden props, property cards, titles; GD5)
- [ ] Open at login (the window opens at login; closing it quits, GD2)
- [ ] The About page's notices (`THIRD-PARTY-NOTICES.md`, written by `tools/notices.py` since
      T38); the fonts and icons the shell brings added to its list
- [ ] The release dry run (`release.yml` by `workflow_dispatch` on `main`); the signing
      environment and its secrets (the maintainer's step, listed in the architecture)

**Done when.** A signed `.dmg`, an AppImage and a portable `.exe` come out of one dry run; the
manual opens in every shipped language. Deferred: a phone dashboard, Rust-written rules in the
app, `/mcp`.

### GT7. Phase 6: connect

Status: open (after GT6)

- [ ] The REST API (`crates/hub/src/api/`: the server and policy lifted from tower-bridge, the
      `ROUTES` table, OpenAPI, `/metrics`; the server tests and the contract test over
      `docs/rest-api.md`)
- [ ] `docs/rest-api.md` and its row in `docs/README.md`; the `docs/security-model.md` additions
      listed in the architecture
- [ ] The Connect page (broker, REST API with the token, the Home Assistant generator, the
      Node-RED probe and the bundled example flows under `gui/examples/node-red/`)
- [ ] Settings Broker (embedded on the network with login and TLS; external), API, History
      retention, the explorer size; "Reveal key" in the detail

**Done when.** `curl` with the token reads a node's history over the LAN; a Node-RED on the same
machine imports an example flow and shows events; `tower nodes list` works against the app's
broker. Deferred: MQTT discovery, `/mcp` (GD4).

### GT6. Phase 5: rules

Status: open (after GT5)

- [ ] `tower-rules`: the data, the engine, the semantics and the scripted and invariant tests of
      the architecture; the fuzz target and its row in `docs/fuzzing.md`
- [ ] The runner in the hub (timers, `Tick`, notify through the Observer, the webhooks thread
      with its limits, templates, `rules.json`, the `rule_log` table)
- [ ] The Rules page: the list, `RuleForm` with its editors, the examples (`gui/examples/
      rules.json`), "Test actions", Notifications, Recent
- [ ] The built-in notifications (gateway lost or back, a node silent beyond 3 x its heartbeat,
      a node joined while pairing) and the OS notification path (macOS inside the signed bundle)
- [ ] `docs/rules.md` (the user-facing guide) and its row in `docs/README.md`

**Done when.** The eleven base examples load against the simulated nodes; the hall light and the
triple click work on real boards; a webhook reaches a test endpoint. Deferred: thresholds drawn
in charts.

### GT5. Phase 4: the dashboard and the history

Status: open (after GT4)

- [ ] The history store (`crates/hub/src/store/`: schema, writes in batches, hourly, retention,
      history ladder and gap rule, events, export CSV / XLSX; the tests of the architecture)
- [ ] `get_history`, `get_events`, `get_event_counts`, `get_data_range`, `export_csv`,
      `export_xlsx`, `export-progress`
- [ ] The Dashboard: `NodeCard` (header, body by content, sparkline, chart, maximize, drag),
      `dashboard.json` with `dashboard-layout.svelte.ts`, the span control
- [ ] The History page: the series picker, `PropertyChart`, the table, Events, export
- [ ] The sidebar node lines with health; "N today" in `EventSummary`; "Load older" in the detail

**Done when.** After a night of running, the dashboard shows every node's card with a chart and
the History page exports a CSV of it. Deferred: property cards, pages, hidden props, °F.

## Decided

- **GD5. Dashboard cards per node or per property.** Options: (a) one card per node in phase 4
  (pairing creates it; every kind works without configuration), property cards (several nodes
  in one chart) added by the user in phase 7; (b) per property only (the user composes every
  card). (a) (the maintainer): the stored model has both card kinds from the start. 2026-12-10.
- **GD4. `/mcp`.** Options: (a) after phase 7, once the REST surface has settled (tower-bridge's
  `mcp.rs` and `stdio.rs` lift in a day); (b) with phase 6; (c) never. (a) (the maintainer).
  2026-12-10.
- **GD3. Where rules and the dashboard layout live.** Options: (a) JSON files next to
  `settings.json` (`rules.json`, `dashboard.json`; atomic saves, 0600; hackable with an editor
  and git; readable by a headless runner; the REST API writes the same file); (b) a `documents`
  table in `history.db` (one file, atomic with the log, but a DB browser to edit). (a) (the
  maintainer): the database keeps measured data and the log only. 2026-12-10.
- **GD2. What closing the window does.** Options: (a) window first with a tray: closing the
  window keeps the gateway, the rules and the history running behind a tray icon; (b) the
  window is the app: closing it quits, on every OS; (c) tray first, as tower-bridge (the window
  opened from the tray menu, a Dock icon on macOS only while it is open). (b) (the maintainer):
  one behaviour on every OS, and no dependence on a tray, which stock GNOME shows only with an
  extension. No tray icon at all; Cmd+Q / Ctrl+Q quit too; a second launch focuses the window;
  "Open at login" stays. While the app is closed nothing runs (no gateway, rules, history or
  API); unattended automation is the headless hub of the root's D26. 2026-12-10.
- **GD1. Languages.** Options: (a) `en` + `cs` now; `sk`, `de`, `pl` (tower-bridge's set) at
  the first public release, once the strings have stopped moving; (b) five from the start. (a)
  (the maintainer): Czech is the maintainer's language and Playground's second; every new
  string costs five translations while the UI still moves. 2026-12-10.

## Done

(Highest number first; one line each.)

- **GT1. The service skeleton** (`crates/hub`, `tower-hub`): the data folder's lock and
  `settings.json`; `topics::classify_published` in `tower-mqtt`, held against the MQTT API
  page's topic table by the contract test; a `Device` seam under `tower_mqtt::Gateway`
  (`Gateway::start_on`, `broker_addr`, the broker identity's password) and the simulated dongle
  (`simulate::FakeDongle`, one node per standard kind, `Pace::DEMO` / `FAST`); the service
  (`Service::start` / `rpc` / `save_settings` / `shutdown`, the hub thread as the state's one
  writer, the `Observer` and `Silent`), the supervisor of the local gateway (Searching, Refused,
  Busy, Lost with their retry rules; no restart, as a started gateway cannot be stopped, so its
  settings apply at the next start), the MQTT link reading `{prefix}#`, RPC over `gateway/cmd`.
  The end-to-end test runs the simulated network in a temporary data folder in about 2 s. The
  MQTT message ring moved to GT3 (the maintainer). `just check` green (1118 tests). Not yet run
  on a real dongle: GT2's bench. Done 2026-12-14 (67f5550, a94858e, def5748, 2cec43d, and the
  docs commit after them).
