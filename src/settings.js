// The settings window: loads the settings, saves each change at once, and reloads when another
// page or the tray saves (settings-changed). The notch follows through the same event.

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (sel) => document.querySelector(sel);
const call = (cmd, args) => invoke(cmd, args).catch((e) => console.error(cmd, e));

// Linux and the Mac have no taskbar, no WSL and no PowerShell: Notch sits at the top and uses this computer's Claude Code.
if (!navigator.platform.startsWith('Win')) {
  $('#s-show-in-row').hidden = true;
  $('#s-source-row').hidden = true;
  $('#s-capture-dot').closest('label').hidden = true; // the mic and camera dot reads Windows' privacy log
  $('#s-capture-dot-hint').hidden = true;
  for (const id of ['#s-beat-glow', '#s-prayer-duck']) { // both use Windows' audio (beat glow design)
    $(id).closest('label').hidden = true;
    $(id + '-hint').hidden = true;
  }
  $('#h-music-glow').hidden = true; // nothing left under it
  $('#s-tasks-needs').textContent = "Only for Claude Code, in a terminal. Chats on claude.ai in a browser, or in the Claude app's chat, can't send these alerts.";
}
const el = (tag, cls, text) => {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text != null) n.textContent = text;
  return n;
};

// ---------- groups ----------

const navItems = [...document.querySelectorAll('.nav__item')];
function showGroup(name) {
  for (const b of navItems) {
    const on = b.dataset.group === name;
    if (on) b.setAttribute('aria-current', 'page'); else b.removeAttribute('aria-current');
    $(`#g-${b.dataset.group}`).hidden = !on;
  }
  if (name === 'claude') loadTaskAlerts();
  lyricsStatus();
}
for (const b of navItems) b.addEventListener('click', () => showGroup(b.dataset.group));
document.addEventListener('keydown', (e) => {
  // Esc closes the window, unless it is closing an open select list.
  if (e.key === 'Escape' && !(e.target instanceof HTMLSelectElement)) window.__TAURI__.window.getCurrentWindow().close();
});

// ---------- settings ----------

let settings = null;
let distros = [];
let zones = [];
const screenSel = $('#s-screen');
const sourceSel = $('#s-source');
const zoneSel = $('#s-zone');
// JAKIM zone codes start with the state's code.
const STATES = { JHR: 'Johor', KDH: 'Kedah', KTN: 'Kelantan', MLK: 'Melaka', NGS: 'Negeri Sembilan', PHG: 'Pahang',
  PLS: 'Perlis', PNG: 'Pulau Pinang', PRK: 'Perak', SBH: 'Sabah', SGR: 'Selangor', SWK: 'Sarawak', TRG: 'Terengganu', WLY: 'Wilayah Persekutuan' };

const sourceValue = (src) => (src.kind === 'wsl' ? 'wsl:' + src.distro : src.kind);

function fillSelect(sel, options, value) {
  sel.replaceChildren(...options.map(([v, label]) => {
    const o = el('option', null, label);
    o.value = v;
    return o;
  }));
  sel.value = value;
}

