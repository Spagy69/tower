import { describe, expect, it } from "vitest";
import { tokens, pretty } from "./json-tokens";
import {
  isNodeTopic,
  isRequestTopic,
  normalizePrefix,
  publishable,
  shortTopic,
  textMatches,
  topicMatches,
} from "./topic-filter";
import type { MqttMessage } from "./types";

function message(topic: string, payload: string | null): MqttMessage {
  return {
    seq: 1,
    ts_ms: 0,
    topic,
    payload,
    size: payload?.length ?? 0,
    truncated: false,
    retained: false,
    qos: 0,
    direction: "from_gateway",
    ours: false,
  };
}

describe("topic filter", () => {
  it("normalizes the prefix as the bridge does", () => {
    expect(normalizePrefix("tower")).toBe("tower/");
    expect(normalizePrefix("/a/b/")).toBe("a/b/");
    expect(normalizePrefix("")).toBe("");
    expect(shortTopic("tower/gateway/status", "tower/")).toBe("gateway/status");
    expect(shortTopic("other/x", "tower/")).toBe("other/x");
  });

  it("matches MQTT wildcards", () => {
    expect(topicMatches("nodes/+/state/#", "nodes/0x1/state/temperature/climate")).toBe(true);
    expect(topicMatches("nodes/+/state/#", "nodes/0x1/state")).toBe(true);
    expect(topicMatches("nodes/+/event/+", "nodes/0x1/event/a/b")).toBe(false);
    expect(topicMatches("#", "anything/at/all")).toBe(true);
    expect(topicMatches("a/b", "a/b/c")).toBe(false);
  });

  it("filters by words or by an MQTT filter", () => {
    const m = message("tower/nodes/0x0000ab12/event/click", '{"value":1,"count":3}');
    expect(textMatches("", m, "tower/")).toBe(true);
    expect(textMatches("CLICK count", m, "tower/")).toBe(true);
    expect(textMatches("click relay", m, "tower/")).toBe(false);
    expect(textMatches("nodes/+/event/#", m, "tower/")).toBe(true);
    expect(textMatches("tower/nodes/+/state/#", m, "tower/")).toBe(false);
  });

  it("knows the request topics and the node topics", () => {
    expect(isRequestTopic("tower/gateway/cmd", "tower/")).toBe(true);
    expect(isRequestTopic("tower/nodes/0x1/set/power-relay", "tower/")).toBe(true);
    expect(isRequestTopic("tower/nodes/0x1/shell/req", "tower/")).toBe(true);
    expect(isRequestTopic("tower/nodes/0x1/state/power-relay", "tower/")).toBe(false);
    expect(isRequestTopic("other/gateway/cmd", "tower/")).toBe(false);
    expect(isNodeTopic("tower/nodes/0x1/state/x", "tower/", "0x1")).toBe(true);
    expect(isNodeTopic("tower/nodes/0x10/state/x", "tower/", "0x1")).toBe(false);
    expect(publishable("a/b")).toBe(true);
    expect(publishable("a/+")).toBe(false);
    expect(publishable("")).toBe(false);
  });
});

describe("json tokens", () => {
  it("splits JSON and keeps every character", () => {
    const text = '{"value": 21.5, "ok": true, "name": "a\\"b"}';
    const t = tokens(text);
    expect(t.map((x) => x.text).join("")).toBe(text);
    expect(t.find((x) => x.kind === "key")?.text).toBe('"value"');
    expect(t.find((x) => x.kind === "number")?.text).toBe("21.5");
    expect(t.find((x) => x.kind === "literal")?.text).toBe("true");
  });

  it("survives text that is not JSON", () => {
    const text = 'plain "unterminated';
    expect(tokens(text).map((x) => x.text).join("")).toBe(text);
    expect(pretty("not json")).toBe("not json");
    expect(pretty('{"a":1}')).toBe('{\n  "a": 1\n}');
  });
});
