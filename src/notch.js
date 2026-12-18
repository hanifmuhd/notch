// Renders the usage ViewModel from Rust (view.rs) and drives the notch and its panel
// (redesign spec 5.1-5.4). Rust computes every text; this file draws rings and moves the shape.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (sel) => document.querySelector(sel);
// The Mac version has no Music, PC or Update (macOS port design).
const IS_MAC = navigator.platform.startsWith('Mac');
const notch = $('#notch');
const pill = $('#pill');
const panel = $('#panel');
const lip = $('#lip');
const lipFill = $('#lip-fill');
const glow = $('#glow');
const halo = $('#halo'); // taskbar: the capsule's blue glow while Claude works
const run = lip.querySelector('.lip__run');
const usageView = $('[data-view="usage"]');
const HOVER_INTENT = 300; // the pointer must rest this long before hover opens (spec 5.2)
const CLOSE_DELAY = 150; // hover-out grace (taskbar mode, where hover still opens the panel)
const REST_DELAY = 0; // top: the peek goes back to the lip as soon as the pointer leaves (owner)
const PEEK_MAX = 420; // a long project name in a pop is cut, not allowed to stretch the notch
const POP_GUARD = 500; // a pop ignores clicks this long, so a click aimed at the app below is not caught
const MORPH = 500; // matches the size spring in notch.css
const FLASH_MS = 6000; // a new session notice shows in the notch this long

const call = (cmd, args) => invoke(cmd, args).catch((e) => console.error(cmd, e));
const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

// ---------- small builders ----------

const el = (tag, cls, text) => {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text != null) n.textContent = text;
  return n;
};

const SVG = 'http://www.w3.org/2000/svg';
const svgEl = (tag, attrs) => {
  const n = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, v);
  return n;
};

const icon = (id, cls = 'icon') => {
  const s = svgEl('svg', { class: cls, 'aria-hidden': 'true' });
  s.append(svgEl('use', { href: '#' + id }));
  return s;
};

/**
 * The double ring: session outside, week inside (spec 5.1). `size` in px; percentages 0-100.
 * The outer ring turns amber at the alert level and solid red when full.
 */
function ring(vm, size, big = false) {
  // The dial keeps a wide centre for its text; the small ring is bolder so it reads at 20 px.
  const [ro, ri] = big ? [10.6, 8.5] : [9.6, 5.2];
  const s = svgEl('svg', { width: size, height: size, viewBox: '0 0 24 24', class: 'ring', 'aria-hidden': 'true' });
  const arc = (r, pct, cls) => {
    const c = 2 * Math.PI * r;
    s.append(svgEl('circle', { cx: 12, cy: 12, r, class: 'ring__track' }));
    if (pct > 0) {
      s.append(svgEl('circle', {
        cx: 12, cy: 12, r, class: 'ring__arc ' + cls,
        'stroke-dasharray': `${(Math.min(pct, 100) / 100) * c} ${c}`,
        transform: 'rotate(-90 12 12)',
      }));
    }
  };
  const lvl = vm.session.level;
  arc(ro, lvl === 'full' ? 100 : vm.session.used_pct, lvl === 'full' ? 'is-full' : lvl === 'alert' ? 'is-alert' : 'is-session');
  arc(ri, vm.week.used_pct, vm.week.level === 'full' ? 'is-full' : vm.week.level === 'alert' ? 'is-alert' : 'is-week');
  return s;
}

/** One ring with room for a number in its middle (layered notch design): Usage, CPU, Memory. */
function meter(pct, cls, size, width) {
  const r = (size - width) / 2, c = 2 * Math.PI * r, mid = size / 2;
  const s = svgEl('svg', { viewBox: `0 0 ${size} ${size}`, 'aria-hidden': 'true' });
  s.append(svgEl('circle', { cx: mid, cy: mid, r, class: 'meter__trk', 'stroke-width': width }));
  if (pct > 0) {
    s.append(svgEl('circle', { cx: mid, cy: mid, r, class: 'meter__val ' + cls, 'stroke-width': width,
      'stroke-dasharray': `${(Math.min(pct, 100) / 100) * c} ${c}`, transform: `rotate(-90 ${mid} ${mid})` }));
  }
  return s;
}

// ---------- state ----------

let lastVm = null;
let flash = null; // { text, icon, prayer }: a session notice or a prayer banner shown in the closed notch
let flashTimer;
let moon = false; // a prayer banner ran out while the notch was closed; a small moon stays until it is opened
// Top of screen: the amber glow under the lip stays until the panel is opened (tiny notch spec).
let glowNeeds = false; // a session asked for you
let jumpOnClick = false; // the first click after Claude asks goes to its window, not the panel
let glowWas = false;
let animateOn = true; // the "Animate while Claude works" switch
let movable = false; // the "Let me move the notch" switch
let keepPeek = false; // the "Always show usage" switch: at the top the numbers stay instead of the lip
let tasksOn = null; // task alerts switch, read lazily (it may take seconds over WSL)

/** "now" under a minute, then "2m", then "1h". */
const ageText = (sinceMs) => {
  const mins = Math.floor((Date.now() - sinceMs) / 60000);
  return mins < 1 ? 'now' : mins < 60 ? `${mins}m` : `${Math.floor(mins / 60)}h`;
};

const LEVEL = { normal: '', alert: 'is-alert', full: 'is-full' };
const hasNumbers = (vm) => !['no_claude', 'logged_out', 'no_data'].includes(vm.pill);

// ---------- closed notch: rings and % on the left ear, countdown on the right ----------

// In the taskbar the glow round the capsule splits from its middle while a session works;
// with motion off a still blue dot on the ring's corner says it instead.
const working = (vm) => (vm.mode !== 'top' || keepPeek) && vm.pod && vm.pod.status === 'working' && !(animateOn && !reduced());
function pillRing(vm) {
  const r = ring(vm, 20);
  if (working(vm)) r.append(svgEl('circle', { cx: 19.6, cy: 4.4, r: 3.8, class: 'ring__busy' }));
  return r;
}

function renderPill(vm) {
  notch.classList.toggle('is-stale', vm.pill === 'stale'); // old numbers look old (greyed when it cannot refresh)
  const left = el('span', 'ear ear--left');
  const right = el('span', 'ear ear--right');
  if (vm.mode === 'taskbar_mini') {
    // tight taskbar: rings only (a moon during a prayer banner); the label below still says it all
    left.append((flash && flash.prayer) || moon ? icon('i-moon', 'icon is-prayer') : pillRing(vm));
  } else if (flash) {
    const text = flash.prayer && vm.mode !== 'top' ? flash.short : flash.text; // the capsule is capped at 172 px
    left.append(icon(flash.icon, flash.prayer ? 'icon is-prayer' : 'icon is-alert'), el('span', 'ear__flash' + (flash.prayer ? ' is-prayer' : ''), text));
  } else if (!hasNumbers(vm)) {
    const msg = vm.pill === 'no_claude' ? 'Install Claude Code to see your limits'
      : vm.pill === 'logged_out' ? 'Log in to Claude Code' : vm.refreshing ? 'Updating…'
      : vm.problem ? 'Claude Code gave no reading' : 'No reading yet';
    left.append(el('span', 'ear__muted', msg));
  } else {
    const s = vm.session;
    left.append(pillRing(vm));
    if (s.level !== 'normal') left.append(icon('i-alert', 'icon ' + LEVEL[s.level])); // not colour alone (WCAG 1.4.1)
    left.append(el('span', 'ear__pct ' + LEVEL[s.level], s.value_text));
    if (vm.mode === 'top') { // the week in its ring's blue; the taskbar capsule has no room
      const w = vm.week;
      left.append(el('span', 'ear__week ' + LEVEL[w.level], w.value_text)); // the pill's label says "week"
    }
    if (vm.pill === 'full' && vm.pill_text) right.append(el('span', 'ear__count is-full', vm.pill_text));
    else if (vm.pill === 'stale') right.append(el('span', 'ear__muted', vm.updated_text.replace(/^As of /, 'as of ')));
    else right.append(el('span', 'ear__count', s.countdown_text));
    if (vm.attention > 0) {
      const b = el('span', 'ear__bell');
      b.append(icon('i-bell'), el('span', null, String(vm.attention)),
        el('span', 'sr-only', vm.attention === 1 ? ' session needs a look' : ' sessions need a look'));
      right.append(b);
    }
    if (moon) right.append(icon('i-moon', 'icon ear__moon'));
  }
  pill.replaceChildren(left, right, lip);
  // The peek's natural width, so CSS can spring between it and the lip. Measured with the ears
  // at full size; only past PEEK_MAX may they shrink (the pop text then ends in an ellipsis).
  pill.classList.remove('is-capped');
  const ears = left.offsetWidth + (right.childElementCount ? 18 + right.offsetWidth : 0);
  const natural = Math.max(196, ears + 28);
  pill.classList.toggle('is-capped', natural > PEEK_MAX);
  notch.style.setProperty('--peek-w', Math.min(PEEK_MAX, natural) + 'px');
  pill.classList.toggle('is-quiet', !flash && (!hasNumbers(vm) || vm.pill === 'stale'));
  // Screen readers get the whole closed state in one label.
  pill.setAttribute('aria-label', (flash && flash.text) || (hasNumbers(vm)
    ? `Claude usage: session ${vm.session.value_text}, ${vm.session.span_text || vm.session.countdown_text}; week ${vm.week.value_text}${sessionsSaid(vm)}${moon ? '; a prayer alert is waiting' : ''}${vm.capture ? '; ' + vm.capture.text : ''}`
    : left.textContent + sessionsSaid(vm)));
}

