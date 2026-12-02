# Session by project: design

Status: approved in conversation by the owner, 2026-12-02 (short design). Batch A, last part.

## Why
When the session limit is nearly full (often over 90% for the owner), show which project is using it, so the owner knows what to pause.

## Goals, non-goals, anti-goals
- Goals: on the Usage page, under the week bars, "This session by project": up to 4 projects, biggest first, each with a bar and its share of the session's tokens; the rest as "Others". Current 5-hour session only; starts over at the reset. Claude in WSL and on Windows both count.
- Non-goals: a day or week view; turning tokens into limit %, which Claude does not publish; costs.
- Anti-goals: storing or sending any prompt text; re-reading whole logs every refresh; a block that shows when there is nothing to show.

## Approaches
1. **Read Claude Code's own logs incrementally (chosen).** Every reply is logged with its token counts and folder. Read only lines added since the last look, keep only numbers.
2. Count from the hook events: they carry no token counts. Rejected.
3. A Claude command for per-project usage: none exists without login. Rejected.

## Design
- Logs: `%USERPROFILE%\.claude\projects` always; with the WSL source also `\\wsl.localhost\<distro><home>\.claude\projects` (home found once with the existing WSL lookup, and only read when WSL is running or "Start WSL" is on).
- Window: from `session.resets_at - 5h` to `resets_at`. An idle session (no reset time) hides the block. A new window (reset moved by more than 10 minutes) starts the tally over and re-reads files changed since its start.
- Each refresh, after the usage reading: for each `.jsonl` changed since the window start, read from the last offset to the last complete line. A line counts when it has `message.usage`, a `timestamp` inside the window, and a message id not counted yet. Tokens = input + cache creation + cache read + output. Project = last folder of `cwd`.
- Kept in memory only: per-project totals, seen message ids for this window, per-file offsets.
- View: `projects: Option<Vec<{ name, pct }>>`, top 4 plus "Others", shares rounded to whole %, hidden when the total is 0.
- UI: the block uses the panel's text styles, bars in the session colour (cream), share right-aligned; screen readers read "name, N%".

## Testing
- Unit (`tokens.rs`): a usage line is parsed and a non-usage line is not; a line outside the window or a repeated message id is not counted; an incomplete last line waits for the next read; shares give top 4 plus Others summing to 100; a new window starts over.
- Live: debug build, the block shows real projects from this PC's logs; CPU of a refresh with ~60 MB of logs.
