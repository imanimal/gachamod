# Supporters

`curated/supporters.json` lists the people who left a tip on Ko-fi (ko-fi.com/aanimal) and want their name shown.
There is no membership or tier, only tips. Settings, About shows them under Supporters, and the website shows the same file.

To add someone, add one line to `supporters`, and only after they said yes to being named. `link` is optional and
must start with `https://`. Bump `updated` to the day you changed it.

```json
{
  "updated": "2026-12-08",
  "supporters": [
    { "name": "Someone" },
    { "name": "Someone else", "link": "https://ko-fi.com/someoneelse" }
  ]
}
```

To take someone off who asked for it, delete their line.

The app reads the file from the same branch as the hand-picked mods (`PICKS_BRANCH` in
`src/screens/browse/bannerPicks.ts`), at most once a day, so a push changes the list without a release. Reading is
in `src/lib/supporters.ts`. Until it has read the file, after a failed read (it waits an hour before trying again),
and with Settings, Online lookups, Supporters list turned off, the About page shows the copy built into the app.
Entries without a name, or with a link that isn't https, are skipped.