/** The sessions part of the label: the lip and the bell show it, so the label must say it too. */
function sessionsSaid(vm) {
  const pod = vm.pod;
  const now = !pod ? '' : pod.status === 'needs_you' ? `; ${pod.project} needs you` : pod.status === 'working' ? `; ${pod.project} is working` : '';
  const look = vm.attention > 0 ? `; ${vm.attention} ${vm.attention === 1 ? 'session needs' : 'sessions need'} a look` : '';
  return now + look;
}

// ---------- the resting lip: its usage line (tiny notch spec) ----------

function renderLip(vm) {
  const l = lineOf(vm);
  lip.hidden = false;
  lip.classList.toggle('is-none', l.hidden); // no numbers: a dashed line, not the amber glow (that means "needs you")
  lipFill.style.setProperty('--fill', l.pct / 100);
  lipFill.className = 'lip__fill ' + LEVEL[l.level] + (l.stale ? ' is-stale' : '');
  setWorking(shown && !l.hidden && !!vm.pod && vm.pod.status === 'working'); // top and taskbar
}

// The lip's light (tiny notch spec, ideas A to C): short one-shot animations on transform and
// opacity only, which the compositor plays without redrawing the page.
const SPLIT = [{ transform: 'scaleX(.02)', opacity: 1 }, { transform: 'scaleX(1)', opacity: 1, offset: 0.6 }, { transform: 'scaleX(1)', opacity: 0 }];
const PULL = [{ transform: 'scaleX(1)', opacity: 0 }, { opacity: 1, offset: 0.15 }, { transform: 'scaleX(.04)', opacity: 1, offset: 0.75 }, { transform: 'scaleX(.04)', opacity: 0 }];
const CLOSE = [{ transform: 'scaleX(1)', opacity: 1 }, { transform: 'scaleX(0)', opacity: 1, offset: 0.8 }, { transform: 'scaleX(0)', opacity: 0 }];
// The capsule's glow starts as a soft oval, not a sliver: a squeezed shadow would read as a hard bar.
const HALO = [{ transform: 'scaleX(.25)', opacity: 0 }, { transform: 'scaleX(.55)', opacity: 1, offset: 0.25 }, { transform: 'scaleX(1)', opacity: 1, offset: 0.6 }, { transform: 'scaleX(1)', opacity: 0 }];
const HOP = [{ transform: 'scale(1)' }, { transform: 'scale(1.06, 1.75)', offset: 0.35 }, { transform: 'scale(1)' }];
let splitTimer = null;
let shown = true; // false while Rust hides the window (Show notch off, a full-screen app)
let afterPop = null; // 'needs' or 'finished': played on the lip once the pop has gone back to it

let oneShotUntil = 0; // a pull-in or finished light is playing: Split waits for it

function light(color, frames, opts) {
  run.getAnimations().forEach((a) => a.cancel()); // one light at a time, in its own colour
  run.style.background = color;
  run.animate(frames, opts);
}

const SPLIT_MS = 1400; // slower spread from the middle to both ends (owner: 0.9 s looked too fast)
const SPLIT_EVERY = 1500; // a new run every 1.5 s, with a short pause between (owner)

function split() {
  const opts = { duration: SPLIT_MS, easing: 'cubic-bezier(.3,0,.2,1)' };
  if (!isTop()) { if (!isOpen) halo.animate(HALO, opts); return; } // the glow round the capsule splits
  const lineShows = notch.classList.contains('is-rest') || notch.classList.contains('is-keep');
  if (lineShows && Date.now() >= oneShotUntil) light('var(--week)', SPLIT, opts);
}

/** Split every 1.5 s while a session works, or a still blue line when motion is off. */
function setWorking(on) {
  const move = on && animateOn && !reduced();
  lip.classList.toggle('is-still', on && !move);
  if (move && !splitTimer) { split(); splitTimer = setInterval(split, SPLIT_EVERY); }
  if (!move && splitTimer) { clearInterval(splitTimer); splitTimer = null; }
}

/** Needs you: amber light pulls in three times. Finished: one hop and a cream light closing in. */
function playLip(kind) {
  if (reduced() || !notch.classList.contains('is-rest')) return;
  oneShotUntil = Date.now() + (kind === 'needs' ? 3300 : 700);
  if (kind === 'needs') light('var(--alert)', PULL, { duration: 1100, iterations: 3, easing: 'cubic-bezier(.4,0,.2,1)' });
  if (kind === 'finished') {
    pill.animate(HOP, { duration: 650, easing: 'cubic-bezier(.34,1.4,.55,1)' });
    light('var(--session)', CLOSE, { duration: 700, easing: 'ease-out' });
  }
}

// ---------- open panel ----------

/** Session and Week, each a ring with its % and when it resets (layered notch design). */
function renderUsage(vm) {
  const show = hasNumbers(vm);
  $('#lines').hidden = !show;
  if (!show) return;
  for (const [key, lv] of [['session', vm.session], ['week', vm.week]]) {
    const tile = $(`[data-line="${key}"]`);
    const lvl = lv.level === 'normal' ? (key === 'week' ? 'is-week' : '') : LEVEL[lv.level];
    const pct = el('b', LEVEL[lv.level], lv.value_text);
    tile.querySelector('.w__ring').replaceChildren(meter(lv.level === 'full' ? 100 : lv.used_pct, lvl, 76, 7), pct);
    const c = lv.countdown_text;
    tile.querySelector('.w__sub').textContent = key === 'session' && lv.level === 'full' ? (vm.pill_text || '')
      : c === 'ready' ? 'Ready' : c === 'now' ? 'Resets now' : lv.span_text ? `Resets ${lv.span_text}` : lv.reset_text;
  }
  $('[data-line="week"] .w__more').textContent = vm.week.pace_text ? vm.week.pace_text.replace('of time', 'of the week') : '';
  // the week has its own sentence below, so this one says only the session's
  const runs = $('#runs');
  runs.replaceChildren(icon('i-alert'), vm.session.runs_out_text || '');
  runs.hidden = !vm.session.runs_out_text;
}

// ---------- the Usage page's week: one bar per day and where the week ends (spec 5.2, 5.3) ----------

const HIST = { w: 328, base: 96, plot: 56, barW: 28 };
const EVEN_PACE = 100 / 7;
const pctText = (p) => `${Math.round(p)}%`;

function renderHistory(vm) {
  const h = hasNumbers(vm) ? vm.history : null;
  $('#hist').hidden = !h;
  if (!h) return;
  const say = $('#hist-say');
  say.className = 'hist__say is-' + h.tone;
  const words = el('span'); // one flex item, so the highlight stays inside the sentence
  if (h.highlight && h.sentence.includes(h.highlight)) {
    const [before, after] = h.sentence.split(h.highlight);
    words.append(before, el('b', null, h.highlight), after);
  } else words.textContent = h.sentence;
  say.replaceChildren(...(h.tone === 'alert' || h.tone === 'full' ? [icon('i-alert')] : []), words);
  $('#hist-chart').replaceChildren(historyChart(h));
}

function historyChart(h) {
  const n = h.bars.length;
  const col = HIST.w / n;
  const barW = Math.min(HIST.barW, col - 9);
  const height = HIST.base + 22;
  const y = (pct) => HIST.base - (HIST.plot * pct) / h.top;
  const before = h.bars.findIndex((b) => b.pct != null); // days before the history began are not read out
  const spoken = h.bars.filter((b, i) => b.kind !== 'future' && (before < 0 || i >= before)).map((b) => {
    const who = b.kind === 'today' ? 'today' : b.name;
    if (b.pct == null) return `${who} no reading`;
    return `${who} ${pctText(b.pct)}${b.kind === 'today' ? ' so far' : ''}${b.with_off ? ' including days with no reading' : ''}`;
  });
  const svg = svgEl('svg', { width: HIST.w, height, viewBox: `0 0 ${HIST.w} ${height}`, class: 'hist__chart', role: 'img',
    'aria-label': `Week used per day: ${spoken.join(', ')}` });
  svg.append(svgEl('line', { x1: 0, y1: HIST.base + 0.5, x2: HIST.w, y2: HIST.base + 0.5, class: 'hist__base' }));
  const paceY = Math.round(y(EVEN_PACE)) + 0.5;
  svg.append(svgEl('line', { x1: 0, y1: paceY, x2: HIST.w, y2: paceY, class: 'hist__pace' }));
  // Days before the history's first reading were never recorded: blank, not "no data".
  const firstSeen = h.bars.findIndex((b) => b.pct != null);
  h.bars.forEach((b, i) => {
    const mid = col * (i + 0.5);
    const x = mid - barW / 2;
    if (b.kind === 'future') {
      svg.append(svgEl('rect', { x: x + 0.5, y: HIST.base - 18.5, width: barW - 1, height: 18, rx: 4, class: 'hist__future' }));
    } else if (b.kind === 'missing' && i > firstSeen) {
      // no reading that day: say so in its own column; the next bar holds its use
      const o = svgEl('text', { x: mid, y: HIST.base - 6, 'text-anchor': 'middle', class: 'hist__axis is-off' });
      o.textContent = 'no data';
      svg.append(o);
    } else if (b.pct != null) {
      const top = Math.min(y(b.pct), HIST.base - 2); // a quiet day still shows as a sliver
      const r = Math.min(4, (HIST.base - top) / 2);
      svg.append(svgEl('path', {
        d: `M${x} ${HIST.base}V${top + r}a${r} ${r} 0 0 1 ${r} ${-r}h${barW - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}V${HIST.base}z`,
        class: 'hist__bar' + (b.kind === 'today' ? ' is-today' : '') + (b.with_off ? ' is-off' : ''),
      }));
      if (i === h.peak) {
        const t = svgEl('text', { x: mid, y: top - 6, 'text-anchor': 'middle', class: 'hist__peak' });
        t.textContent = pctText(b.pct);
        svg.append(t);
      }
    }
    const day = svgEl('text', { x: mid, y: HIST.base + 16, 'text-anchor': 'middle', class: 'hist__axis' + (b.kind === 'today' ? ' is-today' : '') });
    day.textContent = b.label;
    svg.append(day);
    // the whole column answers the pointer with a plain tooltip
    const hit = svgEl('rect', { x: col * i, y: 0, width: col, height: HIST.base, class: 'hist__hit' });
    const tip = svgEl('title', {});
    tip.textContent = b.kind === 'future' ? `${b.name}: still to come`
      : b.pct == null ? `${b.name}: ${i < firstSeen ? 'before the notch kept history' : 'no reading that day'}`
      : `${b.kind === 'today' ? 'Today' : b.name}: ${pctText(b.pct)} of the week${b.kind === 'today' ? ' so far' : ''}${b.with_off ? ' (includes days with no reading)' : ''}`;
    hit.append(tip);
    svg.append(hit);
  });
  // drawn last, with a black halo, so a tall bar never hides it
  const pace = svgEl('text', { x: HIST.w, y: paceY - 5, 'text-anchor': 'end', class: 'hist__axis hist__pace-label' });
  pace.textContent = 'even pace 14%/day';
  svg.append(pace);
  return svg;
}