function renderSettings(screens) {
  if (screens) {
    const primary = screens.find((s) => s.primary) || screens[0];
    const chosen = screens.some((s) => s.id === settings.screen) ? settings.screen : primary && primary.id;
    fillSelect(screenSel, screens.map((s) => [s.id, s.label]), chosen);
  }
  const names = [...distros];
  if (settings.source.kind === 'wsl' && !names.includes(settings.source.distro)) names.push(settings.source.distro);
  fillSelect(sourceSel, [['auto', 'Auto'], ['windows', 'Windows'], ...names.map((d) => ['wsl:' + d, 'WSL: ' + d])], sourceValue(settings.source));
  for (const r of document.querySelectorAll('input[name="show_in"]')) r.checked = r.value === settings.show_in;
  for (const row of document.querySelectorAll('[data-top-only]')) row.hidden = settings.show_in === 'taskbar';
  $('#s-taskbar-hint').hidden = settings.show_in !== 'taskbar';
  $('#s-keep-peek').checked = settings.keep_peek;
  $('#s-movable').checked = settings.movable;
  $('#s-animate').checked = settings.animate;
  $('#s-start-wsl').checked = settings.start_wsl;
  $('#s-start-wsl-row').hidden = settings.source.kind !== 'wsl';
  $('#s-task-finished').checked = settings.task_finished;
  $('#s-weather').checked = settings.weather_on;
  $('#s-low-battery').checked = settings.low_battery;
  $('#s-capture-dot').checked = settings.capture_dot;
  $('#s-beat-glow').checked = settings.beat_glow;
  for (const id of ['#s-glow-follows-row', '#s-glow-follows-hint', '#s-music-glow-row', '#s-music-glow-hint']) $(id).hidden = !settings.beat_glow || !navigator.platform.startsWith('Win');
  $('#s-prayer-duck').checked = settings.prayer_duck;
  $('#s-prayer-on').checked = settings.prayer_on;
  for (const row of document.querySelectorAll('[data-prayer-only]')) row.hidden = !settings.prayer_on || (row.matches('.win-only') && !navigator.platform.startsWith('Win'));
  for (const r of document.querySelectorAll('input[name="prayer_remind"]')) r.checked = Number(r.value) === settings.prayer_remind;
  if (zones.length && zoneSel.options.length === 0) {
    const groups = new Map();
    for (const [code, place] of zones) {
      const state = STATES[code.slice(0, 3)] || code.slice(0, 3);
      if (!groups.has(state)) groups.set(state, el('optgroup'));
      const g = groups.get(state);
      g.label = state;
      const o = el('option', null, `${code} · ${place}`);
      o.value = code;
      g.append(o);
    }
    zoneSel.replaceChildren(...groups.values());
  }
  zoneSel.value = settings.prayer_zone;
  for (const name of ['bell', 'needs_sound', 'prayer_sound', 'finished_sound', 'claude_glow', 'prayer_glow', 'lyrics_size', 'lyrics_color', 'glow_follows', 'music_glow']) {
    for (const r of document.querySelectorAll(`input[name="${name}"]`)) r.checked = r.value === settings[name];
  }
  renderSounds();
  $('#s-lyrics').checked = settings.lyrics_on;
  if (!bgDragging) { // a save coming back mid-drag must not pull the thumb back
    $('#s-lyrics-bg').value = settings.lyrics_bg;
    $('#s-lyrics-bg-out').textContent = settings.lyrics_bg + '%';
  }
  for (const id of ['#s-lyrics-bg-row', '#s-lyrics-size-row', '#s-lyrics-color-row', '#s-lyrics-color-hint']) $(id).hidden = !settings.lyrics_on; // like Prayer: its parts show only while it is on
  $('#s-finished-play').disabled = settings.finished_sound === 'off';
  for (const r of document.querySelectorAll('.range')) fillRange(r);
  lyricsStatus(); // after a load or a save, so the line follows the switch
  for (const key of ['session', 'week']) {
    $(`#t-${key}`).value = settings[key + '_threshold'];
    $(`[data-out="${key}"]`).textContent = settings[key + '_threshold'] + '%';
  }
}

// The note under the nav keeps its promise: it says so when a change did not save.
const SAVE_NOTE = 'Changes save as you make them.';
function saveNote(error) {
  const n = $('#save-note');
  if (!error && n.textContent === SAVE_NOTE) return; // nothing to take back, nothing to announce
  n.textContent = error || SAVE_NOTE;
  n.classList.toggle('is-error', !!error);
}

async function save(patch) {
  if (!settings) return;
  settings = { ...settings, ...patch };
  renderSettings();
  try {
    await invoke('save_settings', { settings });
    saveNote(null);
  } catch (e) {
    console.error('save_settings', e);
    settings = (await call('get_settings')) || settings;
    renderSettings();
    saveNote("Couldn't save that change. Try again.");
  }
}

