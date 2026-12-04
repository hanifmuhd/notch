#!/bin/sh
# apt remove: take Notch's hooks out of each user's Claude Code settings before the program goes,
# so Claude Code is not left calling a missing /usr/bin/claude-notch. Not on upgrades.
[ "$1" = remove ] || exit 0
for home in /root /home/*; do
    f="$home/.claude/settings.json"
    [ -f "$f" ] && grep -q claude-notch "$f" || continue
    # As that user, so the file keeps its owner.
    runuser -u "$(stat -c %U "$home")" -- env HOME="$home" /usr/bin/claude-notch --unhook || true
done
exit 0