/** This session's share of tokens by project (session by project design): up to four plus Others. */
function renderProjects(vm) {
  const rows = hasNumbers(vm) ? vm.projects : null;
  $('#byproj').hidden = !rows;
  if (!rows) return;
  $('#byproj-list').replaceChildren(...rows.map((p) => {
    const li = el('li', 'byproj__row' + (p.name === 'Others' ? ' is-others' : ''));
    const bar = el('span', 'byproj__bar');
    bar.setAttribute('aria-hidden', 'true');
    const fill = el('i');
    fill.style.width = p.pct + '%';
    bar.append(fill);
    li.append(el('span', 'byproj__name', p.name), bar, el('span', 'byproj__pct', `${p.pct}%`));
    return li;
  }));
}

let sessionsKey = '';

function renderSessions(vm) {
  const rows = vm.sessions || [];
  const off = tasksOn === false;
  $('#sessions').hidden = rows.length === 0 && !off;
  $('#sessions-none').hidden = rows.length > 0 || off;
  // Claude's tool events arrive every few seconds without changing the rows: rebuilding them each
  // time would drop keyboard focus and swallow a click that straddles the rebuild.
  const key = JSON.stringify(rows.map((r) => [r.id, r.status, r.can_jump, r.project, ageText(r.since_ms)]));
  if (key === sessionsKey) return;
  sessionsKey = key;
  $('#session-list').replaceChildren(...rows.map((r) => {
    const li = el('li');
    const label = { needs_you: 'Needs you', working: 'Working', finished: 'Finished', idle: 'Idle' }[r.status] || r.status;
    const project = r.project || 'Claude';
    const age = ageText(r.since_ms);
    const needs = r.status === 'needs_you';
    const jump = () => call('jump_session', { id: r.id }).then((ok) => {
      if (ok === false && lastVm) { r.can_jump = false; renderSessions(lastVm); } // the window is gone
    });
    // With a window noted for it, the session's layer brings that window forward (jump spec);
    // the one that needs you gets its own button instead, so the click is plain to see.
    const whole = r.can_jump && !needs;
    const tile = el(whole ? 'button' : 'div', 'tile ss is-' + r.status.replace('_', '-'));
    const chip = el('span', 'chip' + (needs ? ' chip--amber' : r.status === 'working' ? ' chip--blue' : ''));
    if (r.status === 'working') chip.append(el('i', 'ss__live'));
    chip.append(label);
    const name = el('span', 'ss__name', project);
    if (whole) {
      tile.type = 'button';
      name.append(icon('i-jump')); // says the layer opens something
      // starts with what is shown (WCAG 2.5.3), then says what a click does
      tile.setAttribute('aria-label', `${project}, ${label}, ${age}. Bring its window to the front`);
      tile.addEventListener('click', jump);
    }
    const main = el('span', 'ss__main');
    main.append(name, chip);
    tile.append(main, el('span', 'ss__age', age === 'now' ? 'Just now' : `${age} ago`));
    if (r.can_jump && needs) {
      const go = el('button', 'ss__jump', 'Jump to it');
      go.type = 'button';
      go.setAttribute('aria-label', `Jump to it, ${project}`); // starts with the words shown (WCAG 2.5.3)
      go.append(icon('i-jump'));
      go.addEventListener('click', jump);
      tile.append(go);
    }
    li.append(tile);
    return li;
  }));
}

// The day as an arc from Subuh to Isyak (layered notch design): a marker over each time below,
// filled once it has passed, and a sun where the day is now. 328 is the layer's inner width.
const ARC = { x0: 32.8, step: 65.6, y: 80, top: -6 };
function drawArc(p) {
  const x2 = ARC.x0 + 4 * ARC.step, xc = (ARC.x0 + x2) / 2;
  const at = (t) => [ARC.x0 + t * (x2 - ARC.x0), (1 - t) ** 2 * ARC.y + 2 * t * (1 - t) * ARC.top + t * t * ARC.y];
  const next = p.times.findIndex(([, , st]) => st === 'next');
  // between the prayer before the next one and it; before Subuh at the start; after Isyak at the end
  const t = next < 0 ? 1 : next === 0 ? 0 : Math.min(Math.max((next - 1 + p.progress_pct / 100) / 4, 0), 1);
  const [bx, by] = at(t);
  const q0 = [ARC.x0 + t * (xc - ARC.x0), ARC.y + t * (ARC.top - ARC.y)]; // the arc cut at t (de Casteljau)
  const svg = $('#prayer-arc');
  svg.replaceChildren(svgEl('path', { class: 'arc__rest', d: `M${ARC.x0} ${ARC.y} Q${xc} ${ARC.top} ${x2} ${ARC.y}` }));
  if (t > 0) svg.append(svgEl('path', { class: 'arc__done', d: `M${ARC.x0} ${ARC.y} Q${q0[0]} ${q0[1]} ${bx} ${by}` }));
  p.times.forEach(([, , st], k) => {
    const [x, y] = at(k / 4);
    svg.append(svgEl('circle', { cx: x, cy: y, r: 5, class: 'arc__m is-' + st }));
  });
  svg.append(svgEl('circle', { cx: bx, cy: by, r: 7, class: 'arc__sun' }));
}

function renderPrayer(vm) {
  const p = vm.prayer;
  $('#prayer').hidden = !p;
  if (!p) return;
  $('#prayer-place').textContent = `${p.place}, JAKIM times`; // the tab already says Prayer
  $('#prayer-note').textContent = p.note || '';
  $('#prayer-note').hidden = !p.note;
  $('#prayer-off').hidden = !p.unavailable;
  $('#prayer-body').hidden = p.unavailable;
  if (p.unavailable) return;
  $('#prayer-name').textContent = p.next_name;
  $('#prayer-time').textContent = p.next_time;
  $('#prayer-in').textContent = p.next_in;
  drawArc(p);
  $('#prayer-times').replaceChildren(...p.times.map(([name, time, state]) => {
    const li = el('li', 'is-' + state, name);
    li.append(' ', el('b', null, time)); // the space keeps "Subuh 05:48" two words for screen readers
    if (state === 'next') li.setAttribute('aria-current', 'time');
    return li;
  }));
}

// ---------- pages: Usage, Prayer, Sessions (usage history spec 5.4) ----------

const tabs = $('#tabs');
let page = 'usage'; // the page shown, and the one the next open returns to

function renderPages(vm) {
  const pages = pagesOf(vm, tasksOn, CLIP, IS_MAC);
  if (!pages.includes(page)) page = 'usage';
  tabs.hidden = pages.length < 2; // one page needs no names
  tabs.classList.toggle('is-tight', pages.length >= 5);
  for (const t of tabs.querySelectorAll('[role="tab"]')) {
    const on = t.dataset.page === page;
    t.hidden = !pages.includes(t.dataset.page);
    t.setAttribute('aria-selected', String(on));
    t.tabIndex = on ? 0 : -1;
  }
  for (const p of document.querySelectorAll('.page')) p.hidden = p.dataset.page !== page;
  $('#updated').hidden = $('#refresh').hidden = page !== 'usage'; // usage's own time and refresh
  syncAsks();
}

// ---------- PC page (PC page design): sampled only while it is open ----------

