# Daylit — shared spec (all platforms)

One product, four clients: **macOS (Swift)**, **Android (Kotlin)**, **Windows (Rust)**, **Web (hub)**.
Every client stores the same JSON document locally and can sync it with the web hub.

## Screens (same on every platform)

| Tab | Cards |
|---|---|
| **Today** | Today header (date, greeting, next up, completion ring, days to next year, year progress) · Clear your head (brain dump → "Sort it") · Top 3 · Today's plan (Morning / Afternoon / Evening timeline + quick add) · Water · Sleep · Move · Habits · The List · Streaks · Reading · Check-in (mood + energy) · One line a day · **Custom trackers** |
| **Week** | Mon–Sun hour grid, now-line, week navigation, upcoming chips, natural-language add ("dentist tue 4pm") |
| **Year** (labelled with the plan year, e.g. "2027") | Word of the year + tagline · "Plan with Claude" (copies a prompt) · Rate each area 1–10 · Life wheel radar · Goals with steps · Year in days heat-grid |
| **Notes** | Note list + editor, pin, search |
| **Me** | Name · Themes (8 looks + every color, glass, corners) · Card layout (show/hide/reorder) · Goals (water/sleep/move/reading) · Custom trackers · Environment & sync · Backup / restore |

Card ids (for `prefs.cardOrder` / `prefs.hiddenCards`):
`today, dump, top3, plan, water, sleep, move, habits, list, streaks, reading, checkin, oneline` and `tracker:<id>`.

Layout (`prefs.layoutMode`, `prefs.cardOrder`, `prefs.cardPositions`): cards move only after the user turns on Arrange (a local, unsynced mode).
- `fixed` (default): cards auto-arrange in `cardOrder`. Dropping card A on card B swaps A and B in the order. `cardOrder` holds every card id, hidden ones included.
- `floating`: `cardPositions[id] = { "x": fraction of the Today width (0–1), "y": points from the top }`. Cards are placed in this order: the card just dropped first, then by y, then by x. Each card is clamped inside the width and pushed straight down until it no longer overlaps (gap 14) a card placed before it. A card with no stored spot takes the highest free column slot. After a drop, every card's settled spot is saved and `cardOrder` is set to reading order (top to bottom, then left to right). Switching to floating first saves the spots currently on screen, so nothing jumps.
- Reset: `layoutMode = fixed`, `cardOrder = []`, `hiddenCards = []`, `cardPositions = {}`.
- Android lists card names in a Rearrange sheet and writes `cardOrder`. It keeps `cardPositions` as they are.

Life-wheel areas (fixed order): `Body, Mind, Work, Money, Love, Family, Fun, Growth`.

## Environments

- **Separate**: the client uses its own environment (`mac`, `android`, `windows`, `web`).
- **Combined**: every client uses the shared environment `combined`.
- Each environment is its own local file (`planner-<env>.json`), so switching mode never mixes data.
- Sync can be **off** (local only) or **on** (server URL + username/password sign-in). The web hub shows any environment, separately or combined.

## Data document (`planner-<env>.json`)

Conventions: camelCase keys; dates are `"yyyy-MM-dd"` strings; times are minutes after midnight (`int`);
`updatedAt` is Unix epoch **milliseconds**; weekdays are ISO `1=Mon … 7=Sun`; deleted records stay as tombstones (`deleted: true`).

