# Caimogu posts

踩蘑菇 (caimogu.cc) is a Chinese gaming forum with a MOD circle (圈子) per game. Chinese players share XXMI mods,
fixers and managers there. `posts.html` has one post per game in Simplified Chinese with copy buttons; open it under
`npm run dev` at http://localhost:1420/docs/caimogu/posts.html, or as a file.

Same identity as everywhere else: the titles and lines are `docs/brand/brand.md`'s in Chinese, one card under each, the
same facts per game as `docs/gamebanana/posts.html` (`GAMES` holds them in both files: change both). Shorter than the
other tool posts there, on purpose. The title is `【管理器】gachamod：绝区零Mod管理器，…`, the form managers use there.

Checked 2026-12-21, logged out. Sources at the bottom.

## Where each post goes

| Game | Circle | Members / threads | Circle rule line |
| --- | --- | --- | --- |
| Genshin | [原神MOD](https://www.caimogu.cc/circle/451.html) | 3.5k / 240 | rules post: MOD content only |
| ZZZ | [绝区零MOD](https://www.caimogu.cc/circle/437.html) | 104k / 2084 | 只交流MOD补丁，其他的一律删帖 |
| WuWa | [鸣潮MOD](https://www.caimogu.cc/circle/440.html) | 14k / 756 | 只交流MOD补丁，其他的一律删帖 |
| Endfield | [终末地mod圈](https://www.caimogu.cc/circle/485.html) | 1.1k / 108 | 终末地mod交流圈 |
| Star Rail | none found | | |
| HI3 | none found | | |

ZZZ is the one that matters: most of the site's mod traffic is there, and its tool list already has JASM, XXMM and
d3dx manager posts. For Star Rail and HI3 search 圈子广场 (https://www.caimogu.cc/circle.html) once logged in; if
there's still no MOD circle, skip them. Off-topic posts in a game's general circle get deleted. The community games
(PGR and the rest) aren't worth a post there.

## Rules that apply (from each circle's pinned 进圈必看 post and the user agreement)

- MOD content only. Tools are fine; managers, fixers and plugins sit under the 工具整合 topic.
- Don't post the same tool twice in a circle (an AI check deletes repeats). For a new version, edit the post and its
  title, the way XXMM does ("XXMM模组管理器V1.3.7（更新通告）").
- Reposts (搬运) need the source; posting your own tool is not a repost. Each post lists the mods in its pictures and who
  made them (`MODS` in `posts.html`, written by `docs/brand/credits.mjs`), as plain names with one link to the full list.
- Pictures go through an AI check. ZZZ's rules ban anything suggestive: no sensitive visuals, no mosaic over a third
  of a picture, no suggestive angles. Every mod in the cards is fully dressed. Keep it that way.
- The user agreement bans unauthorised ads and steering people to other sites (商业诱导、广告、站点引导). Linking
  GitHub and GameBanana as the download is what every tool post does; don't add Ko-fi or anything that asks for
  money.
- A deleted post costs 2 影响力 (site points).

## How tool posts look there

- XXMM (author's own post, 精华): title `【管理器】XXMM模组管理器V1.3.7（更新通告）`, a cover picture, a link to its tutorial
  post, a QQ group for help, the GitHub release link, the changelog newest first, "这是什么？", "作者的话", and a
  free 蓝奏云 attachment. Topic 工具整合.
- JASM (posted by a user, marked 搬运): translated description, setup steps with pictures, GitHub releases and the
  GameBanana page as the download.
- WWMIT-ZH (鸣潮MOD): short, GitHub link, QQ group, plain disclaimers.
- No tool uploads an exe to Caimogu. Downloads are GitHub or GameBanana links, plus sometimes a 网盘 share in the
  post's 附件 box (address and 提取码). The 附件 box can charge 影响力: set it free.
- Tone: casual and short. Players are told GitHub needs an accelerator (加速器 / 网络工具), so the posts say so.

## Posting

1. Account: sign up at caimogu.cc. I couldn't see the sign-up page logged out; it may want a mainland phone number,
   WeChat or QQ. If it refuses yours, that's the end of it for now.
2. Pictures: the Chinese cards for Genshin, ZZZ, WuWa and Endfield, `pictures/<game>-<number>-<card>.jpg`, numbered in
   the order the post shows them. `node docs/brand/render.mjs` makes them with the English ones. They show in
   `posts.html`. Look at each one before posting: `install` shows other people's mods from GameBanana.
3. Fill `GB` at the top of `posts.html` with the GameBanana page addresses once they're up. Optional: a 蓝奏云 or
   百度网盘 mirror of `gachamod-setup.exe` in `MIRROR`, for players who can't reach GitHub.
4. In the circle: 发帖. Title: copy. Cover: `<game>-1-cover.jpg`. Body: "Copy formatted" and paste, then upload each
   card where its `[图：...]` marker is and delete the marker. Topic: the one the page names. 附件: the mirror
   if you made one, free.
5. Replies come in Chinese. A translator is enough; point bug reports at 帮助 > 发送反馈 in the app, which reaches
   you in a form a chatbot can read.
6. New version: edit the same post (title, download line), never a new one.

## Sources

- 绝区零MOD circle and its rules: https://www.caimogu.cc/circle/437.html, https://www.caimogu.cc/post/1348097.html,
  https://www.caimogu.cc/post/1364142.html, https://www.caimogu.cc/post/1893144.html
- 原神MOD rules: https://www.caimogu.cc/post/1692973.html; 鸣潮MOD rules: https://www.caimogu.cc/post/1834146.html
- Tool posts: XXMM https://www.caimogu.cc/post/1690136.html, JASM https://www.caimogu.cc/post/1701555.html,
  WWMIT-ZH https://www.caimogu.cc/post/2040216.html, d3dx manager guide https://www.caimogu.cc/post/2107515.html
- User agreement: https://www.caimogu.cc/post/83247.html