let pcTimer = null;
const perSec = (b) => (b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB/s` : `${Math.round(b / 1e3)} kB/s`);

const netSeen = []; // the last 30 download speeds (one a 2 s ask): the line on the PC page
function renderPc(v) {
  const b = v.battery;
  $('#pc-battery').hidden = !b;
  if (b) {
    $('#pc-batt-pct').textContent = `${b.pct}%`;
    $('#pc-batt-text').textContent = b.text;
    $('#pc-batt-bar').style.width = b.pct + '%';
    $('#pc-battery').classList.toggle('is-low', b.low);
    $('#pc-battery').setAttribute('aria-label', `Battery ${b.pct}%`);
  }
  for (const [id, val] of [['cpu', v.cpu], ['mem', v.memory]]) {
    $(`#pc-${id}`).textContent = val == null ? '…' : `${val}%`;
    $(`#pc-${id}-ring`).replaceChildren(meter(val || 0, val >= 90 ? 'is-alert' : 'is-week', 64, 6));
  }
  $('#pc-down').textContent = v.down == null ? '…' : `↓ ${perSec(v.down)}`;
  $('#pc-up').textContent = v.up == null ? '' : `↑ ${perSec(v.up)}`;
  $('#pc-down').closest('section').setAttribute('aria-label', v.down == null ? 'Network: measuring' : `Network: down ${perSec(v.down)}, up ${perSec(v.up)}`);
  if (v.down != null) {
    netSeen.push(v.down);
    if (netSeen.length > 30) netSeen.shift();
  }
  const top = Math.max(...netSeen, 100e3) * 1.2; // a quiet line stays low, a steady one under the top
  $('#pc-spark path').setAttribute('d', netSeen.length < 2 ? ''
    : netSeen.map((d, k) => `${k ? 'L' : 'M'}${(k / 29) * 130} ${36 - (d / top) * 34}`).join(''));
}

/** One ask at a time (a player that hangs must not pile asks up); an ask made while one runs
 *  (after a button press) runs once more when it returns. */
function asker(cmd, render, fail) {
  let busy = false, again = false;
  const tick = () => {
    if (busy) { again = true; return; }
    busy = true;
    invoke(cmd).then(render, fail).catch(() => {}).finally(() => {
      busy = false;
      if (again) { again = false; tick(); }
    });
  };
  return tick;
}
const pcTick = asker('pc_stats', renderPc);
const musicTick = asker('media_now', (m) => renderMedia(m));

// ---------- Clipboard page: Windows' clipboard history, read only while the page is open ----------

const CLIP = navigator.platform.startsWith('Win'); // only Windows keeps a clipboard history Notch can read
let clipTimer = null, clipKey = '', clipCopied = null, clipLast = [null, null];
const clipPics = new Map(); // picture id -> preview data URL ('' if it could not be read); only for the listed pictures
const clipTick = asker('clip_history', (items) => renderClips(items, null), (e) => renderClips(null, String(e)));

function renderClips(items, why) {
  clipLast = [items, why];
  const ids = new Set((items || []).map((c) => c.id));
  for (const id of clipPics.keys()) if (!ids.has(id)) clipPics.delete(id);
  const key = JSON.stringify([items, why, clipCopied, [...clipPics].map(([id, u]) => id + (u === undefined ? '?' : !!u))]); // a preview that failed redraws too
  if (key === clipKey) { // unchanged: keep the rows, and the focus on one of them; only the ages move on
    for (const c of items || []) {
      const t = $('#clip-list').querySelector(`[data-id="${CSS.escape(c.id)}"] .clip__t`);
      if (t && c.ms) t.textContent = ageText(c.ms);
    }
    return;
  }
  clipKey = key;
  const list = $('#clip-list'), none = $('#clip-none');
  const focused = list.contains(document.activeElement) ? document.activeElement.dataset.id : null;
  list.replaceChildren(...(items || []).map((c) => {
    const b = el('button', 'tile clip' + (c.id === clipCopied ? ' is-copied' : ''));
    b.type = 'button';
    b.dataset.id = c.id;
    if (c.pic) b.append(clipPicture(c.id));
    else {
      const [main, rest] = clipParts(c.text);
      const body = el('span', 'clip__body');
      body.append(el('b', null, main));
      if (rest) body.append(el('span', null, rest));
      b.append(body);
    }
    if (c.id === clipCopied) {
      const done = el('span', 'clip__done');
      done.append(icon('i-check'), 'Copied');
      b.append(done);
    } else if (c.ms) b.append(el('span', 'clip__t', ageText(c.ms)));
    b.addEventListener('click', () => copyClip(c.id));
    const li = el('li');
    li.append(b);
    return li;
  }));
  if (focused) (list.querySelector(`[data-id="${CSS.escape(focused)}"]`) || list.querySelector('.clip') || $('#tab-clip')).focus({ preventScroll: true });
  none.hidden = !!(items && items.length);
  none.textContent = why === 'off' ? 'Clipboard history is off. Turn it on in Windows Settings, System, Clipboard.'
    : why ? "Couldn't read the clipboard history." : 'Nothing copied yet. Text you copy shows here.';
  fitPanel();
  reportHits();
}

/** A picture's preview: asked once, a grey box until it comes, "Picture" if it can't be read. */
function clipPicture(id) {
  const box = el('span', 'clip__pic');
  box.append(el('span', 'sr-only', 'Picture'));
  const url = clipPics.get(id);
  if (url) {
    const img = el('img');
    img.alt = '';
    img.src = url;
    box.append(img);
  } else if (url === '') {
    box.classList.add('is-none');
    box.firstChild.className = '';
  } else if (!clipPics.has(id)) { // not asked yet (undefined: on its way)
    clipPics.set(id, undefined);
    invoke('clip_picture', { id }).then((u) => u, () => '').then((u) => {
      if (!clipPics.has(id)) return; // gone from the list meanwhile
      clipPics.set(id, u);
      renderClips(...clipLast);
    });
  }
  return box;
}

/** A click copies the item; the owner pastes it where they choose with Ctrl+V (clipboard design). */
function copyClip(id) {
  invoke('clip_copy', { id }).then(() => {
    clipCopied = id;
    announce('Copied. Press Ctrl+V to paste.');
    clipTick();
    setTimeout(() => { if (clipCopied === id) { clipCopied = null; clipTick(); } }, 1500);
  }, (e) => {
    console.error('clip_copy', e);
    announce("Couldn't copy that. It may have been cleared.");
    clipTick();
  });
}
let musicTimer = null;
const lyricsTick = asker('lyrics_now', (a) => renderLyrics(a));
let lyricsTimer = null;

/** Asks Windows every 2 s while the PC or Music page is open, and not at all otherwise. */
function syncAsks() {
  const pc = isOpen && page === 'pc';
  if (pc && !pcTimer) {
    pcTick();
    pcTimer = setInterval(pcTick, 2000);
  } else if (!pc && pcTimer) {
    clearInterval(pcTimer);
    pcTimer = null;
    netSeen.length = 0; // the next open starts a fresh line, not one joined across the gap
  }
  const clip = isOpen && page === 'clip';
  if (clip && !clipTimer) {
    clipTick();
    clipTimer = setInterval(clipTick, 2000);
  } else if (!clip && clipTimer) {
    clearInterval(clipTimer);
    clipTimer = null;
  }
  const music = isOpen && page === 'music';
  if (music && !musicTimer) {
    musicTick();
    musicTimer = setInterval(musicTick, 2000);
  } else if (!music && musicTimer) {
    clearInterval(musicTimer);
    musicTimer = null;
  }
  const lyr = lyricsWanted();
  if (lyr && !lyricsTimer) {
    lyricsTick();
    lyricsTimer = setInterval(lyricsTick, 2000);
  } else if (!lyr && lyricsTimer) {
    clearInterval(lyricsTimer);
    lyricsTimer = null;
    lyricsAnswer = lyricsClock = null; // stale by the time the words come back
  }
  showLine();
  const beat = beatOn && !isOpen && shown;
  if (beat && !beatTimer) {
    beatTick();
    beatTimer = setInterval(beatTick, 2000);
  } else if (!beat && beatTimer) {
    clearInterval(beatTimer);
    beatTimer = null;
  }
  syncBeat();
}

// ---------- the beat glow (beat glow design) ----------

let beatOn = false; // Music > Glow with the music, Windows only
let beatLoud = false; // Follows: Loudness rather than Beat
let beatTimer = null;
let beatPlaying = false; // the player, asked every 2 s while the glow could show
let beatArt = null;
let beatListening = false;
const beatTick = asker('media_now', (m) => {
  beatPlaying = !!(m && m.playing);
  if (m && m.art_id !== beatArt) {
    beatArt = m.art_id;
    if (!beatArt) notch.style.removeProperty('--beat-tint');
    else invoke('media_art').then((url) => {
      if (!url || beatArt !== m.art_id) return;
      const img = new Image();
      img.onload = () => { if (beatArt === m.art_id) setTint(notch, '--beat-tint', img); };
      img.src = url;
    }).catch(() => {});
  }
  syncBeat();
});

/** Starts or stops listening; asks again each tick while it should listen, which restarts a
 *  listener that died (new speakers). The glow goes dark the moment listening stops. */
function syncBeat() {
  const on = beatListen({ on: beatOn, open: isOpen, shown, reduced: reduced(), playing: beatPlaying });
  if (on) invoke('beat_listen', { on: true, loud: beatLoud }).catch(() => {});
  else if (beatListening) {
    invoke('beat_listen', { on: false, loud: beatLoud }).catch(() => {});
    glow.style.setProperty('--beat', '0');
  }
  if (on !== beatListening) { beatListening = on; setGlow(); }
}

// ---------- Lyrics under the notch (lyrics design) ----------

const lyricsEl = $('#lyrics');
let lyricsOn = false; // the Lyrics > Show lyrics switch
let lyricsAnswer = null; // the last { song, playing, pos_ms, lines_id }, or null
let lyricsClock = null;
let lyricsLines = [];
let lyricsId = 0;
let lineTimer = null;
let lineShown = '';

