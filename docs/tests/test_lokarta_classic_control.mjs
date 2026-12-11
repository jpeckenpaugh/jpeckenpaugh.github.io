import test from "node:test";
import assert from "node:assert/strict";

import {
  VERSION,
  EVENT_NAME,
  createLokartaClassicControl,
  parseScreenText,
  readScreenText,
} from "../lokarta-classic-control.mjs";

function makeTerm(lines) {
  const state = { lines: lines.slice() };
  return {
    rows: state.lines.length,
    setLines(next) {
      state.lines = next.slice();
      this.rows = state.lines.length;
    },
    buffer: {
      active: {
        baseY: 0,
        getLine(index) {
          const text = state.lines[index];
          if (text === undefined) return null;
          return { translateToString: () => text };
        },
      },
    },
  };
}

function makeHarness(lines, options = {}) {
  const term = makeTerm(lines);
  const events = [];
  const queued = [];
  const timers = [];
  const listeners = new Map();
  let enqueueKey = options.enqueueKey === undefined ? (key) => queued.push(key) : options.enqueueKey;

  const windowRef = {
    CustomEvent: globalThis.CustomEvent,
    dispatchEvent(event) {
      events.push(event);
      return true;
    },
  };
  const documentRef = {
    addEventListener(type, fn) {
      if (!listeners.has(type)) listeners.set(type, []);
      listeners.get(type).push(fn);
    },
    dispatch(type, payload = {}) {
      for (const fn of listeners.get(type) || []) fn(payload);
    },
  };

  const control = createLokartaClassicControl({
    term,
    windowRef,
    documentRef,
    getEnqueueKey: () => enqueueKey,
    dismissOverlays: () => {
      events.push({ type: "dismiss" });
    },
    focusTerminal: () => {
      events.push({ type: "focus" });
    },
    setTimeoutFn: (fn, ms) => {
      timers.push({ fn, ms, cancelled: false });
      return timers.length - 1;
    },
    clearTimeoutFn: (id) => {
      if (timers[id]) timers[id].cancelled = true;
    },
    intervalMs: 100,
    bootPollMs: 10,
  });

  return {
    control,
    term,
    events,
    queued,
    timers,
    listeners,
    documentRef,
    setEnqueueKey(fn) {
      enqueueKey = fn;
    },
    dispatchEvents() {
      return events.filter((event) => event instanceof globalThis.CustomEvent);
    },
  };
}

test("module exposes version 1 and the documented event name", () => {
  assert.equal(VERSION, 1);
  assert.equal(EVENT_NAME, "lokartaClassic:event");
});

test("reads only the xterm viewport", () => {
  const term = makeTerm(["hello", "world", ""]);
  assert.equal(readScreenText(term), "hello\nworld");
  assert.equal(readScreenText(null), "");
});

test("parses title, stats, combat, and defeat screens", () => {
  const title = parseScreenText(
    [
      "Lokarta - World Maker - A modular engine for world creation",
      "Continue",
      "New Game",
      "Quit",
    ].join("\n")
  );
  assert.equal(title.title, true);
  assert.equal(title.combat, false);

  const liveTitle = parseScreenText(
    [
      "┏━━━━━━━━━[ Title Menu ]━━━━━━━━━━┓",
      "┃ [ New Game       ]              ┃",
      "┃   Saved Game                    ┃",
      "┃   Asset Explorer                ┃",
      "┃ Use Up/Down and A/S.            ┃",
      "┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛",
    ].join("\n")
  );
  assert.equal(liveTitle.title, true);

  const stats = parseScreenText(
    [
      "Name: Kara",
      "Location: Town",
      "HP: 12 / 20 (+3)  MP: 4 / 6",
      "Level: 2    XP: 150    GP: 1,234",
    ].join("\n")
  );
  assert.equal(stats.name, "Kara");
  assert.equal(stats.location, "Town");
  assert.deepEqual([stats.hp, stats.maxHp, stats.mp, stats.maxMp], [12, 20, 4, 6]);
  assert.deepEqual([stats.level, stats.xp, stats.gold], [2, 150, 1234]);

  const combat = parseScreenText("Attack\nDefend\nFlee\nSeek out monsters");
  assert.equal(combat.combat, true);
  assert.equal(combat.exploring, false);

  const battleLog = parseScreenText(
    "Battle begins: Player and Mushy vs Baby Crow.\nMushy attacks Baby Crow for 3 damage."
  );
  assert.equal(battleLog.combat, true);

  const defeated = parseScreenText(
    "You were defeated and wake up at the inn. You lost 5 GP."
  );
  assert.equal(defeated.defeat, true);
});

