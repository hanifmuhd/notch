// The resting lip (tiny notch spec 2 and 6): what its usage line shows, and which changes in the
// view make the notch pop up by itself. Pure functions; tested by tests/lip.test.js.

const RANK = { normal: 0, alert: 1, full: 2 };
const NO_NUMBERS = ['no_claude', 'logged_out', 'no_data'];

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
  if (prev && vm.attention > prev.attention) return 'needs';
  if (vm.flash) return 'finished';
  if (prev && !lineOf(vm).hidden && RANK[worst(vm)] > RANK[worst(prev)]) return 'alert';
  if (lineOf(vm).hidden && (!prev || !lineOf(prev).hidden)) return 'nodata';
  return null;
}

if (typeof module !== 'undefined') module.exports = { lineOf, eventOf };
