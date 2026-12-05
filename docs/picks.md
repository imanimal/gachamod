# Hand-picked mods

`curated/picks.json` lists the mods that show as Mod of the day in Browse's banner, after the trending mods. Each game id (`gi`, `hsr`, `zzz`,
`ww`, `hi3`, `ef`) holds a list of GameBanana mod ids, each a number or `{ "id": <mod id>, "note": "<a short line>" }`.
The note shows in the pick's tip.

```json
{ "zzz": [745890, { "id": 742677, "note": "Toggles for the skirt and jacket" }] }
```

The app reads the file from the `animal/game-themes` branch on GitHub (`PICKS_BRANCH` in
`src/screens/browse/bannerPicks.ts`) at most once a day, so a push changes the picks without a release. Until it has
read it, and when it can't, it uses the copy built into the app. A game's pick changes each day and goes through the
list in order. A game with no picks, or whose picks are all hidden by the user's filters or gone from GameBanana, gets
one only when one is good enough: an outfit among GameBanana's most liked mods of the last month to year, not in the
trending slides, that passes the Trending filter, isn't marked for adults, has no content ratings on its page and no words like "nude" or
"nsfw" in its name. When none passes, the banner has no mod of the day that day.
