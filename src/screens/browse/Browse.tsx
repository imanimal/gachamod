// Browse: GameBanana mods for the current game (the GbBrowser component with every filter), the picks for you at
// { view: "browse", tab: "foryou" } (ForYou.tsx) and creator pages at { view: "browse", user: id }. A mod's page opens over any screen from the route (OnlineOverlays).
// Owner: BROWSE area (docs/spec.md, "Downloads and Browse").
import { shell, errorText } from "../../lib/api";
import { useGame, useRoute } from "../../lib/store";
import { Button, Empty, IconButton, PageHeader } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { CreatorPage } from "./CreatorPage";
import { GbBrowser } from "./GbBrowser";
import { ForYou } from "./ForYou";
import { openForYou } from "./state";
import { gameName } from "../../lib/games";
import { t } from "../../lib/i18n";
import "./browse.css";
import "./gb-inline.css";

export function Browse() {
  const game = useGame();
  const route = useRoute();

  if (!game) return null;
  if (route.tab === "foryou" && !route.user && game.gamebananaId) return <ForYou key={game.id} game={game} />;
  if (route.user) return <CreatorPage key={route.user} id={route.user} game={game} />;
  // no GameBanana page yet (Petit Planet before launch): asking for game 0 would list every game's mods
  if (!game.gamebananaId) {
    return (
      <div className="page gb-browse">
        <PageHeader title={t("Browse")} icon="browse" sub={t("Mods for {game} on GameBanana", { game: gameName(game) })} />
        <Empty icon="browse" title={t("GameBanana has no {game} page yet", { game: gameName(game) })} />
      </div>
    );
  }
  return (
    <div className="page gb-browse">
      <GbBrowser game={game.id} header={(controls) => (
        <PageHeader title={t("Browse")} icon="browse" sub={t("Mods for {game} on GameBanana", { game: gameName(game) })}
          actions={<>
            <Button icon="sparkle" iconRight="chevron" title={t("Mods picked for you, from what you have and who you follow")} onClick={openForYou}>{t("For you")}</Button>
            <IconButton icon="external" label={t("Open GameBanana in the browser")}
              onClick={() => shell.openUrl(`https://gamebanana.com/games/${game.gamebananaId}`).catch((e) => toast(errorText(e), true))} />
          </>}>{controls}</PageHeader>
      )} />
    </div>
  );
}