/** Asked only while the words could show: switch on, notch shown, at the top, panel closed. */
const lyricsWanted = () => lyricsOn && shown && (!isOpen || page === 'music'); // closed: under the notch, or above the taskbar capsule

async function renderLyrics(a) {
  lyricsAnswer = a;
  lyricsClock = a ? clockNext(lyricsClock, a, Date.now()) : null;
  const id = a ? a.lines_id : 0;
  if (id !== lyricsId) {
    // a failed ask leaves the id unchanged, so the next answer asks again
    const lines = id ? await invoke('lyrics_lines').catch(() => null) : [];
    if (lines) { lyricsId = id; lyricsLines = lines; }
  }
  showLine();
}

/** Puts the line sung now and the next one under the notch, and wakes at the next line's start. */
const lyrNow = lyricsEl.querySelector('.lyrics__now');
const lyrNext = lyricsEl.querySelector('.lyrics__next');
const lyrDots = [...lyricsEl.querySelectorAll('.lyrics__dots i')];

/** The break's three dots light one after another, the third just as the words return
 *  (lyric dots design). Reduced motion: they stay still. */
function fillDots(gap, ms) {
  const third = (gap.to - gap.from) / 3;
  lyrDots.forEach((d, k) => {
    for (const a of d.getAnimations()) a.cancel();
    if (!reduced()) {
      d.animate([{ opacity: 0.28, transform: 'scale(.8)' }, { opacity: 1, transform: 'scale(1)' }],
        { duration: third, delay: k * third - (ms - gap.from), fill: 'both', easing: 'ease-in-out' });
    }
  });
}

function showLine() {
  clearTimeout(lineTimer);
  const a = lyricsAnswer;
  const t = Date.now();
  const ok = lyricsWanted() && a && a.playing && a.lines_id === lyricsId && isFresh(lyricsClock, t);
  const ms = ok ? clockMs(lyricsClock, t) : 0;
  const i = ok ? lineAt(lyricsLines, ms) : -1;
  const now = i >= 0 ? lyricsLines[i].text : '';
  const gap = ok && !now ? breakAt(lyricsLines, ms) : null; // a long break or the intro: three dots
  // the open Music page shows the words in its layer; the closed notch under itself
  const inPage = isOpen;
  lyricsEl.classList.toggle('is-on', !inPage && !!(now || gap)); // a short pause or the end hides the box
  lyricsEl.classList.toggle('is-break', !inPage && !!gap);
  // In the open Music page the words' layer stays while this song has words, through pauses and
  // breaks, so the buttons below never move under the pointer; a break shows "…" over the next line.
  const mu = $('#mu-lyr');
  const had = mu.hidden;
  mu.hidden = !(inPage && lyricsWanted() && lyricsLines.length > 0 && !$('#pc-media').hidden);
  if (had !== mu.hidden && isOpen) fitPanel(); // the words in the layer make it taller
  if (!mu.hidden) {
    if (now) mu.firstChild.textContent = now;
    else if (gap || !mu.firstChild.textContent) mu.firstChild.textContent = '…';
    if (now || gap) mu.lastChild.textContent = (lyricsLines[i + 1] || {}).text || '';
  }
  const key = inPage ? '' : now ? `${lyricsId}:${i}` : gap ? `${lyricsId}:b${gap.from}` : '';
  if (key !== lineShown) {
    lineShown = key; // '' while hidden, so a break shown again after a pause restarts its dots in step
    const upNext = (lyricsLines[i + 1] || {}).text || '';
    if (now) {
      lyrNow.textContent = now;
      lyrNext.textContent = upNext;
      if (!reduced()) lyrNow.animate([{ opacity: 0.35 }, { opacity: 1 }], { duration: 200, easing: 'ease-out' });
    } else if (gap) {
      lyrNext.textContent = upNext;
      fillDots(gap, ms);
    }
  }
  const next = ok ? lyricsLines[i + 1] : null;
  if (next) lineTimer = setTimeout(showLine, Math.max(50, next.ms - ms));
}

// ---------- Now playing (now playing design) ----------

let media = null; // the last answer
let playHold = null; // after play/pause: { playing, until }, players report the old state for a moment
let artId = 0;

function renderMedia(m) {
  // Right after play/pause, the button shows what was pressed until the player agrees.
  if (m && playHold && Date.now() < playHold.until && m.playing !== playHold.playing) m = { ...m, playing: playHold.playing };
  const sec = $('#pc-media');
  const none = $('#music-none');
  const changed = sec.hidden !== !m || none.hidden !== !!m;
  sec.hidden = !m;
  none.hidden = !!m; // shown once an answer says nothing plays
  if (!m && navigator.platform.startsWith('Linux')) none.textContent = 'Nothing playing. Music from Spotify, or from a browser tab such as YouTube Music, shows here.';
  media = m;
  if (m) {
    $('#pc-media-state').textContent = m.playing ? m.app : `Paused · ${m.app}`;
    // where the song is: from the player's 2 s answer, so it steps rather than glides
    const known = m.pos_ms != null && m.len_ms > 0;
    if ($('#mu-pos').hidden === known) { $('#mu-pos').hidden = !known; fitPanel(); }
    if (known) {
      const mmss = (ms) => `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, '0')}`;
      $('#mu-pos i').style.width = `${Math.min(m.pos_ms / m.len_ms, 1) * 100}%`;
      const [at, left] = $('#mu-pos').querySelectorAll('.mu__time span');
      at.textContent = mmss(m.pos_ms);
      left.textContent = '−' + mmss(Math.max(m.len_ms - m.pos_ms, 0));
    }
    $('#pc-media-title').textContent = m.title;
    $('#pc-media-title').title = m.title;
    $('#pc-media-artist').textContent = m.artist;
    $('#pc-prev').disabled = !m.can_prev;
    $('#pc-next').disabled = !m.can_next;
    const toggle = $('#pc-toggle');
    toggle.disabled = !m.can_toggle;
    toggle.setAttribute('aria-label', m.playing ? 'Pause' : 'Play');
    toggle.querySelector('use').setAttribute('href', m.playing ? '#i-pause' : '#i-play');
    sec.classList.toggle('is-playing', m.playing); // the wave beside the title moves
    if (m.art_id !== artId) {
      artId = m.art_id;
      const img = $('#pc-media-art');
      img.hidden = true;
      if (!artId) sec.style.removeProperty('--np-tint'); // otherwise the last colour stays until this cover's loads
      if (artId) invoke('media_art').then((url) => { if (url && artId === m.art_id) { img.dataset.art = artId; img.src = url; img.hidden = false; } }).catch(() => {});
    }
  }
  keepFocus(sec);
  if (changed) { fitPanel(); reportHits(); }
}

// The wave takes the cover's colour, read from a 24 px copy once the cover has loaded.
$('#pc-media-art').addEventListener('load', (e) => {
  if (e.target.dataset.art !== String(artId)) return; // a cover that finished loading after the song changed
  setTint($('#pc-media'), '--np-tint', e.target);
});

/** Sets `prop` on `el` to the colour of a loaded cover (from a 24 px copy); a grey cover removes it. */
function setTint(el, prop, img) {
  const c = document.createElement('canvas');
  c.width = c.height = 24;
  const g = c.getContext('2d', { willReadFrequently: true });
  g.drawImage(img, 0, 0, 24, 24);
  const tint = tintOf(g.getImageData(0, 0, 24, 24).data);
  if (tint) el.style.setProperty(prop, tint);
  else el.style.removeProperty(prop); // a grey cover: grey bars
}

/** A focused player button that was just disabled or hidden hands the focus to its neighbour,
 *  so the keyboard does not fall back to the start of the page. */
function keepFocus(sec) {
  const a = document.activeElement;
  if (!sec.contains(a) || (!a.disabled && !sec.hidden)) return;
  const next = sec.hidden ? $('#tab-music') : ['#pc-toggle', '#pc-prev', '#pc-next'].map($).find((b) => !b.disabled && b.offsetParent);
  if (next) next.focus({ preventScroll: true });
}

for (const [id, action] of [['#pc-prev', 'prev'], ['#pc-toggle', 'toggle'], ['#pc-next', 'next']]) {
  $(id).addEventListener('click', () => {
    if (action === 'toggle' && media) {
      playHold = { playing: !media.playing, until: Date.now() + 2000 };
      renderMedia(media); // the icon changes at once
    }
    invoke('media_control', { action }).catch(() => { playHold = null; }).finally(musicTick);
  });
}

/** The mic/camera dot beside the lip and its line on the PC page (now playing design). */
function renderCapture(vm) {
  const c = vm.capture;
  const cap = $('#cap');
  cap.hidden = !c || !isTop();
  cap.classList.toggle('has-mic', !!c && c.mic);
  cap.classList.toggle('has-cam', !!c && c.cam);
  $('#pc-cap').hidden = !c;
  $('#pc-cap-text').textContent = c ? c.text : '';
  $('#pc-cap-line').classList.toggle('has-mic', !!c && c.mic);
  $('#pc-cap-line').classList.toggle('has-cam', !!c && c.cam);
}

