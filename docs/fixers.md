# Mod fixers

Fixers checked 2026-12-24, hash data 2026-12-22 (The mod survey, below), Genshin 2026-12-24. Data files are in `crates/gacha-core/data/fixes/<game>.json` (`zzz`, `ww`, `hsr`, `gi`, `ef`). HI3 has no fixer.

A game update changes buffer and texture hashes, and sometimes buffer layouts. The `hash = ...` lines in a mod's ini no longer match, so the mod stops loading or looks wrong. Community fixers rewrite those ini lines, and a few rewrite `.buf` files. This file says which fixers matter now, what each one does exactly, and what our JSON holds.

## Reading the JSON

```
{ "game", "current_version", "generated", "note", "sources": [..], "versions": [..], "upstream": [..], "conflicts": [..],
  "minor", "counts", "counts_since", "slots" }
```

- `versions[]` is a list of blocks `{version, source, hashes[], rules[]}`. The same version can appear more than once (one block per source, and rule-only blocks).
- `hashes[]` entry: `old`, `new` (8 lowercase hex), `character`, `part`, `kind` (`ib|draw|position|texcoord|blend|texture|main|other`), optional `from` (version the old hash belonged to), `also` (other characters with the same pair), `current` (the new hash is in the live 3.3 table, ZZZ only), `unconfirmed` (kept as a record, never swapped or shown as broken), `wrong` (an unconfirmed pair that is certainly wrong, see "Wrong pairs"), `uses` (every pair that gets swapped has it: authors of mods first put up since the change that go by the old hash alone, and by the new one or a later one), `after` (a later version than the block's ended the old hash; `uses` counts from there), `by` (survey pairs: how many made the change themselves or wrote it down), `note`.
- `generated`: the day the data was made. `curated/fixes.json` on GitHub counts for a game only when its date is later. The other files there go by the `updated` of the copy built in (docs/game-updates.md, "Without a release").
- `minor`: when a mod is only a little out of date (below). `counts` and `counts_since`: how many indices the game draws a part with, by hash, and since which version the loader takes a part only with its `match_index_count` (Endfield). `counts_tool`: the fixer for a mod from before that whose parts our hashes don't tell. `slots`: texture slots an update moved (`fixes/slots.rs`, Endfield).
- Pairs chain (a to b to c). Loops exist: a hash can come back in a later version. Resolve with a visited set.
- Blocks are listed oldest version first. A chain only moves to a block later in the list, so a block in the wrong place (or one with no version) sends chains to an outdated hash. A test checks the order.
- The same old hash can map to different new hashes for different characters (shared textures). Match on character and part, not on the hash alone.
- `rules[]` entry: `kind` (`duplicate_section|remap_vertex_groups|stride_change|texture_slot|other`), `character`, `detail` (exact steps), `auto` (true = our engine can do it from the data alone), `binary` (true = rewrites a `.buf` or `.dds`), `tool`. Extra fields hold the data: `pairs`, `stubs`, `map`, `old`/`new` index lists, `trigger_hash`, `trigger_kind` (every outdated hash of that kind up to the rule's version triggers it), `texcoord_hashes`, `replacements`.
- `sources[]` entry: `author` and `name` as the player reads them, where a bracket holds what only the list under Tools in Mods › Problems needs. `support`: the author's own Ko-fi or the like, from their GameBanana profile or readme. `main`: the game's own fixer, one a game, which a player can also run on a mod nothing is known about. `credit`: they let gachamod use their table and are named, with that link, beside every fix that goes by it (`ModHealth::credits`, `src/screens/tools/FixCredits.tsx`). `covers`: which updates the table has.
- Two sources can have the same pair. One that was checked is enough for it to count as reviewed, unless another leaves the bones open, and the player reads the first one's part name.
- Back up every file before writing. Check the buffer size before converting, as the upstream tools do (they never guess).

## Review

A fix counts as reviewed only when someone checked it, and everything else is a possible fix. A possible fix is never the main or automatic action: its card in Mods › Problems says "Try a fix" and not "Fix", a mod's details give it a quieter "Possible fix" button with the line "Not tested on this mod yet. If it goes wrong, Undo puts the files back", "Fix all" leaves it out (only "Try all", which says so, takes it), and it never goes in by itself. Once made, its Undo is in the mod's details (`src/screens/tools/MadeFixes.tsx`) and in History, where "Doesn't work" can be said about it.

- A source's `reviewed` (in `sources[]`) says how its pairs were checked. A hash swap is reviewed when every pair it uses comes from a reviewed source (`fixes::Index`, `Hop.reviewed`). A `bones` rule with `unseen` is a possible fix until somebody has seen it in the game, and one that rests on a `guess` always is. Reviewed now: zzz `vonks-zzz-mod-fixer` and `hefeng-zzz-model-hash`, ww `moonholder-wuwa-mod-fixer`, hsr `petrascyll-hsr-fix`, gi `gi-assets-history` and `silentnightsound-gi-fix`, and `mod-survey` in every game. Not reviewed: hsr `sr-assets-history` (3.2 and later, 806 pairs from a dump diff nobody has checked against a fix script).
- A source's `tested` says a run of its fixer was checked on a real broken mod. No source has it yet (docs/testing.md), so every fixer run is a possible fix.
- Problem fixes from the ini check: `point`, `keep`, `off` and `on` are certain; `orfix` (the ORFix call) is a possible fix until it is checked on a real mod (`POSSIBLE` in `src/screens/modtools/fixKinds.ts`).

Set `reviewed` or `tested` on a source only after the check, and say what was checked.

## The mod survey

`mod-survey` pairs come from the mods themselves: the inis of 34,804 archives by GameBanana's mod authors (79,993 different files, 1,039,778 override sections), each with its upload date. Tools: `work/build/tools/after-install/` (chains.py, fixdata.py, undo_pairs.py). A pair old to new goes in when

- two or more authors changed the one to the other themselves (two versions of a mod, a fixer's backup beside the live file, an old hash left as a comment), and few go on with the old one,
- somebody wrote the change down in a comment ("replace c8b08afd with b4525ff8"; 610 such pairs in 237,070 comments), and the new one turns up in the mods of two or more authors with that update, or
- one author changed it, and the dates agree: the old one is in the mods of two or more authors until an update and the new one in those of two or more from then on, for the same part of the same character.

Dates alone are not enough. The first version of the survey took 77 such pairs, and looked at by the names of their sections nearly all were an old outfit and a new one, or the far and the near model: Sunna's body and the one of her 3.3 outfit, Billy and Starlight Billy, Ruan Mei and her Plum Blossom outfit. The fix pointed mods for the first outfit at the second. The only exception is Endfield 1.1, which changed every part there was. A test holds the data to this.

Some updates changed the hash of a buffer without changing the buffer, so the same bits flip in every hash they touched: Genshin 4.1 (vertex limits, `89e52f27`) and 4.3 (index buffers, `38d46adf`, 130 pairs in mods by 207 authors), Star Rail 3.2 (vertex limits `0f93350d`, blend buffers `eff17e54`, positions `19b51db2`). That finds pairs for things nobody keeps a list of: 126 new ones for 4.3, most of them bows, books and gliders, which 301 mods of the survey still use. The bits alone prove nothing, since 4.3 left most swords and spears as they were: the new hash has to be in mods made since, in none before, and no new mod may go by the old one. A pair like that has no `character` when it belongs to a weapon or an object, and holds for every mod then.

And it stays out, or a fixer's pair gets `unconfirmed`, when mods disprove it (`undo_pairs.py`, `note` says why):

- New mods still use the old hash: two or more authors of mods first put up since the change go by it alone, and they are a fifth or more of all. This is `uses`, and a test refuses data where a pair lacks it or fails it. `[0,0]` means nobody put up such a mod since, and the pair rests on the fixers' word. The fixers' lists sometimes name an update long before the one that ended a hash (Wuthering Waves lists say when a pair was written down); then it is counted from the later one (`after`), if two authors of new mods show the new hash there, for a mesh three. For a texture it's also enough that five authors of new mods of the character do without the old one, since a second section does no harm. A mod counts as new by its page's date, since authors delete old files, and as going by the old hash only when it has none of the later ones: Star Rail keeps Stelle's old model for some modes, so mods made for 4.7 have both.
- The new one is a texture many characters share and the old one was this character's own. ZZZ gave nearly everybody the same flat normal map (`ebac056e`, in mods of 47 characters). A mod that puts its own there puts it on everybody, and without the swap nothing is missing.
- One hash is a texture and the other a buffer, both are live side by side in mods made well after the update (two models of one character), or two or more authors' mods work with the old one alone and fewer are called broken.

That took 101 pairs of ZZZ's fixers out of use (79 for the normal map), 24 of Wuthering Waves, 8 of Star Rail and 3 of Genshin. Held against what players write about mods, the check names 294 broken ZZZ mods instead of 310 and as many as before in the other games.

New from the survey: Endfield 321 pairs and 1,238 index counts (the only data for 1.1 to 1.6), Genshin 156 (4.0 to 7.2), Star Rail 87 (3.1 to 4.6, which no fixer covers), Wuthering Waves 22, ZZZ 15. No swap from it has been seen in a game yet (docs/testing.md).

### How well the check does

The Problems check and the hash data held against what players write (2,205 mods from GameBanana, December 2026). Broken: three or more say so about the newest file, and far more than say it works. Working: three or more wrote since the last updates and nobody called it broken, or the file is newer than the last update and nobody did. "Before" is the code and data of the last commit before the survey.

| | broken mods | found before | found now | working mods | called broken before | now |
|---|---|---|---|---|---|---|
| Genshin | 296 | 45% | 48% | 129 | 2.3% | 1.6% |
| Star Rail | 252 | 69% | 73% | 94 | 7.4% | 1.1% |
| ZZZ | 300 | 59% | 50% (55% with "a small part might not show") | 420 | 6.2% | 2.4% (3.6%) |
| Wuthering Waves | 299 | 84% | 80% (84% with "a small part might not show") | 188 | 11.7% | 3.2% (5.9%) |
| Endfield | 93 | 5% | 60% (61% with "a small part might not show") | 134 | 4.5% | 3.0% (4.5%) |

Most of what is missed can't be seen in the files: a helper mod the player lacks, another mod on the same part, graphics settings. Of the six working Wuthering Waves mods, one is from before 3.5 and one is a pack with such mods in it. 3.5 changed every texture, so there the check is probably right. Warnings don't count here. A few are in more working mods than broken ones (a missing file, a variable nobody declares), so their lines say what may happen, never that the mod is broken.

Run it again after a change to the check or the data: `work/build/tools/after-install/check/` and `rates.py`.

### Wrong pairs

A pair can turn out wrong after it was used. It stays in the data as `"unconfirmed":true,"wrong":true`. The fix leaves the old hash in a comment beside the new one, so a mod changed by such a pair can be told by its file (`fixes/takeback.rs`). It is listed under Fixes as "Wrong fix", with what the player can see of it in the game (other characters look off for a texture, parts missing for a mesh) and a button "Take back", which leaves a backup. Only those lines change, so what the player edited since stays. The first check that finds such mods also offers it once in a toast, for all of them together (`src/screens/tools/wrongFixes.ts`). `wrong` is for pairs that are certainly wrong; one with too little behind it is just `unconfirmed`, and mods changed by it stay as they are. `curated/fixes.json` can say both of a pair that players already have, and `curated/known-bad.json` switches a whole fix, a fixer or a mod off (docs/game-updates.md, "Without a release" and "When a fix does harm").

### Left out on purpose

These are probably right, but nobody has shown the change. One dump of the current game settles them.

- ZZZ 2.0, Soldier 11's weapon: `4d753e6d` and `471554bf` to `ac0b0749` (diffuse), `cb7fb44b` and `781207ff` to `f433b6ba` (light map). Players of a mod with the old ones write about the weapon.
- Endfield: Xaihi component 7 `e06c83c6` to `80471fdb` (1.4), Gilberta component 7 `4070c6cf` to `d57259b8`, Ember component 8 `1e3266c6` to `14530240`, Perlica component 6 `ed6711c6` to `a85118c1` (1.2).

### A little out of date

Players of a mod with one old hash among thirty hardly notice. Held against what they write (mods with 3 or more complaints against mods that work): in ZZZ under 5% of a mod's hashes old, 13 called broken and 8 work; in Wuthering Waves under 20% and only textures, 8 and 7. Above that nearly every such mod is called broken. `minor` holds those limits, and such a mod gets "1 of the mod's 24 hashes is from before 3.4, so a small part might not show": listed under Fixes with the same fix, never red, never counted, nothing on its card. The other games have no such group.

### A texture keeps its old hash

A swap replaces a mesh's hash. A texture's section stays and gets a second one with the new hash below it, since games keep some textures in two sizes with a hash each and an author sees only the one their game used.

## What the operations are

| Operation | Ini only | Rewrites a buffer | Where |
|---|---|---|---|
| Replace `hash = old` by `hash = new` (keep the old line commented) | yes | | all games |
| Texture twins: copy a section for the other resolution or LOD hash | yes | | ZZZ `pairs`, WW `derive` |
| IB stub: add `[TextureOverride..IB]` with `hash` and `match_priority = 0` | yes | | ZZZ |
| IB split: new `match_first_index` sections copied from old ones | yes | | HSR, ZZZ 1.x |
| Extra position hash (vertex explosion): copy section for a second hash | yes | | HSR |
| Line value replacement (`match_first_index`, `match_index_count`, counts) | yes | | WW `rules` |
| Slot to named resource (`ps-t3` to `Resource\ZZMI\Diffuse = ref`) | yes | | ZZZ, GI, HSR, EF |
| Texcoord stride change (COLOR byte to float, halves to floats) | | yes | ZZZ 3.2 and 1.x, HSR Welt |
| Bone index remap in a blend buffer | | yes | ZZZ Ellen, WW |
| Other bones (`bones`): new numbers, one part became two, pieces moved, the game's own mesh | | yes, done by gachamod | ZZZ Jane 2.5, Dialyn 2.5, Belle 3.0 |
| New numbers for a part's bones and nothing else (`bones`, `renumber` in `fixes/split.rs`) | | yes, done by gachamod | GI Barbara 3.6, Amber, Mona, Ningguang, Diluc, Xiao and Venti 4.4 |
| Blend buffer stride 8 to 16 | | yes | WW |
| Wipe COLOR1 vertex mask in texcoord | | yes | WW 3.3 |
| Shape key, MaterialMap, hair fixes | | yes | WW, not described here |
| HSR 3.2 batched pose rewrite | structural | | HSR, upstream only |

Everything in the first block is exact text work. The binary ones are listed with exact transforms below, except where marked unclear.

## ZZZ

Newest game version in the data: 3.4. 700 hash pairs (1.1 to 3.4), 10 conflicts, 159 unconfirmed. 3.4 changed two hashes (Wise's face textures), seen in the fixers' newest data and in mods.

| Fixer | Link | Licence | Covers | Status |
|---|---|---|---|---|
| ZZZ Mod Fixer (Community Update), Vonksdesu | github.com/Vonksdesu/ZZZ-Mod-Fixer (branch `gui-version`), GameBanana 23064 | MIT in the repo, GameBanana page CC BY-NC-ND 4.0 | 1.0 to 3.3, full support from 2.2 | Used today, 854 likes, release 2.4.0 on 2026-12-03 ("v3.3a", one exe with its own window). The files are only on GitHub, the page says so. The readme says to pick only broken mods in it |
| ZZZ-Model-Hash and ZZZ-Model-Fix-Tool, hefengchang (GreenLzz) | github.com/hefengchang/ZZZ-Model-Hash, .../ZZZ-Model-Fix-Tool, GameBanana 24146 | MIT | tables and change log 2.0 to 3.4, face fix 3.2 | Fix tool v3.4C on 2026-12-13, the only one for 3.4 so far. Its zip holds two programs, so gachamod can't run it, and no rule sends a mod there |
| Jane Doe and Dialyn remappers, Satan1c | github.com/Satan1c/ZZMI_tools (release 2.5) | GPL-3.0 | 2.5 and later | gachamod repairs both itself |
| ZZZ Mod Fixer v2.5e, ConfoundedHermit | GameBanana 21671 | CC BY-NC-ND 4.0 | up to 2.5 | Base of the Vonksdesu data, 370 likes, 17493 exe downloads |
| ZZZ 1.1 to 1.6 Fix, petrascyll | github.com/petrascyll/zzz-scripts, GameBanana 19341 and earlier | none stated, GameBanana CC BY-NC-ND 4.0 | 1.1 to 1.6 | Original, replaced by the two above |
| Fairy's Fixer, the-sea-man | GameBanana 24467, github.com/the-sea-man/ZZZ-Mod-Hub | app GPL-3.0 | up to 3.2, downloads its own fix data | Page last changed 2026-10-11, comments up to 2026-12-18 call it good. An installer, so gachamod can't run it on a mod |
| ZZZ 1.7 / 2.0 fix, EnteleJiang | GameBanana 19807, 20010 | CC BY-NC-ND 4.0 | 1.7, 2.0, slot fix | Old |
| TexFix (HammyCatte), Texture and lighting repair (GreenLzz) | GameBanana 20096, 19291 | CC BY-NC-ND 4.0 | texture slots | Same idea as the slot rule below |
| Single character fixers (Promeia, Remielle 3.2, Vivian summer, Yanagi, face fixers) | GameBanana 23087, 24356, 21291, 21333, 24133 | CC BY-NC-ND 4.0 | one character each | Not read |

Used for data: the Vonksdesu modules (one python dict per character, 97 files) and the hefeng change log. Cross-checked, not emitted: petrascyll's `zzz_fix.py` (5 pairs were not in the MIT data) and the ZZZ Mod Hub database. The petrascyll and EnteleJiang tools have no reusable licence, so their data is only in the output where the MIT Vonksdesu repo repeats it.

Hash counts per target version: 1.1 50, 1.2 28, 1.3 27, 1.4 42, 1.5 24, 1.6 29, 1.7 6, 2.0 44, 2.1 25, 2.11 5, 2.2 9, 2.3 5, 2.4 9, 2.5 124, 2.7 11, 2.8 26, 2.81 31, 3.0 91, 3.1 75, 3.11 5, 3.2 98, 3.21 7, 3.3 7. A pair labelled with one version only (the source says "2.2: ..."), is filed under 3.2 with `from` set, because the Vonksdesu data maps those straight to the 3.2 hash.

Operations, with the exact transforms:

1. Hash replacement. Ini only. Done for every pair.
2. Texture twins. ZZZ has one hash per texture at 1024p and at 2048p. If the ini has a section for hash A and none for the twin B, copy the section for B. 2009 pairs in the rule. Ini only.
3. IB stubs. If a texture hash is overridden and the IB hash of that part has no section, add `[TextureOverride<Name>IB]`, `hash = <ib>`, `match_priority = 0`. 632 IB hashes, 7199 texture hashes. The upstream code gives no reason. Low value. Ini only.
4. Slot to named resource. `ps-t3` to `Resource\ZZMI\Diffuse = ref X`, `ps-t4` NormalMap, `ps-t5` LightMap, `ps-t6` MaterialMap, then `run = CommandList\ZZMI\SetTextures` after the run of lines. `ps-t17` to `Resource\RabbitFX\GlowMap = ref`, `ps-t18` to `Resource\RabbitFX\FXMap = ref`. Ini only. Do not port the Vonksdesu `run = CommandListSkinTexture` insert (788 triggers): current packages do not define that list.
5. 3.2 face texcoord (53 meshes, 46 characters). Buffer `vb1` of the face and eyebrow parts. Old layout 36 bytes per vertex: 4 x u8 color, then 8 floats. New layout 48 bytes: 4 x f32 color, then the same 8 floats. Color is `byte / 255.0`. Change `stride = 36` to `stride = 48` in the Resource that `vb1` binds (follow `run =` command lists, recursively). Run only when the ini has `hash =` one of `texcoord_hashes`, after the hash replacement. Skip if bytes per vertex (file size / vertex count from the blend buffer, size / 32) is already 48. Two tools carry the same 53 hashes (Vonksdesu, hefeng), so this one is solid.
6. Bone index remap. Blend buffer stride 32: 4 x f32 weights, then 4 x u32 bone indices. Rewrite only the indices through a table (in the JSON). The 1.x tables are Belle 67 entries (1.1), Grace 55 (1.2), Ellen hair and legs 14 (1.4) and Lycaon 17, twice (1.4). All are in the JSON.
7. Other bones (rule kind `bones`, `fixes/split.rs`). gachamod does it itself, and the next update needs a rule, no code. `split` holds:
   - `what`: the sentence the player reads after "Made for ... before game version ...". Its pattern goes into `src/lib/i18n/backend.ts`.
   - `parts`: the parts as they are now, with their hashes by kind.
   - `from`: each old part. `old`: its hashes by kind. `home`: the part that goes on with its sections (none: it is a piece of another part now). `to`: where its bones went. `source`: where the table comes from.
   - `to`: `part` (none: the game draws those triangles itself now), `ranges` (first index before, after, index count now), `bones` (before, after) by the old blend hash they are for (`*`: any), `guess` (numbers nobody has seen), `rest` (what bones of other parts get).
   - `stock`: a draw of the game's own triangles of which only a part is still there. `own`: the game's whole mesh; a mod that only brings that along loses it and keeps its textures.
   A triangle goes where its bones went. A part the mod didn't know gets copies of its sections; a piece is added to the part it belongs to now, when the mod has one, under its own conditions. A triangle on two parts, an unknown bone, a base vertex, a missing file or a mesh the game draws itself: nothing changes and the mod needs its author. The hashes never change without the bones. The old hash's comment says "with its bones" afterwards; without that, the mod counts as half changed and gets the repair. New buffers stand beside the author's (`HairBlend_Arms.buf`), and old copies of the inis that load are turned off.
   A pair where only the blend changed can mean new bone numbers. `bones` on the pair says what is known: `no` (3.0 and later, nobody looked: the hash stays and Problems says so), `maybe` (older, a possible fix), `same` (looked at, unchanged). Tests hold every such pair to it.
   Dialyn's body (2.5) has the same 199 bones in another order, and only its blend hash changed. So nothing in the buffers tells an old mod from an updated one: the old hash does, or gachamod's own comment about it. A mod with today's hash is left alone, also when somebody else's tool changed only the hash. Her table is worked out from mods (`source` in the rule) and agrees with the game's own body in all 199 bones: `PlayerCharacterData/Dialyn/DialynBodyA-vb0=ff36809b.txt` in github.com/Satan1c/ZZ-Model-Importer-Assets, commits `466b8afd` (before 2.5) and `c1f21220` (2.5). The table in ZZMI_tools says the same. The body's far models (LoD) have hashes of their own that no pair lists, so a mod's sections for those stay as they are.
   When only the numbers of one part changed (`from` has one part, its blend alone, and no `ranges`), nothing has to be sorted: every blend the mod binds for the part gets the numbers in a file beside the author's (`AmberBlend_Bones44.buf`) and its resource section loads that one, so it works however the mod draws. `slot` is where mods bind the blend (`vb1` in Genshin, `vb2` without it). A blend gachamod can't follow (a file that isn't there, a bone the part never had, a resource used elsewhere too) goes to the rule's `tool`, untouched. The old hashes stand in two halves in the comments of such a mod (`ca5b d26e`): that fixer looks for them in the whole text, and one it found would make it give the numbers a second time.
   Check a table against a dump of the game's mesh, or two mods made before and after: vertices in the same place with the same weights name the same bones in the same order.
8. Old texcoord layout changes (1.1 to 1.4): Ellen hair 24 to 36 bytes, hair color float back to byte in 1.2 (7 hair meshes), `2e` (half) to `2f` (float) in Caesar and Koleda 1.3, Seth 4f to 4B in 1.4. Struct letters are `B` u8, `e` f16, `f` f32. Rules `stride_change` list them. Only old mods need them.
9. Generic bone index remap from a game dump (hefeng tool mode 1): needs a dump of the game mesh and matches vertices by position. Not possible from JSON. `auto` is false.
10. Unfixable: Wise swimwear hair and body, Belle neck, Roxy 3.21 split. The hefeng log marks "model changed, not fixable". Show "needs an update from the author".

Upstream for automatic updates:

- `https://raw.githubusercontent.com/hefengchang/ZZZ-Model-Hash/master/Hash%E5%8F%98%E5%8A%A8%E6%97%A5%E5%BF%97.txt`: the change log, newest on top. Format in the JSON `upstream` entry. Best single feed.
- `.../ZZZ-Model-Hash/master/角色hash表/<name>.json` (URL encode the folder): current hashes per character. Collect all `hash` values into a set. A mod hash that is an `old` in our data and not in that set is confirmed broken.
- `https://raw.githubusercontent.com/the-sea-man/ZZZ-Mod-Hub-DB/main/hash_lineage.json`: old to current with chains collapsed, version 3.2 now. No licence, use as a hint.
- Vonksdesu `gui-version` branch, `Source Codes/Assets/PlayerCharacterPYData/*.py`: parse with a regex or the python AST, never run.
- Satan1c `ZZ-Model-Importer-Assets` (freshest, 2026-11-11) and `leotorrez/ZZ-Model-Importer-Assets`: git history of `PlayerCharacterData/<Char>/hash.json`. Diff revisions per component. This is what `VersionFixerGenerator` in ZZMI_tools does and it is the way to cover a new version before anyone writes a fixer.

## Wuthering Waves

Newest game version in the data: 3.8. 2,080 hash pairs, 18 vertex group remaps, 3 stride fixes, 704 derived texture pairs.

Fixer that matters: Wuwa Mod Fixer by Moonholder, github.com/Moonholder/Wuwa_Mod_Fixer. GPL-3.0, release v4.0.1 on 2026-12-23 (v3.8.0 on 2026-11-27). It is the only open fixer with live data. A release has two Windows programs. `Wuwa_Mod_Fixer` opens a window. `wuwa-mod-cli`, "for other tools", works on the folder in `--path` without a question, and without `--path` it prints an error and changes nothing, which is what gachamod did with it until 2026-12-24. By default v4 turns texture hashes into XXMI's filters, for loader files 1.3.3 and later. gachamod adds `--no-dhash` when XXMI Launcher's are older or unknown (`fixers.rs` `arguments`). Others: KiriFix (Kirione, GameBanana 24934, updated 2026-12-23, textures only, needs RabbitFX), Woju fixer (GameBanana 23937, 3.8.1.1 on 2026-11-16, needs asset files from a video, not used), Zesi 2.7 fix (GameBanana 20358, CC BY-NC-ND, "not for 2.8"), Nooble 2.4 and Gustav0_ 1.4 (old), wxt01 repair tool (needs a dump per mod, not used).

The tool is configuration driven: `config.json` is the whole fix. Our JSON takes the hash facts and rule parameters from it, per release tag, so each pair sits in the version where the config first knew the old hash. The code is not copied.

- `main_hashes`, `textures[new].replace`: hash replacement, ini only. The config is cumulative: an old hash from 2.6 maps straight to the newest hash.
- `textures[new].derive` (LOD, Gacha, wet, injured, lvMIN): texture twins. Ini only.
- `rules[]`: replace the value of lines starting with `line_prefix` (`match_first_index`, `match_index_count`, `$\WWMIv1\vg_count`, `run`). Each replacement is consumed once, in file order. Ini only.
- `vg_remaps`: bone index remap. WWMI blend buffers are stride 8 (4 x u8 index, 4 x u8 weight) or 16 (8 + 8). Only the first stride/2 bytes of a vertex are indices. With `component_remap` the table is per component and local: add that component's `vg_offset` (the number on the line containing `vg_offset` inside `[TextureOverrideComponent<N>]`) to both sides. Several remaps of one character compose in order. A `BlendRemapForward` buffer (blocks of 512 u16) gets the same map.
- `stride_fix`: blend stride 8 to 16. Per vertex `[i0 i1 i2 i3 w0 w1 w2 w3]` becomes `[i0 i1 i2 i3 0 0 0 0 w0 w1 w2 w3 0 0 0 0]`, `stride = 16` in the ini.
- Rendering 3.3 fix: texcoord (stride 16) bytes 4 to 7 of each vertex are the COLOR1 mask. Per component (found from the index ranges, `skip_components` excluded, default `[5]`), set them to 0 when they are 255,255,255,255, or with the option on when byte 4 or 6 is not 0.
- `shapekey_fix`, `hair_fix`, `materialmap_adapt`: described, `auto` false. Use the upstream tool.
- Stable textures (RabbitFX): replace hash overrides with RabbitFX slots. Not re-derived.

Upstream: `https://raw.githubusercontent.com/Moonholder/Wuwa_Mod_Fixer/main/config.json`. The format is the one above and the app can read it as it is. The tool itself refuses a config whose `min_required_version` is newer than the tool, so read `version.min_required_version` too. Release list: `api.github.com/repos/Moonholder/Wuwa_Mod_Fixer/releases/latest`.

## Honkai: Star Rail

1,533 pairs, 43 conflicts (all depth mismatches, see below). 1.4 to 3.4 from the two sources below, 3.1 to 4.6 also from the mod survey (Caelus, Stelle, Sparxie, Robin, Ruan Mei, Hyacine and others). 4.7 is out, and no mod shows a hash it changed.

Fixer that matters: Another v3.3 HSR Fix, petrascyll, GameBanana 19559 (1799 likes, exe downloaded 81097 times, 2025-06-10, CC BY-NC-ND 4.0). No newer HSR fixer exists as of 2026-12-24, and players have asked for one since. It covers up to 3.3; gachamod swaps the hashes that changed after that itself once the fixer is done. Related: Pipeline Convert Fix, Gustav0_ (19978, ND), ps-t slots to RabbitFX, solomoncyj (22998, MIT, 3 KB python), Universal HSR Mod Fixer (23752, repackages the 3.3 fix and runs code fetched from GitHub with `exec`; two of its five comments say it broke their mods' toggles). The GitHub copy (`petrascyll/hsr-scripts`) stops at 3.0C and has no licence.

Data: petrascyll's `hsr_fix.py` 3.0C (648 pairs, 1.4 to 3.0, hash facts only) plus the SR-Model-Importer-Assets history for 3.2 and later (541 pairs for 3.2, 7 for 3.4).

The assets history also has commits from before 1.4. Four of those pairs are kept as the 1.2 block (three Stelle textures from 2023-08-06, one Trailblazer blend hash from 2023-05-12). The 15 Kafka pairs of commit `e53e2647` (2023-08-17) are left out: the commit relabels her first dump eight days after her release (hair and head swapped, other characters' textures listed as hers), so no game update is behind it. Kept, they sent `e811b655` to `91133916` when 3.2 sends it to `07e0c801`.

Operations:

- Hash replacement, ini only.
- IB split (49 body IBs, 1.6 to 2.0 and later): the rule `splits` lists `trigger_hash`, `new_hash`, `trg_indices`, `src_indices`. Ini only.
- Vertex explosion fix (22 characters): copy the position section for a second position hash. Ini only.
- Trailblazer path variants (Destruction, Preservation, Harmony): if the ini already has the hash of the other path, comment the section out, otherwise update. Ini only.
- Welt body texcoord, two steps: `<BBBBee` (8 bytes) to `<BBBBeeee` (12, TEXCOORD1 copied from the last pair) in 1.6 to 2.0, then `<BBBBeeee` to `<BBBBffff` (20) in 2.0 to 2.1. Buffer rewrite.
- 3.2 batched pose: not a hash swap. The mod hooks Blend instead of Position, the DrawCS and `DRAW_TYPE == 8` branch go, `$\SRMI\vertex_count` is set. Needs a trio table (blend, draw, position per part). Both tools are ND. `auto` is false. The best route is to link the upstream tool.
- Slot fix to RabbitFX stable textures (3.3): `auto` false, the script was not read.

Upstream: `api.github.com/repos/leotorrez/SR-Model-Importer-Assets/commits?path=PlayerCharacterData` for hash history (last push 2026-01-01). `datas/valid_hashes.json` in the agungmubarak1453 repo lists the trios. GameBanana `Tool/19559` for a newer fixer file.

## Genshin Impact

576 pairs from 3.0 to 7.2: 442 in the table of Fix All Character Mods, 286 in the assets history, 155 from the mod survey, many in two of them. The table is SilentNightSound's (GameBanana 16433, CC BY-NC-ND 4.0, the newest versions by Gustav0_), used with the author's permission since 2026-12-24, with their name and Ko-fi link beside every fix that goes by it. Source id `silentnightsound-gi-fix`; `scripts/gi-fix-table.py` puts it in, takes a newer version in, and takes it out again (docs/game-updates.md).

- The table (gifixversion72) has the changes of 3.4, 3.6, 4.0, 4.1, 4.3 to 4.6, 5.4 and 7.2. 307 of its pairs were here already and agree. 135 are new: 122 weapons, enemies and things without a character (4.1, 4.3), and 13 of characters (Lisa's outfit 3.6, vertex limits 4.1, Gaming 4.5, Mavuika's helmet 5.4). 26 are left out as `unconfirmed`, each with its reason: the table itself or the mods disprove them.
- Holding the two against each other also showed three wrong pairs of ours: Jean's vertex limit became her index buffer (survey, 4.3; 32 old mods of hers in the survey would have lost it), Alhaitham's became his position (assets history, 3.5), and that of Diluc's outfit a blend (Conflicts, below). A test holds every Genshin hash to one kind of buffer.
- For 5.5 to 7.1 and for 7.3 nobody has a list. There the data has only what mods showed: one of Mona's (5.8). A character changed in those versions that no two authors updated is unknown to gachamod and to the fixer. 7.2 is Odette and Vesna.
- Bones: 3.6 (Barbara) and 4.4 (Amber, Mona, Ningguang, Diluc, Xiao, Venti) gave a model other bone numbers. Seven tables, 706 bones, each held against the game's mesh from before and after. A possible fix until somebody has seen one in the game.
- 4.1 and 4.3 lists: the fixer's vertex limit pairs for things without a character are taken only when they follow the bits of that update, because every buffer of that size has the hash.
- gachamod does the updates in their order and all at once. The fixer goes through its 4.4 list once in the order it is written, so a mod with a hash that changed twice (Cyno's position from before 4.0) needs two runs there, and it stops a stage at the first hash that "didn't change". It changes a hash everywhere in the file, comments too.

Before and after the table, 10,294 character mods of the survey (their newest inis, run through the app's own check and fix):

| made in | mods | outdated | right hashes and bones before | after |
|---|---|---|---|---|
| 3.0 to 4.0 and older | 1,817 | 1,788 | 1,572 | 1,787 |
| 4.1 to 4.4 | 1,454 | 727 | 664 | 727 |
| 4.5 to 5.4 | 2,919 | 78 | 61 | 78 |
| 5.5 to 7.1 | 3,700 | 48 | 42 | 48 |
| 7.2 and 7.3 | 404 | 5 | 4 | 5 |

161 of those that weren't right had new hashes on old bones. The one left has an old hash in a shader section, which the fix doesn't touch. The survey has no buffers, so the bones were run on made-up ones.

Held against the fixer's own rules, read out of its script, on the same mods: 9,600 end with the same hash in every section. In 572 the new hash has a section of its own already, so gachamod leaves the old one, and the script makes two sections with one hash. In 77 only our own data knows a hash or keeps an old texture beside the new one. 49 are left on purpose (a texture everybody shares, Mavuika's helmet limit, a second character in the same mod) and 7 go to another hash (Conflicts, below; Cyno). A few mods are in two of these. Bones: 160 get them in both. 3 only here, because the script goes by a vertex limit those mods don't have. 5 only there: 4 have today's blend already and just an old vertex limit, so the script would give the numbers twice.

Other tools:
- ORFix Repair (Flying Edelweiss, GameBanana 25017, v5.1.2 on 2026-12-13, 117 likes): a window program that adds ORFix and NNFix calls and fixes faces and transparent parts. 7.2 Odette and Vesna Fix (Sanddino, 24821): the same pairs as the survey's.

- ORFix Applier (golanah921, now LeoMods_, GameBanana 16472, 618k views, 43155 exe downloads, version 4.2, ND): makes mods call ORFix (shipped by the GIMI package) instead of raw slots. Ini only, needs a character list. Related: Face Fix Updated (Sanddino 21052), ORFix tools 21138, 21063, 21131.
- gachamod finds Genshin character mods that lack the ORFix or NNFix call (the Yelan Qipao mod binds only diffuse and light map and calls neither) and adds the line itself on one click, with a backup, so the Applier is not needed. The check is "missing_orfix" in `docs/spec.md`.
- 5.7 slot shift (ZaRe4p3r, GameBanana 20070, ND, marked outdated): `ps-t0` to `ps-t6`, `ps-t1` to `ps-t0`, `ps-t2` to `ps-t1`, plus a marker line. Ini only. Taken from the page text, the script was not read.
- 5.4: character normal maps changed, not automatable (SilentNightSound). The author has to replace them.
- HOYO SHA hash updater (17367, 2024, stale).

Data: the git history of `SilentNightSound/GI-Model-Importer-Assets` (`PlayerCharacterData/<Name>/hash.json`, GPL-3.0), diffed per component with reverted commits removed. Version labels come from the commit message, or from the release date when the message has none (`note` says so). The history has no GI hash fix after 2025-02.

## Arknights: Endfield

565 pairs and 1,285 index counts. 450 pairs are from the mod survey. 115 are from the table in Gustav0_'s 1.1 fixer (`gustav0-efmi-fix-11`, named beside every fix by them): the new hashes of Alesh, Antal and Lifeng, whom no mod since 1.1 is for, and 45 older ones that only the first mods for the game have. Where both know a part, 292 of 308 pairs and 375 of 377 counts were the same.

- 1.1 (2026-03) gave every part another hash, and EFMI 1.2.0 skips a part whose section has no `match_index_count`. The fix swaps the hash and adds the count. A mod where fewer than half of the parts are known needs its author.
- 1.1 also cut some parts in two (`cuts`: `part` has the pair, `rest` is the other half's hash). The fix writes the part's section again for the other half (`cut_parts`), as mods made since have it. With one half alone the game's own other half shows through the mod. A mod that an earlier gachamod fix gave only the one half is found by the note that fix left, and gets the other (`lone_halves`).
- Pairs without an author who changed them: the same index count in old and new mods, the far-away model by its place, or the oldest mods' index buffer hash by the component it shares with a known one (`work/build/mod-corpus/ef-pairs-by-count.py`). Only those the 1.1 fixer's table agrees with are in.
- 1.4 changed parts of several characters again, 1.2, 1.3, 1.5 and 1.6 a few.
- Texture slots moved: 1.2 put slots from 10 up two higher, 1.5 took one off in the main pass, 1.6 put everything from 11 up one higher. Mods that bind slots by number (`ps-t12 = ...`) show wrong colors after. `slots` holds two moves by upload date, and `fixes/slots.rs` shifts only what is bound where the mesh is drawn. Nobody has seen this fix in the game, so it is a possible fix.

The fixer most people use is EFMI Version 1.1 Fix by Gustav0_ (GameBanana 22185, 1069 likes, 36264 exe downloads, 2026-03-28, ND). Players have asked for 1.2 and later ones since; there are none. gachamod offers it for a mod from before 1.1 when our data can't tell half of its parts (14 of 893 surveyed mods on 2026-12-26, and the fixer knows a part of one of them), then swaps what changed since 1.1 itself. It works on the folder its program is in, so it's the copy in the mod's folder that does it. It needs XXMI 0.8.0 and EFMI 1.2.0, requires `match_index_count` on every scope, updates hashes per character from data embedded in its source, and only handles mods made with EFMI-Tools. Others: AE12 Mod Batch Fixer (22472), KatTheDev tool (obsolete), WuDunYaKuSya Endfield Mod Repair (releases only, 15 profiles, 1.3.1-rc.2 on 2026-10-16). `ef.json` has the sources, two rules marked not automatable, and the API address to watch.

## Honkai Impact 3rd

No fixer found. SilentNightSound's HIMI (GameBanana 16498) has not changed since 2024.

## Finding new fixers

GameBanana API, per game id (gi 8552, hsr 18366, zzz 19567, ww 20357, hi3 10349, ef 21842):

`https://gamebanana.com/apiv11/Tool/Index?_nPage=1&_nPerpage=50&_aFilters[Generic_Game]=<id>&_sSort=Generic_Newest`

Keep the highest `_tsDateAdded` seen. A tool is a fixer candidate when its name matches `fix|hash|remap|repair|update|convert` (case insensitive). Show it once as "new fixer" under Tools in Mods › Problems. `Tool/<id>/ProfilePage` gives `_aFiles[]` with names and dates, which is how to notice a new version of a known fixer (for example `gifixversion72.exe`, `hsr_fix33d`). Most are CC BY-NC-ND, so gachamod doesn't copy their code or data without the author's yes (SilentNightSound gave one for the Genshin table): it downloads the author's own file when someone presses Fix, asks before the file runs for the first time, and runs it as it is.

## Running a fixer on a mod

A mod that needs more than a hash swap (status "unfixable" with a `tool`) gets a button like any other broken mod: "Possible fix" in the drawer and the mod's menu, "Try a fix" in Mods › Problems and its Try all. The button never says just "Fix" until the fixer's source has `tested`, because a fixer may not repair the mod. Nothing opens a browser or a GameBanana page by itself. `lib/fixes.ts` `fixMods` sends hash swaps to `fixes_apply` and the rest to `runFixers`:

1. Get the fixer: the newest program on a GameBanana tool's page (`fixerFile` in `lib/gamebanana.ts`: authors post an .exe and its Python script within a minute of each other, and the script needs Python; `fixers_download`, only when GameBanana's virus check says clean; pending waits), or a GitHub link's newest Windows release asset or the raw file (`fixers_github`). A copy already in `<data>/fixers/<game>/` is reused. There is one install per fixer: placing a newer version deletes the older version's folder (`fixers::remember`).
2. Ask before a fixer runs for the first time (see "Asking first" below).
3. A console fixer runs per mod, `fixers_run` (gacha-core `fixers::run_on_mod`): copy every file of the mod into a backup, then run the fixer hidden with the mod folder as its working folder. It gets the mod folder's path and 30 blank lines on stdin (for "press Enter" and path prompts) and is stopped after 2 minutes. `.bat` and `.cmd` go through `cmd /C`, which gets their path in the variable `GACHAMOD_FIXER` (a tool or mod named "A & B" would run "B"), `.py` through the py launcher or a python.exe outside WindowsApps. Python writes in UTF-8 (`PYTHONUTF8`), or a mod's name in another script stops it at its first line of output. Several fixers only work below a folder named Mods, so a mod in another one is reached through a link named Mods for the run (`UnderMods`). Wuwa Mod Fixer gets the folder as an argument. If nothing changed and the fixer is a single file, a copy of it runs inside the mod folder once more (several fixers only look at the folder they sit in).
4. A fixer with its own window (PE subsystem 2, `FixerFile.window`; ZZZ Mod Fixer is one) goes through the whole Mods folder by itself, so it opens once for a batch, `fixers_run_all` (`fixers::run_on_mods`). The batch is the mods that were asked for plus every other mod whose health names the same fixer. Each is copied first. Nobody has to close the window: `launch_window` watches the Mods folder and is done once files changed and then stayed the same for 6 seconds, when the window closes, when the player picks "Stop waiting" (`fixers_stop_waiting`), or after 10 minutes. The window is left open.
5. Compare each mod before and after, trim its backup to what changed (`backups::keep_only`) and record one Undo per mod. The run is remembered per mod (`fixes::note_attempt`, setting `fixes.tried.<game>`: the fixer, the time, files changed).
6. Health is read again. When all that is left is hashes that changed since the fixer was written, gachamod swaps those too, as part of the same step and the same Undo. A mod that is still broken shows what the fixer did ("ZZZ Mod Fixer ran 2 minutes ago and changed no files in this mod") and that it likely needs an update from its author, with "Try again", "Check for an update" and "Mod page". Mods › Problems lists such mods under No fix, and Try all leaves them out.

Backups of a fixer run: one folder per mod per run under `<data>/backups/<id>/`, labelled "Ran <fixer> on <mod>", holding only the files the run changed. While the run is going the backup holds every file and its manifest says `open`. If the app is closed mid-run, the next listing of backups trims it to the files that differ from the mod's files now (`backups::settle_open`).

A player can also run the game's own fixer (`main` in the data) on one mod gachamod found nothing wrong with: the mod's menu, Show more › Run <fixer>, with the way there written under Tools in Mods › Problems. The same question, backup and Undo; the result says how many files changed and never that the mod is fixed.

Credit: the fixer's name, author, page and support link (`FixerCredit.tsx`) stand in the card's details in Mods › Problems and in the mod's own, in the question, beside a fix just made, and in the list of where the fixes come from.

### Asking first

Owner's decision: ask once for each fixer and version, and name who made it.

- The question (`src/screens/tools/FixerConfirm.tsx`, asked by `allowFixers` in `lib/fixes.ts`) begins with the mods it may repair, that gachamod keeps a copy first and that Undo puts it back. Then it lists every new fixer of a run at once, after all are downloaded and before any starts: name, GameBanana member or GitHub owner, page with "Open page", that it's a program gachamod didn't make, and that it runs as administrator when gachamod does. It starts on Cancel. No leaves those mods as they were and says so in the run's one toast; hash swaps and fixers allowed before still run. Two runs ask one after the other, and the second goes by the first answer.
- Rust holds the line (`crates/gacha-core/src/fixers/consent.rs`): `launch` and `launch_window` take a `Cleared`, which only `consent::clear` gives out. Without a yes `fixers_run` and `fixers_run_all` fail with `Error::AskFirst` (kind "ask_first") before anything is copied. `fixers_question` says what to ask (null: already allowed), `fixers_allow` saves the yes for the files the question saw (`print`). `open_path` refuses files in the fixers folder.
- A yes is for what the files hold: the SHA-256 of the program that starts and of each file it came with, in `<data>/fixers/allowed.json` (not in the settings table, which a settings file from someone else can write). Another version, a changed or missing file, or a new program or script beside it asks again and says it changed. The same file under another name or id doesn't. A data file written since the download (a log, the fixer's settings) doesn't count. Copies from an older gachamod have no yes, so they ask once. Deleting a fixer under Downloaded fixers takes the yes back.
- The files are held open (no writing, renaming or deleting) from the check until the fixer has started, its programs until it ends. The copy that runs inside a mod's folder is checked against the original and held the same way.
- Nothing starts a fixer by itself. An automatic path added later must check `fixers_question` and leave a mod whose fixer still needs a yes to the player.

### A changed model

A rule of kind `model_change` lists hashes of a model the game rebuilt (`trigger_hash`). A mod that still has one was made for the old model, and no ini edit makes it fit the new one. Health marks it `needsAuthor` and its first reason is "The 3.0 update changed Belle's model, so this mod needs an update from its author". The fixer can still be tried.

Belle, 3.0 (the one entry so far): the hair IB `bea4a483` is gone (hair now uses `aa9ffb85`, position `71d2bf80`; the hairpin `3acf9aea` and ear pendant `07920753` are parts of their own), and the body IB `1817f3ca -> c2b4ce3a` was split into body and earrings with all four buffers changed (position `d2844c01 -> 5838ad30`). ZZZ Mod Fixer 3.2 swaps the IB and texture hashes and leaves the mesh hashes, so a run changes files and the mod still doesn't show. Candidates for the same rule, not added yet because nobody has a mod to check them on: Wise swimwear (IB `cb272754`, `4fe696c8`), Belle skin neck (IB `62ed56cc`).

A rule's `trigger_hash` says which mods need it. `blend_hash` only names the buffer the rule rewrites, and is the trigger only when a rule names nothing else. (Belle's 1.1 remap names her position hash `d2844c01` as the buffer. Read as a trigger, it flagged every Belle mod once 3.0 replaced that hash.)

## Detecting broken installed mods

A mod is confirmed broken when an active `hash =` value is an `old` hash in our data, is not also a current hash of its game, and the mod's character matches the entry. The current set: all hashes of the hefeng tables (ZZZ), every `new` value and `textures` key of the WW config, the latest assets `hash.json` (HSR, GI). Without the current set, a loop (a hash that came back) would flag a good mod. Two different old hashes can be valid for different characters, so also compare the character.

A wrong pair is worse than a missing one: it calls a working mod broken, and its swap can stop the mod loading. GI 5.2 showed this. The assets commit 4fb2b1f7 (2024-12-14) re-dumped every character and wrote some folders' hashes into others (Xingqiu got Bamboo Rain's, Kuki Shinobu Xilonen's, Tartaglia Kachina's, Sigewinne Aether's). Diffing it made 84 pairs, and only GaMing's blend pair was a change in the game. They were removed, along with Tighnari's 4.5 pairs. The rest of the GI data was checked against the community fix scripts for 5.2 and 5.7: 227 pairs match, and none left contradicts them. Two kinds of pair are marked `unconfirmed`: a pair whose version was guessed from a commit date (`version from date` in its note) and that no fix script has, and a texture whose new hash is another slot's old hash in the same update (the dump moved its slots, like Faruzan's Diffuse in 3.7). Tests in `fixes.rs` keep both out.

## Conflicts

Conflict means one old hash maps to different new hashes in different sources and neither target lies on the other's chain. The JSON lists them in `conflicts` with what was chosen.

ZZZ (10):

- 7 where the Vonksdesu `gui-version` branch differs from its older `main` branch, the ZZZ Mod Hub database and the 3.3 hefeng table: old `9ceea795`, `9cddbf1e`, `21ee9a3f`, `6fc654e1`, `8e5ba7d0`, `b7ce5f0b`, `c42628a5` (Anby and Anton textures). The `gui-version` targets are not in the 3.3 table, the other targets are, so the other targets are kept.
- `287c161c`: `014159dd` (Ye Shunguang skin eyebrow texcoord, in hefeng log, `gui-version`, and the 3.2 face list) against `a5182b8a` (a Chinatsu position hash, typo in `main`). Kept `014159dd`.
- `84529dab` and `ef76b675`: the same old Wise texture hash is mapped differently for Wise, Belle temple and Wise temple skins. Context dependent, key by character. Only the Wise targets are emitted (the temple modules were removed from `gui-version`).

HSR (43): the old hash maps to a 3.0 hash in petrascyll's script and to a 3.2 hash in the assets history, because the part changed again in 3.2 and the assets history has no 3.0 dump. Both are kept; prefer the newer target on a game at 3.2 or later.

GI (4, in the table): SolarPearl's two index buffers (`c1975d7e`, `8b3ef34e`) are crossed in the fixer's table, and it sends Katheryne's `cb9323d1` and the Furina from before 4.2 (`eea6a2fa`) to other models. 4.3 changed the same bits in every index buffer hash, and the survey's pairs follow that, so those are kept. The other way round, our own pair for the vertex limit of Diluc's Red Dead of Night (`aeab733d` to `105887c0`) led to a blend hash; the table has the right one.

WW has one source, so no cross-source conflicts. Inside one source, an old texture hash can still lead to different new hashes for different characters or slots (WW 3 hashes, GI 16, HSR 13, ZZZ none). These are context dependent, not errors: match on character and part.

## Gaps

- Nobody has a list for Genshin 5.5 to 7.1 or 7.3, the fixer neither. HSR 3.2/3.3 data exists in full only in an ND licensed
  tool, which gachamod downloads and runs on the mod (see Running a fixer on a mod); its data isn't copied into gachamod.
  The survey fills in the characters that enough authors have made mods for.
- ZZZ 3.3 has 14 pairs (the hefeng log and the survey). 120 of the 585 end-of-chain ZZZ hashes are not in the 3.3 table (86 of them textures, which the table covers only in part). They are unverified, not known wrong. `current: true` marks the others.
- Mesh changes that cannot be fixed are listed in a ZZZ rule.
- WW shape key, hair and MaterialMap fixes are described, not specified. Use the upstream config and tool.
- The run conventions above are generic. Each real fixer still needs a run on a broken mod (docs/testing.md).
- The licence (ND) of the other fixers doesn't allow copying their data into the app, so it stays in their own files. Two exceptions: Fix All Character Mods (with permission), and 115 hash numbers for Endfield (the owner's decision, 2026-12-26: numbers are facts, and the author is named).

## Credits

SilentNightSound and Gustav0_ (the Genshin hash table, used with permission), Gustav0_ (the Endfield hashes of Alesh, Antal and Lifeng), petrascyll, leotorrez, CaveRabbit, HummyCatte (HammyCatte), shaojiang, ConfoundedHermit, Vonksdesu, ZumwaltDDG1000, EnteleJiang, hefengchang (GreenLzz), Satan1c, the-sea-man, Moonholder, Nooble_, zlevir, sora_, golanah921, LeoMods_, ZaRe4p3r, Sanddino, solomoncyj, agungmubarak1453, Aksell94, KatTheDev, WuDunYaKuSya, Wo_ju, ZesilinaVT, and the AGMG community.
