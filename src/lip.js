// The resting lip (tiny notch spec 2 and 6): what its usage line shows, and which changes in the
// view make the notch pop up by itself. Pure functions; tested by tests/lip.test.js.

const RANK = { normal: 0, alert: 1, full: 2 };
const NO_NUMBERS = ['no_claude', 'logged_out', 'no_data'];
const BROKEN = ['no_claude', 'logged_out'];

/** The worse of the two limits' levels: the line follows whichever limit stops you. */
function worst(vm) {
  return RANK[vm.week.level] > RANK[vm.session.level] ? vm.week.level : vm.session.level;
}

/** The usage line: session %, full length when either limit is full, dimmed when stale. */
function lineOf(vm) {
  const level = worst(vm);
  return {
    hidden: NO_NUMBERS.includes(vm.pill),
    pct: level === 'full' ? 100 : Math.min(vm.session.used_pct, 100),
    level,
    stale: vm.pill === 'stale',
  };
}

/** What made the notch need to speak, comparing the previous view with this one (or null). */
function eventOf(prev, vm) {
  if (prev && vm.needs > prev.needs) return 'needs'; // finished sessions count in attention, not here
  if (vm.flash) return 'finished';
  // A crossing needs numbers before and after: the first reading after a start is not one.
  if (prev && !lineOf(prev).hidden && !lineOf(vm).hidden && RANK[worst(vm)] > RANK[worst(prev)]) return 'alert';
  // Only a real problem pops; 'no_data' is the wait for the first reading after a start.
  if (BROKEN.includes(vm.pill) && (!prev || !BROKEN.includes(prev.pill))) return 'nodata';
  return null;
}

/** Whether the beat glow listens to the speakers: switched on, panel closed, shown, music
 *  playing and no reduced motion (beat glow design). */
function beatListen({ on, open, shown, reduced, playing }) {
  return !!(on && !open && shown && !reduced && playing);
}

if (typeof module !== 'undefined') module.exports = { lineOf, eventOf, beatListen };