function renderWeather(vm) {
  const w = vm.weather;
  const note = vm.weather_note;
  $('#pc-weather').hidden = !w && !note;
  $('#pc-wx-town').textContent = w ? `Weather · ${w.town}` : 'Weather';
  $('#pc-wx-now').hidden = !w;
  $('#pc-wx-day').hidden = !w;
  $('#pc-wx-note').hidden = !note;
  $('#pc-wx-note').textContent = note || '';
  if (!w) return;
  $('#pc-wx-temp').textContent = `${w.temp}°`;
  $('#pc-wx-text').textContent = w.text;
  $('#pc-wx-range').textContent = `High ${w.high}° · Low ${w.low}°`;
  $('#pc-wx-rain').textContent = w.rain == null ? '' : `Rain ${w.rain}%`;
}

function showPage(name, focus) {
  page = name;
  if (lastVm) renderPages(lastVm);
  fitPanel();
  reportHits();
  if (focus) $(`#tab-${name}`).focus();
}

/** ← and → step through the pages that are there, wrapping round. */
function stepPage(dir) {
  const shown = [...tabs.querySelectorAll('[role="tab"]')].filter((t) => !t.hidden).map((t) => t.dataset.page);
  if (shown.length < 2) return;
  showPage(shown[(shown.indexOf(page) + dir + shown.length) % shown.length], tabs.contains(document.activeElement));
}

tabs.addEventListener('click', (e) => {
  const t = e.target.closest('[role="tab"]');
  if (t) showPage(t.dataset.page, true);
});

function render(vm) {
  lastVm = vm;
  notch.dataset.mode = vm.mode || 'top';
  renderPill(vm);
  renderLip(vm);
  applyState();
  setGlow();
  renderUsage(vm);
  $('#notice').hidden = vm.pill !== 'no_claude';
  $('#login-notice').hidden = vm.pill !== 'logged_out';
  $('#problem-notice').hidden = !vm.problem;
  $('#problem-why').textContent = vm.problem || '';
  renderHistory(vm);
  renderProjects(vm);
  renderWeather(vm);
  renderCapture(vm);
  renderPrayer(vm);
  renderSessions(vm);
  renderPages(vm);
  $('#updated').textContent = vm.refreshing ? 'Updating…' : vm.pill === 'no_claude' || vm.pill === 'logged_out' || vm.problem ? '' : vm.updated_text; // the notice says it
  const refresh = $('#refresh');
  refresh.setAttribute('aria-label', vm.refreshing ? 'Refreshing' : 'Refresh now');
  if (vm.refreshing) refresh.setAttribute('aria-busy', 'true');
  else refresh.removeAttribute('aria-busy');
  fitPanel();
  reportHits();
}

// Only the usage-updated event may speak; get_view and save_settings also carry `announce`.
function announce(text) {
  const live = $('#announce');
  live.textContent = '';
  requestAnimationFrame(() => { live.textContent = text; });
}

// ---------- open / close: one black shape that grows (spec 5.1, 5.2) ----------

let isOpen = false;
let pinned = false;
let closeTimer;
let hoverTimer;
let settleTimer;
let morphing = false; // the panel is growing or shrinking
let ageTimer;
// Top of screen (tiny notch spec): the lip rests; the pointer brings the peek; a click opens.
let peek = false;
let pointerIn = false;
let restTimer;
let popStart = 0; // when the current pop began (it ignores clicks for POP_GUARD)
let popUntil = 0; // a pop keeps the peek out until this time
const isTop = () => (notch.dataset.mode || 'top') === 'top';

// The panel grows from the pill's size to its content size; both are CSS variables so the
// spring in notch.css animates width and height together.
// The height the usage view needs. Not scrollHeight: that never drops below the current height.
function contentH() {
  const cs = getComputedStyle($('#panel-inner'));
  return usageView.offsetHeight + parseFloat(cs.paddingTop) + parseFloat(cs.paddingBottom);
}

function fitPanel() {
  // the panel grows from (and shrinks back to) the size the pill has in its next state
  const w = isTop() && !peek && !isOpen ? 112 : isTop() ? parseFloat(notch.style.getPropertyValue('--peek-w')) || 196 : pill.offsetWidth;
  notch.style.setProperty('--pill-w', w + 'px');
  // Never taller than the window: only the session list scrolls; the rest stays in place.
  const room = innerHeight - ((notch.dataset.mode || 'top') === 'top' ? 4 : 12);
  const scroller = page === 'clip' ? $('#clip-list') : $('#session-list');
  $('#clip-list').style.maxHeight = $('#session-list').style.maxHeight = '';
  const over = contentH() - room;
  if (over > 0) scroller.style.maxHeight = Math.max(scroller.scrollHeight - over, 24) + 'px';
  const h = Math.min(contentH(), room) + 'px';
  if (isOpen && notch.style.getPropertyValue('--panel-h') !== h) holdScroll();
  notch.style.setProperty('--panel-h', h);
}

let resizeTimer = null;
/** While the panel springs to a new height its box is briefly shorter than the page (the spring
 *  overshoots), which flashed a scrollbar; no scrolling until the height has settled. */
function holdScroll() {
  notch.classList.add('is-resizing');
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => notch.classList.remove('is-resizing'), reduced() ? 150 : MORPH + 100);
}

// The window is a fixed size; only the visible shape takes the mouse (spec 4, approach A).
// While the shape is open or morphing, its full open box counts, so the spring never runs
// past the area that takes clicks.
let sentHits = '';
// The lip's own box takes the pointer at rest, nothing wider: a strip wider than the black caught
// clicks aimed at browser tabs beside it (owner). The screen edge still makes it easy to reach.
const lipSize = (name) => parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name));
const lipW = lipSize('--lip-w') || 112;
const lipH = lipSize('--lip-h') || 8;

function reportHits() {
  const box = (r) => ({ x: Math.floor(r.left), y: Math.floor(r.top), w: Math.ceil(r.width) + 1, h: Math.ceil(r.height) + 1 });
  const mid = innerWidth / 2; // the notch is centred in the window
  // At the top, at rest only the lip itself counts; while the peek grows, its full box counts.
  const pillRect = !isTop() ? pill.getBoundingClientRect()
    // a pop that the pointer has not come to keeps only the lip's strip: clicks below reach the app
    // the lip's strip also counts as soon as the peek starts shrinking: the pointer has left it
    : (!peek && !morphing) || (Date.now() < popUntil && !pointerIn && !isOpen) ? { left: mid - lipW / 2, top: 0, width: lipW, height: lipH }
      : { left: mid - (parseFloat(notch.style.getPropertyValue('--peek-w')) || 196) / 2, top: 0, width: parseFloat(notch.style.getPropertyValue('--peek-w')) || 196, height: 32 };
  const rects = [box(pillRect)];
  if (isOpen || morphing) {
    const r = panel.getBoundingClientRect();
    const w = parseFloat(getComputedStyle(notch).getPropertyValue('--open-w')) || panel.offsetWidth;
    const h = contentH();
    if ((notch.dataset.mode || 'top') !== 'top') {
      // taskbar: the panel is anchored bottom-right and grows up
      rects.push(box({ left: r.right - w, top: r.bottom - Math.max(h, r.height), width: w, height: Math.max(h, r.height) }));
    } else {
      rects.push(box({ left: mid - w / 2, top: 0, width: w, height: Math.max(h, r.height) }));
    }
  }
  const key = JSON.stringify(rects);
  if (key === sentHits) return;
  sentHits = key;
  window.__hits = rects; // for live checks
  call('set_hit_rects', { rects });
}

/** The panel's open box takes clicks until its spring has settled. */
function settle() {
  morphing = true;
  clearTimeout(settleTimer);
  settleTimer = setTimeout(() => { morphing = false; reportHits(); }, reduced() ? 150 : MORPH + 100);
}

/** The lip and the peek are classes; taskbar mode has neither and keeps today's capsule. */
function applyState() {
  notch.classList.toggle('is-rest', isTop() && !peek && !isOpen);
  notch.classList.toggle('is-peek', isTop() && (peek || isOpen));
  notch.classList.toggle('is-keep', isTop() && keepPeek && !isOpen); // the split light runs under the numbers
}

function setPeek(on) {
  on = on || keepPeek; // with Always show usage the notch never goes back to the lip
  clearTimeout(restTimer);
  if (on === peek) return;
  peek = on;
  applyState();
  if (!on && afterPop) { const k = afterPop; afterPop = null; setTimeout(() => playLip(k), reduced() ? 0 : MORPH); }
  fitPanel();
  reportHits();
}

/** Back to the lip after `ms`, unless the pointer is on the notch, it is open, or a pop runs. */
function restAfter(ms) {
  clearTimeout(restTimer);
  restTimer = setTimeout(() => {
    if (pointerIn || isOpen || glowNeeds) return; // Claude waits: the peek stays until answered or opened
    const left = popUntil - Date.now();
    if (left > 0) restAfter(left);
    else setPeek(false);
  }, ms);
}

/** A pop: the notch peeks by itself for `ms`, then goes back to the lip. */
function peekUntil(ms) {
  if (!pointerIn && !peek) popStart = Date.now(); // the guard is for a notch that appears under a pointer aimed elsewhere
  popUntil = popStart + ms;
  setPeek(true);
  restAfter(ms);
}

