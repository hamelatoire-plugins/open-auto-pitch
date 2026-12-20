---
status: accepted (built)
---

# An opt-in notice when a newer release is out

Nothing told a user that a newer version existed. This ports Open Bass Pedalboard's update notice (ADR 0051 there, which compares the sources and HTTP crates) unchanged but for the repository and names.

## Decision

- **Off by default.** An **Updates** menu in the scale panel's lower right corner (the top bar is full) holds a **Check for updates** box, with a note of what is sent: the IP address and a `User-Agent` of `OpenAutoPitch/<version>`. Nothing else, and no identifiers.
- **At most one request a day**, on a background thread started when the editor opens, with a 5-second timeout. Every failure is silent. `process` never sees it.
- It reads `releases/latest/download/latest.json`, which the release job now writes and attaches, and falls back to GitHub's releases API only on a 404.
- The menu reads **New version** when there is one, with **Open release page**, **Skip this version** and **Dismiss**. It never downloads or installs, and only opens URLs under this repository.
- The choice is kept in `update.json` in the per-user data folder, not in the session and not as a parameter.
- `ureq` 3 (MIT or Apache-2.0) makes the request.

## Consequences

- The first network call the plugin makes, and only if asked.
- The `latest.json` redirect can't be checked until a release carries the file.
