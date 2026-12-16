# Clipboard page in the notch (short design)

**Why:** the owner wants a second way to reach Windows' clipboard history besides Win+V: from the notch.

**What:** a **Clipboard** page in the panel, beside Music (Windows only).
- Shows the last 10 **text** items of Windows' own clipboard history (the list Win+V shows), newest first, two lines each. Notch stores nothing; pins and clears made in Win+V show here.
- **Click an item: it is copied** (made the current clipboard item). The owner then pastes it where they choose with Ctrl+V. Nothing is pasted for them (owner's choice).
- Items are read only while the page is open; never shown in the peek or the lip.
- Clipboard history off in Windows: the page says so and names where to turn it on (Settings, System, Clipboard).
- Ubuntu: no page (no system clipboard history).

**Not in the first version:** pictures, pinning or deleting from the notch.

**Approaches considered:** (1) read Windows' clipboard history (chosen: same list as Win+V, nothing stored by Notch); (2) Notch keeps its own history by watching the clipboard (rejected: stores copied secrets on disk, duplicates Windows); (3) click pastes into the last app (rejected by the owner: they pick where to paste).

**First step:** a spike checks that a plain desktop app (not a Store app) may call `Clipboard.GetHistoryItemsAsync`. If Windows refuses, stop and tell the owner before building.