test("getState returns plain JSON-shaped data", () => {
  const harness = makeHarness(["Lokarta - World Maker", "New Game", "Quit"]);
  const state = harness.control.getState();
  assert.equal(state.ready, true);
  assert.equal(state.demoRunning, false);
  assert.equal(state.title, true);
  assert.equal(typeof state.updatedAt, "number");
  assert.doesNotThrow(() => JSON.stringify(state));
});

test("startDemo dismisses overlays, focuses, injects keys, and user input stops it", () => {
  const harness = makeHarness(["Lokarta - World Maker", "New Game", "Quit"]);
  harness.control.startDemo();

  assert.equal(harness.events[0].type, "dismiss");
  assert.equal(harness.events[1].type, "focus");
  assert.equal(harness.control.getState().demoRunning, true);
  assert.equal(harness.timers.length, 1);

  harness.timers[0].fn();
  assert.deepEqual(harness.queued, ["ENTER"]);
  const turn = harness.dispatchEvents().find((event) => event.detail.type === "turn");
  assert.equal(turn.detail.key, "ENTER");
  assert.equal(harness.timers.length, 2);

  harness.documentRef.dispatch("keydown", { key: "x" });
  assert.equal(harness.control.getState().demoRunning, false);
  assert.equal(harness.timers[1].cancelled, true);
  const stop = harness
    .dispatchEvents()
    .find((event) => event.detail.type === "state" && event.detail.label === "demo-stop");
  assert.equal(stop.detail.reason, "user-input");
  assert.equal(stop.detail.demoRunning, false);
});

test("waits for the runtime bridge before injecting keys", () => {
  const harness = makeHarness(["loading"], { enqueueKey: null });
  harness.control.startDemo();
  assert.equal(harness.control.getState().demoRunning, true);
  assert.equal(harness.queued.length, 0);

  harness.setEnqueueKey((key) => harness.queued.push(key));
  harness.timers[0].fn();
  assert.equal(harness.timers.length, 2);
  harness.timers[1].fn();
  assert.deepEqual(harness.queued, ["ENTER"]);
});

test("emits win and score events around a battle transition", () => {
  const harness = makeHarness([
    "Attack",
    "Defend",
    "Flee",
    "HP: 10 / 20",
    "Level: 1    XP: 0    GP: 5",
  ]);
  harness.control.startDemo();
  harness.timers[0].fn();

  harness.term.setLines([
    "All is quiet. No enemies in sight.",
    "You gain 25 XP and 7 gold.",
    "HP: 10 / 20",
    "Level: 1    XP: 25    GP: 12",
  ]);
  const secondTimer = harness.timers[1];
  secondTimer.fn();

  const types = harness.dispatchEvents().map((event) => event.detail.type);
  assert.ok(types.includes("win"));
  assert.ok(types.includes("score"));
  const score = harness
    .dispatchEvents()
    .find((event) => event.detail.type === "score");
  assert.equal(score.detail.gold, 12);
  assert.equal(score.detail.xp, 25);
});

test("stopDemo is idempotent and cancels pending runtime polling", () => {
  const harness = makeHarness(["loading"], { enqueueKey: null });
  harness.control.startDemo();
  harness.control.stopDemo();
  assert.equal(harness.timers[0].cancelled, true);
  harness.control.stopDemo();
  assert.equal(harness.control.getState().demoRunning, false);
});