function setOpen(open) {
  clearTimeout(closeTimer);
  clearTimeout(hoverTimer);
  if (open && !isOpen && lastVm) {
    // A prayer alert opens Prayer, a session that waits or finished opens Sessions.
    const reason = reasonFor({ flash, moon, attention: lastVm.attention });
    page = pageFor({ pages: pagesOf(lastVm, tasksOn, CLIP, IS_MAC), reason, last: page });
    renderPages(lastVm);
  }
  if (open) {
    checkIfOld();
    stopSound(); // opening the notch is "seen": the sound stops and the moon goes
    if (flash) flash.seen = true;
    if (moon) { moon = false; if (lastVm) renderPill(lastVm); }
    glowNeeds = false;
    afterPop = null;
  }
  if (open === isOpen) return;
  isOpen = open;
  syncAsks(); // the PC and Music pages stop asking once the panel closes
  pill.setAttribute('aria-expanded', String(open));
  clearInterval(ageTimer);
  settle();
  if (!open) peek = pointerIn || keepPeek; // closing leaves the peek only under the pointer
  applyState();
  fitPanel();
  notch.classList.toggle('is-open', open);
  setGlow();
  reportHits();
  if (open) {
    ageTimer = setInterval(() => { if (lastVm) renderSessions(lastVm); }, 30000);
    if (tasksOn === null) {
      invoke('get_task_alerts').then((t) => { tasksOn = !!t.on; if (lastVm) render(lastVm); }).catch(() => {});
    }
  } else {
    call('sessions_seen'); // closing after a look clears finished rows (spec 5.2)
  }
}

/** Hover asks for more only if the pointer rests (hover intent): the peek at the top, the panel in the taskbar. */
function hoverIn() {
  pointerIn = true;
  reportHits(); // a pop now takes its whole box
  clearTimeout(closeTimer);
  clearTimeout(restTimer);
  if (isOpen || (isTop() && peek)) return;
  clearTimeout(hoverTimer);
  hoverTimer = setTimeout(() => (isTop() ? setPeek(true) : setOpen(true)), HOVER_INTENT);
}

function hoverOut() {
  pointerIn = false;
  clearTimeout(hoverTimer);
  if (isTop()) { if (!isOpen) restAfter(REST_DELAY); return; }
  if (!pinned && isOpen) { clearTimeout(closeTimer); closeTimer = setTimeout(() => setOpen(false), CLOSE_DELAY); }
}

// Content changes (sessions, prayer, update link) change the panel height.
const fitObserver = new ResizeObserver(() => { fitPanel(); reportHits(); });
[$('#panel-inner'), usageView].forEach((e) => fitObserver.observe(e));
new ResizeObserver(() => { fitPanel(); reportHits(); }).observe(pill);
window.addEventListener('resize', reportHits);

// "Let me move the notch": hold and slide sideways. Under 5 px it is still a click. The window
// follows the pointer's screen position, so the notch stays under it while it moves.
let drag = null;
let dragged = false; // the click that ends a drag does not open the panel
pill.addEventListener('pointerdown', (e) => {
  if (!movable || e.button !== 0 || isOpen) return;
  drag = { x: e.screenX, dx: 0, on: false, frame: 0, sent: null };
  pill.setPointerCapture(e.pointerId);
});
pill.addEventListener('pointermove', (e) => {
  if (!drag) return;
  drag.dx = e.screenX - drag.x;
  if (!drag.on && Math.abs(drag.dx) < 5) return;
  if (!drag.on) {
    drag.on = true;
    notch.classList.add('is-dragging');
    drag.sent = invoke('move_notch', { dx: 0, phase: 'start' }).catch(() => {});
  }
  if (!drag.frame) drag.frame = requestAnimationFrame(() => {
    if (!drag) return;
    drag.frame = 0;
    const { dx } = drag;
    drag.sent = drag.sent.then(() => invoke('move_notch', { dx, phase: 'move' })).catch(() => {}); // in order, after start
  });
});
function endDrag() {
  if (!drag) return;
  const d = drag;
  drag = null;
  cancelAnimationFrame(d.frame);
  if (!d.on) return;
  dragged = true;
  setTimeout(() => { dragged = false; }); // only the click that ends this drag is swallowed
  notch.classList.remove('is-dragging');
  d.sent.then(() => invoke('move_notch', { dx: d.dx, phase: 'end' })).catch(() => {});
}
pill.addEventListener('pointerup', endDrag);
pill.addEventListener('pointercancel', endDrag);
pill.addEventListener('lostpointercapture', endDrag); // Windows took the mouse away mid-drag

pill.addEventListener('click', () => {
  if (dragged) { dragged = false; return; }
  if (Date.now() - popStart < POP_GUARD) return; // a click aimed at the app below, not at a notch that just appeared
  const waiting = jumpOnClick && lastVm && waitingSession(lastVm.sessions);
  if (waiting) {
    jumpOnClick = false; // a second click opens the panel as usual
    pinned = false;
    setOpen(false);
    call('jump_session', { id: waiting.id }).then((ok) => { if (ok === false) { pinned = true; setOpen(true); } }); // window gone: show Sessions
    return;
  }
  pinned = !pinned;
  setOpen(pinned);
});
// Hover opens the panel over the pill, so a click inside it is the "opened by click" pin.
panel.addEventListener('pointerdown', () => { pinned = true; });
notch.addEventListener('mouseenter', hoverIn);
notch.addEventListener('mouseleave', hoverOut);
// Clicking another window unpins, but not while a select's own popup takes the focus.
window.addEventListener('blur', () => {
  if (pinned) { pinned = false; setOpen(false); }
});
document.addEventListener('keydown', (e) => {
  const onTabs = tabs.contains(document.activeElement) || document.activeElement === pill || document.activeElement === document.body;
  if (isOpen && onTabs && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) { // a focused row or button keeps its arrows
    e.preventDefault();
    stepPage(e.key === 'ArrowRight' ? 1 : -1);
    return;
  }
  if (e.key !== 'Escape') return;
  pinned = false;
  setOpen(false);
  if (isTop()) restAfter(REST_DELAY);
  pill.focus();
  call('focus_previous');
});

$('#open-settings').addEventListener('click', () => call('open_settings'));
// Lyrics on or off from the Music page, without a trip to Settings; the save comes back as settings-changed.
$('#pc-lyrics').addEventListener('click', async () => {
  const st = await call('get_settings');
  if (st) await invoke('save_settings', { settings: { ...st, lyrics_on: !st.lyrics_on } }).catch((e) => console.error('save_settings', e));
});
$('#refresh').addEventListener('click', () => call('refresh_now'));
$('#install').addEventListener('click', () => call('install_claude'));
$('#login').addEventListener('click', () => call('login_claude'));
$('#problem-login').addEventListener('click', () => call('login_claude'));
$('#problem-install').addEventListener('click', () => call('install_claude'));

// ---------- update ----------

// The settings window has its own check; this is the link at the top of the panel.
const updateBtn = $('#update-btn');
let updateTo = null;
let installing = false;
let checkedAt = 0; // a release that came out after the last check would show an old number
const setUpdate = (text, busy) => { updateBtn.textContent = text; updateBtn.disabled = busy; };
async function checkUpdate() {
  if (installing || IS_MAC) return;
  checkedAt = Date.now();
  updateTo = await invoke('check_update').catch(() => null); // the timed check stays quiet
  if (updateTo) setUpdate(`Update to ${updateTo}`, false);
  $('#update').hidden = !updateTo;
  fitPanel();
}
updateBtn.addEventListener('click', async () => {
  installing = true;
  setUpdate('Checking…', true);
  updateTo = (await invoke('check_update').catch(() => null)) || updateTo; // the number now, not at the last check
  setUpdate(`Downloading ${updateTo}…`, true);
  try {
    await invoke('install_update'); // the installer then closes the notch and starts the new one
    setUpdate(`Installing ${updateTo}…`, true);
  } catch (e) {
    console.error('install_update', e);
    installing = false;
    // an installer that is not the owner's signed one is refused, not worth retrying at once
    setUpdate(String(e).includes('signature') ? 'Update blocked: not signed by Notch' : 'Update failed. Try again', false);
  }
});
checkUpdate();
setInterval(checkUpdate, 6 * 60 * 60 * 1000);
/** Opening the panel asks again when the last answer is over 15 minutes old. */
function checkIfOld() { if (Date.now() - checkedAt > 15 * 60 * 1000) checkUpdate(); }

// ---------- settings: the window has them; the notch follows the sound and animation choices ----------

// Windows' animation setting can change mid-task: apply it at once, not at the next update.
matchMedia('(prefers-reduced-motion: reduce)').addEventListener('change', () => { if (lastVm) { renderPill(lastVm); renderLip(lastVm); } });

async function followSettings() {
  const s = await call('get_settings');
  if (!s) return; // not loaded yet, or the call failed; keep what is shown
  soundSettings = s;
  // glow colours: the page's swatch tokens, one for Claude's glow and one for the prayer glow
  notch.style.setProperty('--claude-glow', `var(--glow-${s.claude_glow || 'amber'})`);
  notch.style.setProperty('--prayer-glow', `var(--glow-${s.prayer_glow || 'green'})`);
  animateOn = s.animate !== false;
  keepPeek = !!s.keep_peek;
  lyricsOn = !!s.lyrics_on;
  beatOn = !!s.beat_glow && navigator.platform.startsWith('Win');
  beatLoud = s.glow_follows === 'loudness';
  // A fixed colour wins over the album cover's (--beat-tint); Album cover leaves it unset.
  if (!s.music_glow || s.music_glow === 'album') notch.style.removeProperty('--music-glow');
  else notch.style.setProperty('--music-glow', s.music_glow === 'white' ? 'var(--ink)' : `var(--glow-${s.music_glow})`);
  $('#pc-lyrics').setAttribute('aria-pressed', String(!!s.lyrics_on));
  lyricsEl.style.setProperty('--lyrics-bg', String((s.lyrics_bg ?? 65) / 100));
  lyricsEl.dataset.size = s.lyrics_size || 'medium';
  lyricsEl.style.setProperty('--lyrics-ink', !s.lyrics_color || s.lyrics_color === 'white' ? 'var(--ink)' : `var(--glow-${s.lyrics_color})`);
  movable = !!s.movable;
  notch.classList.toggle('is-movable', movable);
  if (!isOpen) setPeek(keepPeek || pointerIn);
  if (lastVm) { renderPill(lastVm); renderLip(lastVm); } // the switch may have turned Split (or the taskbar's dot) on or off
  // The window may have switched Task alerts: read it again, keeping the last answer meanwhile so
  // the Sessions page (and the page you were on) does not vanish while WSL answers.
  invoke('get_task_alerts').then((t) => { tasksOn = !!t.on; if (lastVm) render(lastVm); }).catch(() => {});
  reportHits();
  syncAsks(); // lyrics on or off, or the notch moved to the taskbar
}