```jsonc
{
  "schema": 1,
  "profile": { "name": "Alex", "updatedAt": 0 },
  "prefs": {
    "themeId": "ember", "custom": null,           // custom: {bg, surface, text, accent} hex strings
    "glass": 0.06, "corner": 22,
    "waterGoal": 8, "sleepGoal": 8, "moveGoal": 30, "readingGoal": 20, "book": "Atomic Habits",
    "cardOrder": [], "hiddenCards": [], "layoutMode": "fixed", "cardPositions": {}, "planYear": null, "updatedAt": 0
  },
  "items":   [{ "id": "", "title": "", "date": "2026-12-15", "time": 990, "duration": 60,
                "repeatDays": [], "doneDates": [], "updatedAt": 0, "deleted": false }],
  "list":    [{ "id": "", "title": "", "done": false, "createdAt": 0, "updatedAt": 0, "deleted": false }],
  "days":    [{ "id": "2026-12-15", "water": 5, "sleep": 7.5, "move": [10, 5], "pages": 10,
                "mood": 4, "energy": 3, "line": "", "top3": [{ "text": "", "done": false }], "updatedAt": 0 }],
  "habits":  [{ "id": "", "name": "", "days": [1,2,3,4,5,6,7], "doneDates": [], "updatedAt": 0, "deleted": false }],
  "streaks": [{ "id": "", "name": "", "start": "2026-12-01", "updatedAt": 0, "deleted": false }],
  "goals":   [{ "id": "", "year": 2027, "title": "", "steps": [{ "id": "", "title": "", "done": false }],
                "updatedAt": 0, "deleted": false }],
  "years":   [{ "id": "2027", "word": "STEADY", "tagline": "", "ratings": { "Body": 6 }, "updatedAt": 0 }],
  "notes":   [{ "id": "", "title": "", "body": "", "pinned": false, "createdAt": 0, "updatedAt": 0, "deleted": false }],
  "trackers":[{ "id": "", "name": "", "period": "week", "kind": "checklist",
                "items": ["Call parents", "Clean room"], "goal": null, "unit": "",
                "entries": { "2026-W51": { "checks": [0], "value": 0, "text": "" } },
                "updatedAt": 0, "deleted": false }],
  "projects":[{ "id": "", "name": "", "notes": "", "tasks": [{ "id": "", "title": "", "status": "todo" }],
                "updatedAt": 0, "deleted": false }]
}
```
- Project `tasks[].status`: `todo` | `doing` | `done`. Progress = done / total; the **current task** is the first `doing` one (at most one).

- A plan item with `repeatDays` shows on every date ≥ `date` whose weekday is listed. Done state is always `doneDates`.
- `days[].move` is the list of minute additions (so "Undo" pops the last one).
- Tracker `period`: `day` (key `yyyy-MM-dd`), `week` (ISO week `yyyy-Www`), `month` (`yyyy-MM`).
  `kind`: `checklist` (tick `items`), `counter` (+/- toward `goal`), `number` (enter a value), `text` (a line).
- Unknown keys must be preserved where practical; missing keys take defaults.

### Merge (used by sync and by app↔widget writes)

For every array: union by `id`; when both sides have the id, keep the record with the larger `updatedAt`
(tie → keep the incoming/remote one). `profile` and `prefs` follow the same rule. Merge is commutative enough
for last-write-wins per record; concurrent edits to *different* fields of the same record keep only the newer record.

## Day score (ring, year grid)

`done / total` over: plan items occurring that day, non-empty Top 3 slots, habits due that day.
Empty day → 0. Year-grid intensity = score (0 = empty square).

## Accounts and sync API (implemented by the web hub)

Accounts: a **username** (3–32 of `A–Z a–z 0–9 _ . -`, unique ignoring case) and a **password** (8+ characters) sign in.
The **account name** (display name) is free text, need not be unique, and defaults to the username.
The hub stores accounts and every environment's document in Postgres (Vercel Postgres / Neon via `DATABASE_URL`).
Apps never store the password: signing in returns a device token kept in the OS keychain/keystore.

