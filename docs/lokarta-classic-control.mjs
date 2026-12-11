// Minimal scripted-control bridge for the Lokarta Classic web demo.
//
// INDEX (and other automated clients) can use:
//   window.lokartaClassic.control.startDemo()
//   window.lokartaClassic.control.stopDemo()
//   window.lokartaClassic.control.getState()
//
// Events are dispatched on window as CustomEvent("lokartaClassic:event").
// The demo never generates DOM keyboard/pointer events: keys are injected
// through the same enqueueKey bridge used by the virtual keyboard, so any
// real user input can stop the loop without fighting the script.

export const VERSION = 1;
export const EVENT_NAME = "lokartaClassic:event";

const DEMO_KEYS = ["ENTER", "ENTER", "ENTER", "a", "ENTER", "ENTER", "ENTER", "s"];

function asInt(value) {
  if (value === null || value === undefined) return null;
  const parsed = Number(String(value).replace(/,/g, ""));
  return Number.isFinite(parsed) ? parsed : null;
}

/**
 * Read the visible xterm viewport (not scrollback) as plain text.
 */
export function readScreenText(term) {
  const buffer = term?.buffer?.active;
  if (!buffer || typeof buffer.getLine !== "function") return "";
  const rows = Number(term.rows) || 30;
  const baseY = Number.isFinite(buffer.baseY) ? buffer.baseY : 0;
  const lines = [];
  for (let offset = 0; offset < rows; offset += 1) {
    const line = buffer.getLine(baseY + offset);
    if (!line) {
      lines.push("");
      continue;
    }
    const text =
      typeof line.translateToString === "function"
        ? line.translateToString(true)
        : String(line);
    lines.push(text.replace(/\s+$/, ""));
  }
  while (lines.length > 0 && lines[lines.length - 1] === "") lines.pop();
  return lines.join("\n");
}

/**
 * Convert a screen snapshot into a small, stable JSON state object.
 */
export function parseScreenText(screenText) {
  const text = String(screenText || "");
  const hpMatch = text.match(/\bHP:\s*(\d+)\s*\/\s*(\d+)/i);
  const mpMatch = text.match(/\bMP:\s*(\d+)\s*\/\s*(\d+)/i);
  const levelMatch = text.match(/\bLevel:\s*(\d+)/i);
  const goldMatch = text.match(/\bGP:\s*([\d,]+)/i);
  const xpMatch = text.match(/\bXP:\s*([\d,]+)/i);
  const nameMatch = text.match(/\bName:\s*([^\n]+)/i);
  const locationMatch = text.match(/\bLocation:\s*([^\n]+)/i);

  const hasNewGame = /\bNew Game\b/i.test(text);
  const hasContinue = /\bSaved Game\b|\bContinue\b/i.test(text);
  const title =
    /\bTitle Menu\b/i.test(text) ||
    (/\bLokarta\b/i.test(text) && hasNewGame) ||
    (hasNewGame && hasContinue && /\bAsset Explorer\b/i.test(text));

  const combat =
    (/\bAttack\b/i.test(text) &&
      (/\bDefend\b/i.test(text) || /\bFlee\b/i.test(text))) ||
    /\bBattle begins\b/i.test(text) ||
    /\battacks?\b[^\n]*\bfor\b[^\n]*\bdamage\b/i.test(text);

  const victory =
    /You gain\s+[\d,]+\s+XP/i.test(text) ||
    (/\bAll is quiet\b/i.test(text) && /\bXP\b/i.test(text));
  const defeat = /You were defeated|wake up at the inn/i.test(text);
  const gameover = /Goodbye\./i.test(text);

  return {
    screen: text,
    title,
    combat,
    victory,
    defeat,
    gameover,
    exploring: !combat && /Seek out monsters|Return to Town/i.test(text),
    hp: hpMatch ? asInt(hpMatch[1]) : null,
    maxHp: hpMatch ? asInt(hpMatch[2]) : null,
    mp: mpMatch ? asInt(mpMatch[1]) : null,
    maxMp: mpMatch ? asInt(mpMatch[2]) : null,
    level: levelMatch ? asInt(levelMatch[1]) : null,
    gold: goldMatch ? asInt(goldMatch[1]) : null,
    xp: xpMatch ? asInt(xpMatch[1]) : null,
    name: nameMatch ? nameMatch[1].trim() : null,
    location: locationMatch ? locationMatch[1].trim() : null,
  };
}

