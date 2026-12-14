# Android changelogs

Each Android release's changelog, written by the release robot (`.github/auto-update/queue.sh`) as `<version>.md`:
the desktop update's changes (the first sentence of each commit title) and the Android changes queued for it.
The release's notes start with it, and the app's update popup shows it.

To write the Android part yourself, in the words players will read (like the desktop's patch notes), put a
`next.md` here on the queue branch (`<phones' version>x`, e.g. `0.2.48x`), one `- ` line per change. Without it,
the queued commits' titles are used. The robot removes `next.md` once it has used it.