```
POST {server}/api/v1/login     { "username", "password", "platform": "mac", "deviceName": "…" }
→ 200 { "token", "username", "displayName" }   401 wrong username or password   429 too many attempts
POST {server}/api/v1/sync      Authorization: Bearer <token>
{ "env": "combined" | "mac" | "android" | "windows" | "web", "deviceId": "...", "platform": "mac", "data": <document> }
→ 200 { "data": <merged document>, "serverTime": <ms>, "account": { "username", "displayName" } }
GET  {server}/api/v1/me        → { "username", "displayName" }
PUT  {server}/api/v1/account   { "displayName" } → { "username", "displayName" }
POST {server}/api/v1/logout    (revokes this device's token)
→ 401 on any of these: token revoked / signed out → the app shows "Sign in again"
```
Server merges the incoming document into the stored one for that env (rules above) inside a row lock and returns the result;
the client merges that result into its local copy (picking up edits made during the request) and saves.
**Smart auto-sync (no Sync button needed):** after a local edit the client pushes once, a few seconds later.
When nothing changed locally it does not push; it polls `GET {server}/api/v1/changes?env=<env>&since=<version>` (one indexed read,
no write) every 60 s and only syncs when `changed` is true. Every sync reply carries `version`; the server skips the database write
when a merge changes nothing.
The hub address is built into each app (one constant, replaced by the real hosted URL); a dev override exists per platform.
**Encryption:** the hub stores documents, account names, device names and Claude keys encrypted (AES-256-GCM, `DATA_KEY`).
**Assistant:** `GET /api/v1/assistant` → `{enabled, hasKey, provider, model}`; `PUT /api/v1/assistant/key {apiKey, provider: "gemini"|"anthropic"}`
(checked, then stored encrypted) → `{hasKey, provider, model, models:[{id, name, free, preview}]}`; `GET /api/v1/assistant/models` → `{model, models}`;
`PUT /api/v1/assistant/model {model}` (Gemini only, must be in the key's list); `DELETE /api/v1/assistant/key`; `POST /api/v1/assistant/chat {env, today, messages:[{role, text}]}` → `{reply, changed, data?, version?}`.
The server runs the user's own Claude with planner tools (projects, tasks, plan items, The List); when `changed`, merge `data`.
**Offline first:** every edit is saved locally at once. A failed sync (offline, server down) changes nothing locally;
the client retries every 30 s and on the next edit, and the merge brings both sides together when it gets through.

## Week calendar: moving events, collisions, undo

- A timed occurrence covers `[time, time + (duration ?? 45))` minutes on its date.
- **Collision:** two timed occurrences on the same date whose ranges overlap (`a.start < b.end && b.start < a.end`).
  Colliding events are both shown side by side (overlapping events share the column in lanes), outlined in red and labelled **Collision**.
  The Week tab in the navigation bar shows a red ▲ while the current week (Mon–Sun containing today) has any collision.
- **Moving:** drag a timed event to another day column and/or time. The time snaps to 15 minutes and is clamped so the event ends by 24:00.
  One-off item: `date` and `time` change. Repeating item: `time` changes for the series. If the day changed, the old weekday in `repeatDays`
  is replaced by the new one (no duplicates), and `date` moves back to the target date if the target is earlier than it.
- **Undo:** every move first saves the item as it was. **Undo** (button in the Week header, also ⌘Z / Ctrl+Z on desktop) restores the
  last saved copy with a fresh `updatedAt`. The stack is local to the open app (max 50) and is not synced.

## Natural-language entry

Shared test vectors: `shared/nlp-cases.json` (reference date **Tue 2026-12-15**). Every platform's parser must pass them.

- time: `4pm`, `4:30pm`, `7:30 am`, `16:00`, `noon`, `midnight`
- day: `today`, `tonight` (no time → 7pm), `tomorrow`, weekday names/abbreviations (next occurrence, today included),
  `next <weekday>` (like the plain weekday, but never today), `jan 20` / `20 jan` / `january 20` (this year, or next year if already past)
- repeat: `every mon wed fri`, `every day` / `daily`, `weekdays`, `weekends`
- duration: `for 45 min`, `for 1h`, `for 2 hours`, `for 1.5h`, `for 1h30`
- time range (v1.2.1): `2pm to 3:30pm`, `2-3pm`, `from 9 to 5pm`, `1:30 till 2:30` (`to`, `till`, `til`, `until`, `-`) → time = start,
  duration = end − start. A missing am/pm: the end is the first such time after the start; the start is the last such time
  before the end; with neither, 1–6 (and 12) o'clock mean afternoon, 7–11 morning. One side needs a colon, am/pm, `noon` or
  `midnight` (so `pages 10 to 20` stays text). The range must end after it starts.
- more days (v1.3): `tomorrow` / `tmr` / `next day` → tomorrow; `day after tomorrow` / `the day after tomorrow` /
  `next to next day` / `overmorrow` → in 2 days.
- alarm (v1.3): `alarm`, `reminder`, `remind me`, `with alarm`, optionally followed by `<duration> before`
  (`alarm 10 min before`) → `alarm` = minutes before the start (0 = at the start). Makes a plan item even without a time.
- days (v1.2.1): `3 days`, `for 3 days`, `next 3 days`, `two weeks`, `for a week`, `3-day` → `endDate` = start + N − 1
  (with a repeat, the repeat stops then). Makes a plan item even without a time (multi-day, all day).
- the rest is the title (connector words `at`, `on`, `from` removed, first letter capitalised)
- "Sort it": a line with any day, time or repeat becomes a plan item; anything else goes to The List (title = the whole line, first letter capitalised). A duration alone does not make a plan item.
- Quick add in a context with a default date (Today's plan, a week column) uses that date when no day is given.

## Alarms (v1.3)
- **PlanItem.alarm** minutes before the start, optional (null = no alarm). It rings at `time − alarm` on every day the item
  occurs and isn't done that day; items without a time ring at 9:00 − alarm. Editors offer Off, At the start, 5 / 10 / 15 / 30 min,
  1 hour, 1 day before. Older clients ignore the field.
- Mac / iPhone: local notifications for the next 14 days (≤ 60), rebuilt after edits settle; actions Done (marks that day
  done) and Snooze (10 minutes). Android: the next alarm as an AlarmManager alarm clock; when it fires every alarm due that
  minute rings on the "Alarms" channel (alarm sound, insistent) with Done / Snooze 10 min; rescheduled after saves, boot and
  clock changes. Windows: while the app runs, an always-on-top alarm window with sound and Done / Snooze / Dismiss. The web
  app stores the field (from typed entries) but does not ring.
- Environments: `ios` joins `combined, mac, android, windows, web` (an iPhone in separate mode syncs the `ios` planner).

## Per-device look (v1.2.2)
- Me → Look has "Use a different look on this device". Off (default): the look is `prefs.themeId/custom/glass/corner`,
  synced, the same everywhere. On: the device keeps its own copy of those four fields in its local settings
  (`device.json` `look` on Mac/Android/Windows, `localStorage["daylit.look"]` in a browser), starting from the shared look;
  look changes then go there only and are never synced. Widgets on that device use it too. Turning it off goes back to the shared look.

## Week blocks, resizing, habit order, habit graph (v1.2)
- **Multi-day block:** a one-off item with `endDate > date` is drawn once in the Week grid, from its first day shown to its last
  (timed: at its time row; untimed: one bar in the all-day row, bars packed into rows). Repeats with an `endDate` stay per day.
- **Drag:** the picked-up copy lifts (scale ~1.05, slight tilt, shadow); a dashed slot shows the snapped landing; on drop the
  copy glides into the block's new place. Moving a multi-day block shifts it by the days between where it was grabbed and dropped.
- **Resize:** bottom-right corner handle. Vertical: `duration` in 15-minute steps (min 15, never past midnight). Horizontal (one-off
  items only): `endDate` by whole days (`null` when it ends on its start day). All-day bars: right-edge handle, days only.
  A resize goes on the same undo stack as moves.
- **Habit.order** number, optional: rank in the habit list. Habits show sorted by `order`, falling back to list position.
  Reordering writes `order` on every habit (and bumps `updatedAt`) so it syncs record by record.
- **Habit graph:** weeks as columns, Monday…Sunday down, future days empty. Shade per day 0–4 = ceil(done / max(done, due) × 4).

## Multi-day items, history, habit grid (v1.1)
- **PlanItem.endDate** `yyyy-MM-dd`, optional, inclusive. One-off item: occurs on every day `date..endDate`. Repeating item: repeats from
  `date` and stops after `endDate`. Moving a one-off multi-day item shifts `date` and `endDate` by the same number of days.
  `doneDates` stays per day. Older clients ignore the field (they show only the first day).
- **PlanItem.createdAt** ms, optional: set when an item is added (ListItem/Note already have it).
- **Today history:** Today has a day navigator (Yesterday / any past day / Back to today). Every card reads and writes the viewed
  day's records. A **Day record** card (`"record"` in the card list) shows what was done that day and what was added that day
  (items/list/notes by `createdAt`), plus water, sleep, movement, pages, mood and the one-liner.
- **Habits tab:** habits × the 7 days of a week; a ticked cell = `day ∈ habit.doneDates`; faded = not scheduled; future days disabled;
  week navigation back in time.
- **Year tab:** step back to past years; "<year> in numbers" = days logged, average day score, habit check-ins, plan items done,
  average sleep, water, pages, minutes moving, one-liners, goals completed (all from day records).