screenSel.addEventListener('change', () => save({ screen: screenSel.value }));
for (const r of document.querySelectorAll('input[name="show_in"]')) r.addEventListener('change', () => save({ show_in: r.value }));
sourceSel.addEventListener('change', () => {
  const v = sourceSel.value;
  save({ source: v.startsWith('wsl:') ? { kind: 'wsl', distro: v.slice(4) } : { kind: v } });
});
$('#s-movable').addEventListener('change', (e) => save({ movable: e.target.checked }));
$('#s-keep-peek').addEventListener('change', (e) => save({ keep_peek: e.target.checked }));
$('#s-animate').addEventListener('change', (e) => save({ animate: e.target.checked }));
$('#s-start-wsl').addEventListener('change', (e) => save({ start_wsl: e.target.checked }));
$('#s-task-finished').addEventListener('change', (e) => save({ task_finished: e.target.checked }));
$('#s-weather').addEventListener('change', (e) => save({ weather_on: e.target.checked }));
$('#s-low-battery').addEventListener('change', (e) => save({ low_battery: e.target.checked }));
$('#s-capture-dot').addEventListener('change', (e) => save({ capture_dot: e.target.checked }));
$('#s-beat-glow').addEventListener('change', (e) => save({ beat_glow: e.target.checked }));
$('#s-prayer-duck').addEventListener('change', (e) => save({ prayer_duck: e.target.checked }));
$('#s-prayer-on').addEventListener('change', (e) => save({ prayer_on: e.target.checked }));
zoneSel.addEventListener('change', () => save({ prayer_zone: zoneSel.value }));
for (const r of document.querySelectorAll('input[name="prayer_remind"]')) r.addEventListener('change', () => save({ prayer_remind: Number(r.value) }));
for (const name of ['claude_glow', 'prayer_glow', 'lyrics_size', 'lyrics_color', 'glow_follows', 'music_glow']) {
  for (const r of document.querySelectorAll(`input[name="${name}"]`)) r.addEventListener('change', () => save({ [name]: r.value }));
}
$('#s-lyrics').addEventListener('change', (e) => save({ lyrics_on: e.target.checked }));

// What the playing song's lyrics are doing, asked every 3 s while the Lyrics group shows and is on.
let lyricsTimer = null;
function lyricsStatus() {
  const out = $('#s-lyrics-status');
  const on = !$('#g-music').hidden && $('#s-lyrics').checked;
  out.hidden = !on;
  clearInterval(lyricsTimer);
  if (!on) return;
  const ask = () => invoke('lyrics_now').then((a) => {
    const text = statusText(a);
    out.classList.toggle('is-error', !!a && a.status === 'offline');
    if (out.textContent !== text) out.textContent = text; // the same words are not spoken again
  }).catch(() => {});
  ask();
  lyricsTimer = setInterval(ask, 3000);
}
// The notch follows the slider while it is dragged, not only once it is let go: at most ten saves a second.
const bgSlider = $('#s-lyrics-bg');
let bgDragging = false;
let bgTimer = null;
bgSlider.addEventListener('pointerdown', () => { bgDragging = true; });
for (const ev of ['pointerup', 'pointercancel']) bgSlider.addEventListener(ev, () => { bgDragging = false; }); // let go without a change
bgSlider.addEventListener('input', () => {
  $('#s-lyrics-bg-out').textContent = bgSlider.value + '%';
  fillRange(bgSlider);
  bgTimer ??= setTimeout(() => { bgTimer = null; save({ lyrics_bg: Number(bgSlider.value) }); }, 100);
});
bgSlider.addEventListener('change', () => {
  bgDragging = false;
  clearTimeout(bgTimer);
  bgTimer = null;
  save({ lyrics_bg: Number(bgSlider.value) });
});
for (const input of document.querySelectorAll('[data-threshold]')) {
  const key = input.dataset.threshold;
  input.addEventListener('input', () => { $(`[data-out="${key}"]`).textContent = input.value + '%'; });
  input.addEventListener('change', () => save({ [key + '_threshold']: Number(input.value) }));
}

// ---------- sounds ----------

const SOUND_KEY = { needs: 'needs_sound', azan: 'prayer_sound' };
const MAX_BYTES = 10 * 1024 * 1024;
let files = { needs: null, azan: null }; // the stored file names
let preview = null;
let previewUrl = null;

function renderSounds() {
  for (const box of document.querySelectorAll('.sound')) {
    const kind = box.dataset.kind;
    if (box.querySelector('[data-undo]').hidden) { // while Undo shows, the line says what was removed
      box.querySelector('.file-row__name').textContent = files[kind] ? `Your file: ${files[kind]}` : 'No file added yet';
    }
    box.querySelector('[data-remove]').hidden = !files[kind];
    box.querySelector('[data-play]').disabled = settings && settings[SOUND_KEY[kind]] === 'off';
  }
}