// ---------- sound: bells and the azan, one at a time; the prayer sound wins ----------

let soundSettings = null; // the settings the sounds follow (bell, needs_sound, prayer_sound)
let playing = null; // { audio, url, kind } from the moment an alert claims the speaker
let seenAttention = null; // sessions needing you at the last view; a rise plays the needs-you sound

/** What an alert plays: 'azan', 'needs-file', 'bell' or null. `timePlaying`: a prayer-time sound is on. */
function pickSound(kind, s, timePlaying) {
  if (!s) return null;
  if (kind === 'time') return s.prayer_sound === 'off' ? null : s.prayer_sound === 'file' ? 'azan' : 'bell';
  if (timePlaying) return null; // a bell never cuts into the prayer sound
  if (kind === 'remind') return s.prayer_sound === 'off' ? null : 'bell';
  if (kind === 'finished') return s.finished_sound === 'off' ? null : 'bell';
  return s.needs_sound === 'off' ? null : s.needs_sound === 'file' ? 'needs-file' : 'bell';
}

function stopSound() {
  if (!playing) return;
  if (playing.kind === 'time') invoke('duck', { on: false }).catch(() => {}); // other apps come back
  if (playing.audio) playing.audio.pause();
  if (playing.url) URL.revokeObjectURL(playing.url); // an own file can be 10 MB; free it
  playing = null;
}

async function playAlert(kind) {
  const pick = pickSound(kind, soundSettings, !!playing && playing.kind === 'time');
  if (!pick) return;
  stopSound();
  // Claim the speaker before reading the file, so an alert or an open during the read sees it.
  const me = { audio: null, url: null, kind };
  playing = me;
  if (kind === 'time') invoke('duck', { on: true }).catch(() => {}); // Rust skips it when Lower other sound is off
  const bell = `sounds/${soundSettings.bell}.ogg`;
  let src = bell;
  if (pick !== 'bell') {
    const bytes = await invoke('read_sound', { kind: pick === 'azan' ? 'azan' : 'needs' }).catch(() => null);
    if (playing !== me) return; // stopped or replaced while the file was read
    if (bytes) src = me.url = URL.createObjectURL(new Blob([bytes]));
  }
  const start = (url) => {
    me.audio = new Audio(url);
    me.audio.addEventListener('ended', () => { if (playing === me) stopSound(); });
    me.audio.addEventListener('playing', () => { me.started = true; });
    // A file that breaks partway (one that never starts falls back to the bell below).
    me.audio.addEventListener('error', () => { if (playing === me && me.started) stopSound(); });
    return me.audio.play();
  };
  start(src).catch((e) => {
    console.error('sound', e);
    if (playing !== me) return;
    if (src === bell) return stopSound(); // nothing plays: give the other apps back
    URL.revokeObjectURL(me.url); // an unplayable own file falls back to the bell, once
    me.url = null;
    start(bell).catch(() => { if (playing === me) stopSound(); }); // nothing plays: give the other apps back
  });
}

/** Sounds for a view: a new prayer banner, or more sessions needing you than before. */
function soundFor(vm) {
  if (vm.banner) playAlert(vm.banner.kind);
  const a = vm.needs || 0;
  if (seenAttention !== null && a > seenAttention && !vm.banner) playAlert('needs');
  seenAttention = a;
}

// ---------- pops and the glow (tiny notch spec 2 and 6) ----------

/** Restart the glow's blink: three times when it starts, then once every 30 s while it waits. */
function blink(n) {
  if (reduced() || !animateOn) return; // the Animate switch keeps the glow steady, its first blinks too
  glow.style.setProperty('--blinks', n);
  glow.classList.remove('is-blink');
  void glow.offsetWidth; // restart the animation
  glow.classList.add('is-blink');
}
glow.addEventListener('animationend', () => glow.classList.remove('is-blink'));
setInterval(() => { if (glowWas && animateOn) blink(1); }, 30000);

function setGlow() {
  const on = !isOpen && (glowNeeds || moon || !!(flash && flash.prayer && !flash.seen));
  notch.classList.toggle('is-beat', beatListening && !on); // every other glow wins over the beat
  notch.classList.toggle('is-glow', on);
  notch.dataset.glow = glowNeeds ? 'claude' : 'prayer'; // Claude's wait comes first
  if (on && !glowWas) blink(3);
  glowWas = on;
}

/** After a new view: pop the notch for what changed, and keep the glow for what waits. */
function popFor(prev, vm) {
  const waited = glowNeeds;
  if (!vm.needs) glowNeeds = false; // answered in the terminal: nothing waits any more
  if (waited && !glowNeeds) afterPop = null; // answered: no "needs you" light on the way back
  if (waited && !glowNeeds && isTop() && !isOpen) restAfter(REST_DELAY); // the kept peek can go now
  const ev = eventOf(prev, vm);
  if (!isOpen && ev === 'needs') glowNeeds = true;
  if (ev === 'needs') jumpOnClick = true;
  if (!vm.needs) jumpOnClick = false;
  if (isTop() && !isOpen && !keepPeek && (ev === 'needs' || ev === 'finished')) afterPop = ev;
  if (isTop() && !isOpen && (ev || vm.banner)) peekUntil(vm.banner ? vm.banner.seconds * 1000 : FLASH_MS);
  setGlow();
  return ev;
}

// ---------- start ----------

/** A prayer banner or a session notice to show in the closed notch for a while. */
function takeFlash(vm) {
  const b = vm.banner;
  const next = b ? { text: b.text, short: b.short, icon: 'i-moon', prayer: true, ms: b.seconds * 1000 }
    : vm.flash ? { text: vm.flash, icon: 'i-bell', ms: FLASH_MS } : null;
  if (!next) return;
  next.seen = isOpen; // a banner that arrives while the panel is open is seen already
  flash = next;
  if (next.prayer) moon = false; // the new banner shows in full first
  clearTimeout(flashTimer);
  flashTimer = setTimeout(() => {
    if (next.prayer && !isOpen && !next.seen) moon = true; // like the bell: it stays until the notch is opened
    flash = null;
    // The pop ends with its notice: go back to the lip first, so the notch does not first spring
    // to the width of the numbers and then again to the lip.
    if (peek && !pointerIn && !isOpen && !glowNeeds && popUntil - Date.now() < 150) { clearTimeout(restTimer); setPeek(false); }
    if (lastVm) render(lastVm);
  }, next.ms);
}

(async () => {
  // The shape is measured for hit-testing, so the font must be loaded first.
  await Promise.all([500, 600, 700].map((w) => document.fonts.load(`${w} 14px "Manrope"`))).catch(() => {});
  // Listen before the first fetch, so a refresh that finishes meanwhile is neither missed nor its announcement lost.
  await listen('usage-updated', (e) => {
    const prev = lastVm;
    takeFlash(e.payload); // the same text arrives in `announce`, so it is spoken once
    soundFor(e.payload);
    render(e.payload);
    popFor(prev, e.payload);
    if (e.payload.announce) announce(e.payload.announce);
  });
  // Rust tells us when the pointer leaves the shape (input is then ignored, so no mouseleave).
  // It also says when the pointer arrives: a cursor that stops right after input is switched on
  // never sends mouseenter.
  await listen('pointer', (e) => { if (e.payload) hoverIn(); else hoverOut(); });
  await listen('back', () => playAlert('needs')); // a full limit has reset
  await listen('finished', () => playAlert('finished')); // Claude finished a reply of a minute or more
  await listen('beat', (e) => { if (beatListening) glow.style.setProperty('--beat', String(e.payload)); });
  const onShown = (on) => { shown = on !== false; if (lastVm) renderLip(lastVm); syncAsks(); };
  await listen('notch-shown', (e) => onShown(e.payload));
  onShown(await call('notch_shown'));
  // Any save (settings window or tray) may move the notch.
  await listen('settings-changed', followSettings);
  // Ctrl+Alt+N or the tray's Open notch: open on the chosen page with its tab focused; again closes.
  await listen('open-notch', () => {
    if (isOpen) { pinned = false; setOpen(false); call('focus_previous'); return; }
    pinned = true;
    setOpen(true);
    const tab = document.querySelector('.tab[aria-selected="true"]');
    if (tab) tab.focus();
  });
  await followSettings(); // first, so a banner that fired before we listened has its sound settings
  const vm = await call('get_view');
  if (vm) {
    takeFlash(vm); // a prayer banner that fired before we listened
    soundFor(vm);
    const prev = lastVm; // a refresh may have arrived first: compare with it, so it cannot pop twice
    render(vm);
    popFor(prev, vm);
  }
})();