function scoreChanged(previous, next) {
  if (!previous) return false;
  return (
    (next.gold !== null && previous.gold !== null && next.gold !== previous.gold) ||
    (next.level !== null && previous.level !== null && next.level !== previous.level) ||
    (next.xp !== null && previous.xp !== null && next.xp !== previous.xp)
  );
}

/**
 * Build the control API. Dependencies are injectable for smoke tests.
 */
export function createLokartaClassicControl(options = {}) {
  const term = options.term;
  const getEnqueueKey =
    options.getEnqueueKey || (() => globalThis.enqueueKey || null);
  const dismissOverlays = options.dismissOverlays || (() => {});
  const focusTerminal =
    options.focusTerminal || (() => term?.focus?.());
  const windowRef =
    options.windowRef || (typeof window !== "undefined" ? window : null);
  const documentRef =
    options.documentRef || (typeof document !== "undefined" ? document : null);
  const intervalMs = Number(options.intervalMs) || 1200;
  const bootPollMs = Number(options.bootPollMs) || 250;
  const schedule =
    options.setTimeoutFn || ((fn, ms) => globalThis.setTimeout(fn, ms));
  const cancel = options.clearTimeoutFn || ((id) => globalThis.clearTimeout(id));

  let demoRunning = false;
  let tickTimer = null;
  let bootTimer = null;
  let keyIndex = 0;
  let startedAt = 0;
  let startedEver = false;
  let lastSnapshot = null;
  let lastText = "";
  let stagnantTicks = 0;
  let hasLeftTitle = false;
  let lastSignature = null;
  let loseSignaled = false;
  let gameoverSignaled = false;

  function snapshot() {
    return parseScreenText(readScreenText(term));
  }

  function emit(type, extra = {}) {
    if (!windowRef || typeof windowRef.dispatchEvent !== "function") return;
    const detail = { v: VERSION, type, ...extra };
    try {
      const Ctor = windowRef.CustomEvent || globalThis.CustomEvent;
      windowRef.dispatchEvent(new Ctor(EVENT_NAME, { detail }));
    } catch (_err) {
      // Events must never break the game.
    }
  }

  function getState() {
    const parsed = snapshot();
    return {
      ready: Boolean(getEnqueueKey()),
      demoRunning,
      started: startedEver,
      startedAt: startedAt || null,
      updatedAt: Date.now(),
      ...parsed,
    };
  }

  function emitState(label, extra = {}) {
    const state = getState();
    emit("state", { label, ...state, ...extra });
  }

  function checkTransitions(parsed) {
    if (parsed.defeat && !loseSignaled) {
      loseSignaled = true;
      emit("lose", { label: "defeat" });
    } else if (!parsed.defeat) {
      loseSignaled = false;
    }
    if (
      lastSnapshot?.combat &&
      !parsed.combat &&
      !parsed.defeat &&
      (parsed.victory || /\bAll is quiet\b/i.test(parsed.screen))
    ) {
      emit("win", { label: "victory", gold: parsed.gold, xp: parsed.xp, level: parsed.level });
    }
    if (scoreChanged(lastSnapshot, parsed)) {
      emit("score", {
        label: "score",
        gold: parsed.gold,
        xp: parsed.xp,
        level: parsed.level,
      });
    }
    if (parsed.gameover) {
      if (!gameoverSignaled) {
        gameoverSignaled = true;
        emit("gameover", { label: "goodbye" });
      }
    } else if (parsed.title && hasLeftTitle) {
      if (!gameoverSignaled) {
        gameoverSignaled = true;
        emit("gameover", { label: "title" });
      }
    } else if (!parsed.title) {
      hasLeftTitle = true;
      gameoverSignaled = false;
    }
  }

  function noteSnapshot(parsed) {
    const signature = JSON.stringify({
      title: parsed.title,
      combat: parsed.combat,
      hp: parsed.hp,
      gold: parsed.gold,
      level: parsed.level,
      xp: parsed.xp,
      location: parsed.location,
      name: parsed.name,
      screen: parsed.screen,
    });
    if (signature !== lastSignature) {
      lastSignature = signature;
      emitState("state", parsed);
    }
    checkTransitions(parsed);
    lastSnapshot = parsed;
  }

  function tick() {
    tickTimer = null;
    if (!demoRunning) return;
    const enqueue = getEnqueueKey();
    if (typeof enqueue !== "function") {
      bootTimer = schedule(waitForRuntime, bootPollMs);
      return;
    }
    const key = DEMO_KEYS[keyIndex % DEMO_KEYS.length];
    keyIndex += 1;
    try {
      enqueue(key);
    } catch (_err) {
      stopDemo("enqueue-error");
      return;
    }
    emit("turn", { label: key, key, index: keyIndex });
    const parsed = snapshot();
    if (parsed.screen === lastText) {
      stagnantTicks += 1;
    } else {
      stagnantTicks = 0;
      lastText = parsed.screen;
    }
    if (stagnantTicks >= 8) {
      // Nudge out of nested/dead menus without touching destructive keys.
      try {
        enqueue("s");
        emit("turn", { label: "s", key: "s", reason: "unstuck" });
      } catch (_err) {
        stopDemo("enqueue-error");
        return;
      }
      stagnantTicks = 0;
    }
    noteSnapshot(parsed);
    if (demoRunning) {
      tickTimer = schedule(tick, intervalMs);
    }
  }

  function waitForRuntime() {
    bootTimer = null;
    if (!demoRunning) return;
    if (typeof getEnqueueKey() === "function") {
      tickTimer = schedule(tick, 120);
    } else {
      bootTimer = schedule(waitForRuntime, bootPollMs);
    }
  }

  function onUserInput() {
    if (!demoRunning) return;
    stopDemo("user-input");
  }

  function startDemo() {
    if (demoRunning) return;
    // Dismiss overlays before listeners can treat our own click as user input.
    try {
      dismissOverlays();
    } catch (_err) {
      // Ignore overlay errors; the game can still be driven.
    }
    try {
      focusTerminal();
    } catch (_err) {
      // Focus is best-effort.
    }
    demoRunning = true;
    startedEver = true;
    startedAt = Date.now();
    keyIndex = 0;
    lastSnapshot = null;
    lastText = "";
    stagnantTicks = 0;
    hasLeftTitle = false;
    lastSignature = null;
    loseSignaled = false;
    gameoverSignaled = false;
    emitState("demo-start", { demoRunning: true });
    if (typeof getEnqueueKey() === "function") {
      tickTimer = schedule(tick, 120);
    } else {
      bootTimer = schedule(waitForRuntime, bootPollMs);
    }
  }

  function stopDemo(reason = "stopped") {
    if (!demoRunning) return;
    demoRunning = false;
    if (tickTimer !== null) {
      cancel(tickTimer);
      tickTimer = null;
    }
    if (bootTimer !== null) {
      cancel(bootTimer);
      bootTimer = null;
    }
    emitState("demo-stop", { demoRunning: false, reason });
  }

  if (documentRef && typeof documentRef.addEventListener === "function") {
    documentRef.addEventListener("keydown", onUserInput, true);
    documentRef.addEventListener("pointerdown", onUserInput, true);
    documentRef.addEventListener("touchstart", onUserInput, {
      capture: true,
      passive: true,
    });
  }

  return { getState, startDemo, stopDemo };
}