function soundError(kind, text) {
  const p = document.querySelector(`.sound[data-kind="${kind}"] .is-error`);
  p.textContent = text || '';
  p.hidden = !text;
}

async function play(kind) {
  if (preview) preview.pause();
  if (previewUrl) URL.revokeObjectURL(previewUrl);
  previewUrl = null;
  const choice = kind === 'bell' ? 'bell' : settings[SOUND_KEY[kind]];
  let src = `sounds/${settings.bell}.ogg`;
  if (choice === 'file' && files[kind]) {
    try {
      src = previewUrl = URL.createObjectURL(new Blob([await invoke('read_sound', { kind })]));
    } catch (e) {
      soundError(kind, 'Your file could not be read. Choose it again.');
      console.error(e);
      return;
    }
  }
  preview = new Audio(src);
  preview.play().catch((e) => { if (kind !== 'bell') soundError(kind, 'This file cannot be played. Choose another one.'); console.error(e); });
}

async function loadFiles() {
  files = (await call('sound_files')) || files;
  if (settings) renderSounds();
}

for (const r of document.querySelectorAll('input[name="finished_sound"]')) {
  r.addEventListener('change', () => save({ finished_sound: r.value }));
}

for (const name of ['bell', 'needs_sound', 'prayer_sound']) {
  for (const r of document.querySelectorAll(`input[name="${name}"]`)) {
    r.addEventListener('change', () => {
      const kind = name === 'needs_sound' ? 'needs' : 'azan';
      // My file with no file yet: ask for one first; the choice is saved once it is stored.
      if (r.value === 'file' && !files[kind]) {
        r.checked = false;
        document.querySelector(`.sound[data-kind="${kind}"] input[type="file"]`).click();
        renderSettings();
        return;
      }
      save({ [name]: r.value });
    });
  }
}

for (const box of document.querySelectorAll('.sound')) {
  const kind = box.dataset.kind;
  const picker = box.querySelector('input[type="file"]');
  box.querySelector('[data-choose]').addEventListener('click', () => picker.click());
  picker.addEventListener('change', async () => {
    const file = picker.files[0];
    picker.value = '';
    if (!file) return;
    if (file.size > MAX_BYTES) return soundError(kind, 'Choose a file under 10 MB.');
    try {
      await invoke('save_sound', new Uint8Array(await file.arrayBuffer()), { headers: { kind, name: encodeURIComponent(file.name) } });
      soundError(kind, '');
      if (undo) { clearTimeout(undo.timer); undo = null; undoBtn.hidden = true; } // a new file: Undo would overwrite it
      await loadFiles();
      save({ [SOUND_KEY[kind]]: 'file' });
    } catch (e) {
      console.error('save_sound', e);
      soundError(kind, "Couldn't store that file. Try another one.");
    }
  });
  const undoBtn = box.querySelector('[data-undo]');
  let undo = null; // the removed file, kept in memory for a few seconds
  box.querySelector('[data-remove]').addEventListener('click', async () => {
    const name = files[kind], choice = settings[SOUND_KEY[kind]];
    let bytes = null;
    try { bytes = await invoke('read_sound', { kind }); } catch (e) { console.error('read_sound', e); } // no copy: no Undo
    await call('remove_sound', { kind });
    await loadFiles();
    if (choice === 'file') save({ [SOUND_KEY[kind]]: 'bell' });
    if (bytes) {
      clearTimeout(undo && undo.timer);
      undo = { name, choice, bytes, timer: setTimeout(() => { undo = null; undoBtn.hidden = true; renderSounds(); }, 8000) };
      box.querySelector('.file-row__name').textContent = `Removed ${name}.`;
      undoBtn.hidden = false;
      undoBtn.focus(); // the Remove button is gone
    } else box.querySelector('[data-choose]').focus();
  });
  undoBtn.addEventListener('click', async () => {
    if (!undo) return;
    const u = undo;
    undo = null;
    clearTimeout(u.timer);
    undoBtn.hidden = true;
    renderSounds();
    try {
      await invoke('save_sound', new Uint8Array(u.bytes), { headers: { kind, name: encodeURIComponent(u.name) } });
      await loadFiles();
      if (u.choice === 'file') save({ [SOUND_KEY[kind]]: 'file' });
    } catch (e) {
      console.error('save_sound', e);
      soundError(kind, "Couldn't put the file back. Choose it again.");
    }
    box.querySelector('[data-remove]').focus();
  });
}
for (const b of document.querySelectorAll('[data-play]')) b.addEventListener('click', () => play(b.dataset.play));

