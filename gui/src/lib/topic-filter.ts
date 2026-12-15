// The MQTT page's topic helpers (docs/gui/design.md, *MQTT*): the prefix as the bridge normalizes
// it, MQTT wildcard matching for the filter box, and the request topics the bridge refuses
// retained. Pure, so the unit tests cover them.

import type { MqttMessage } from "./types";

/** `tower_mqtt::topics::normalize_prefix`: no slashes around it, one after; empty stays empty. */
export function normalizePrefix(prefix: string): string {
  const p = prefix.replace(/^\/+|\/+$/g, "");
  return p ? `${p}/` : "";
}

/** The topic under the prefix, or the whole topic outside it. */
export function shortTopic(topic: string, prefix: string): string {
  return prefix && topic.startsWith(prefix) ? topic.slice(prefix.length) : topic;
}

/** Whether an MQTT topic filter (`+` one level, `#` the rest) matches a topic. */
export function topicMatches(filter: string, topic: string): boolean {
  const f = filter.split("/");
  const t = topic.split("/");
  for (let i = 0; i < f.length; i++) {
    if (f[i] === "#") return i === f.length - 1;
    if (i >= t.length) return false;
    if (f[i] !== "+" && f[i] !== t[i]) return false;
  }
  return f.length === t.length;
}

/**
 * The filter box: with `+` or `#` in it, an MQTT filter on the topic (under the prefix or whole);
 * otherwise words that must all appear in the topic or the payload, case ignored.
 */
export function textMatches(query: string, message: MqttMessage, prefix: string): boolean {
  const q = query.trim();
  if (!q) return true;
  if (/[+#]/.test(q)) {
    return topicMatches(q, message.topic) || topicMatches(q, shortTopic(message.topic, prefix));
  }
  const haystack = `${message.topic}\n${message.payload ?? ""}`.toLowerCase();
  return q
    .toLowerCase()
    .split(/\s+/)
    .every((word) => haystack.includes(word));
}

/** A request topic: the bridge refuses it retained (the MQTT API, *Retained*). */
export function isRequestTopic(topic: string, prefix: string): boolean {
  if (prefix && !topic.startsWith(prefix)) return false;
  const rest = shortTopic(topic, prefix);
  return rest === "gateway/cmd" || /^nodes\/[^/]+\/set\/[^/]+$/.test(rest) || /^nodes\/[^/]+\/shell\/req$/.test(rest);
}

/** Whether a topic belongs to a node (`nodes/{addr}` and under it). */
export function isNodeTopic(topic: string, prefix: string, addr: string): boolean {
  const rest = shortTopic(topic, prefix);
  return rest === `nodes/${addr}` || rest.startsWith(`nodes/${addr}/`);
}

/** Whether a topic can be published: not empty, no wildcard, no NUL. */
export function publishable(topic: string): boolean {
  return topic.length > 0 && !/[+#\u0000]/.test(topic);
}
