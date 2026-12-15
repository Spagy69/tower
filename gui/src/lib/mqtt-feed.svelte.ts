// The MQTT explorer's feed in the window (docs/gui/design.md, *MQTT*): loaded once from the
// service's ring, then followed by the `mqtt-messages` batches; a gap in the sequence numbers
// (messages the window missed) reloads it. Started by the page's first visit and kept for the
// app's life, so returning to the page keeps the pins, the filter and the scroll position's data.

import { api, on } from "./api";
import { live } from "./live.svelte";
import type { MqttMessage } from "./types";

const PINS_KEY = "tower-playground.mqtt.pins";
/** Topics offered by the publish form's completion. */
const SEEN_TOPICS = 300;

function readPins(): string[] {
  try {
    const pins: unknown = JSON.parse(localStorage.getItem(PINS_KEY) ?? "[]");
    return Array.isArray(pins) ? pins.filter((p): p is string => typeof p === "string") : [];
  } catch {
    return [];
  }
}

class MqttFeed {
  /** Every message the window holds, oldest first (at most `mqtt_log_size`). */
  messages = $state.raw<MqttMessage[]>([]);
  paused = $state(false);
  /** What the list shows while paused. */
  private frozen = $state.raw<MqttMessage[]>([]);
  pins = $state<string[]>(readPins());
  /** A load failed: why. */
  error = $state<string | null>(null);
  private started = false;
  private lastSeq = 0;
  /** Batches that came while the ring was (re)loading. */
  private buffered: MqttMessage[] | null = null;

  async start(): Promise<void> {
    if (this.started) return;
    this.started = true;
    await on("mqtt-messages", (batch) => this.receive(batch));
    await this.reload();
  }

  /** The messages the list shows: frozen while paused. */
  get view(): MqttMessage[] {
    return this.paused ? this.frozen : this.messages;
  }

  /** Messages that came since the pause. */
  get missed(): number {
    if (!this.paused) return 0;
    const last = this.frozen.at(-1)?.seq ?? 0;
    return this.messages.filter((m) => m.seq > last).length;
  }

  /** Topics seen, the newest first, for the publish form. */
  get topics(): string[] {
    const seen = new Set<string>();
    for (let i = this.messages.length - 1; i >= 0 && seen.size < SEEN_TOPICS; i--) seen.add(this.messages[i].topic);
    return [...seen];
  }

  pause(): void {
    this.frozen = this.messages;
    this.paused = true;
  }

  resume(): void {
    this.paused = false;
    this.frozen = [];
  }

  async clear(): Promise<void> {
    await api.clearMqttLog();
    this.messages = [];
    this.frozen = [];
  }

  togglePin(topic: string): void {
    this.pins = this.pins.includes(topic) ? this.pins.filter((p) => p !== topic) : [...this.pins, topic];
    try {
      localStorage.setItem(PINS_KEY, JSON.stringify(this.pins));
    } catch {
      // Private mode: the pins last until the app closes.
    }
  }

  /** The newest message of a topic. */
  latest(topic: string): MqttMessage | undefined {
    for (let i = this.messages.length - 1; i >= 0; i--) if (this.messages[i].topic === topic) return this.messages[i];
    return undefined;
  }

  private get capacity(): number {
    return live.settings?.mqtt_log_size ?? 10_000;
  }

  private receive(batch: MqttMessage[]): void {
    if (this.buffered) {
      this.buffered.push(...batch);
      return;
    }
    const fresh = batch.filter((m) => m.seq > this.lastSeq);
    if (!fresh.length) return;
    if (this.lastSeq && fresh[0].seq > this.lastSeq + 1) {
      // The window missed some (it was busy, or the service restarted its ring): reload.
      void this.reload();
      return;
    }
    this.lastSeq = fresh[fresh.length - 1].seq;
    this.messages = [...this.messages, ...fresh].slice(-this.capacity);
  }

  private async reload(): Promise<void> {
    this.buffered = [];
    try {
      const all = await api.mqttLog();
      this.messages = all.slice(-this.capacity);
      this.lastSeq = all.at(-1)?.seq ?? this.lastSeq;
      this.error = null;
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      const late = this.buffered ?? [];
      this.buffered = null;
      this.receive(late);
    }
  }
}

export const mqttFeed = new MqttFeed();