// ---------- task alerts switch (reads Claude's settings.json, may take seconds on WSL) ----------

const taskSwitch = $('#s-task-alerts');
const taskHint = $('#s-task-hint');

function showTaskAlerts(t, error) {
  taskSwitch.checked = !!(t && t.on);
  taskSwitch.disabled = !(t && t.available);
  const hint = error || (t && t.hint) || '';
  taskHint.textContent = hint;
  taskHint.hidden = !hint;
}

const CLAUDE_FILE_ERR = "Couldn't change Claude Code's settings file. If you use Claude Code in WSL, check that WSL is running.";

async function loadTaskAlerts() {
  taskSwitch.disabled = true;
  try { showTaskAlerts(await invoke('get_task_alerts')); } catch (e) { console.error('get_task_alerts', e); showTaskAlerts(null, CLAUDE_FILE_ERR); }
}

taskSwitch.addEventListener('change', async () => {
  const on = taskSwitch.checked;
  taskSwitch.disabled = true; // one edit at a time
  try { showTaskAlerts(await invoke('set_task_alerts', { on })); } catch (e) {
    taskSwitch.checked = !on;
    taskSwitch.disabled = false;
    console.error('set_task_alerts', e);
    taskHint.textContent = CLAUDE_FILE_ERR;
    taskHint.hidden = false;
  }
});

// ---------- about: version and updates ----------

const updateBtn = $('#s-update');
updateBtn.hidden = navigator.platform.startsWith('Mac'); // no updater on the Mac yet: download the new Notch.dmg
let updateTo = null;
updateBtn.addEventListener('click', async () => {
  updateBtn.disabled = true;
  if (updateTo) {
    updateBtn.textContent = `Downloading ${updateTo}…`;
    try {
      await invoke('install_update'); // the installer then closes the app and starts the new one
      updateBtn.textContent = `Installing ${updateTo}…`;
    } catch (e) {
      console.error('install_update', e);
      updateBtn.textContent = String(e).includes('signature') ? 'Update blocked: not signed by Notch' : 'Update failed. Try again';
      updateBtn.disabled = false;
    }
    return;
  }
  updateBtn.textContent = 'Checking…';
  try {
    updateTo = await invoke('check_update');
    updateBtn.textContent = updateTo ? `Update to ${updateTo}` : 'You have the newest version';
  } catch {
    updateBtn.textContent = 'Could not check. Try again';
  }
  updateBtn.disabled = false;
});
window.__TAURI__.app.getVersion().then((v) => { $('#s-version').textContent = `Version ${v}`; }).catch(() => {});

// ---------- start ----------

(async () => {
  // The tray or the notch may save too; reload so a later save here does not undo theirs.
  await listen('settings-changed', async () => {
    const s = await call('get_settings');
    if (s) { settings = s; renderSettings(); }
  });
  const [s, screens, z, f] = await Promise.all([call('get_settings'), call('list_screens'), call('get_zones'), call('sound_files')]);
  files = f || files;
  zones = z || [];
  if (s) {
    settings = s;
    renderSettings(screens || []);
  }
  // A screen plugged in or taken out while this window is open: read the list again on focus.
  window.addEventListener('focus', async () => {
    const list = await call('list_screens');
    if (list && settings) renderSettings(list);
  });
  // `wsl -l` can take seconds, so the distro list fills in afterwards.
  distros = (await call('list_distros')) || [];
  if (settings) renderSettings();
})();

// The part of a slider before its thumb is filled, so its value shows at a glance.
function fillRange(r) {
  r.style.setProperty('--v', ((r.value - r.min) / (r.max - r.min)) * 100 + '%');
}
for (const r of document.querySelectorAll('.range')) r.addEventListener('input', () => fillRange(r));

// About: the guide and the release notes open in the browser.
for (const b of document.querySelectorAll('[data-link]')) b.addEventListener('click', () => call('open_link', { which: b.dataset.link }));
