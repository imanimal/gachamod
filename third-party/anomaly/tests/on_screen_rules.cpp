// gachamod: a file of its own. Checks plugins/ModManager/on_screen_rules.hpp. Every check is the compiler's: it passes when it compiles, and
// nothing of it is ever run:   cl /nologo /std:c++20 /EHsc /Zs tests\on_screen_rules.cpp
#include "../plugins/ModManager/on_screen_rules.hpp"

using namespace mod_manager::on_screen;
using Who = std::vector<size_t>;

// ── whose model a package is ──
static_assert(CharacterOf("/Game/Characters/Player/051_female/SK_player_051") == "051_female");
static_assert(CharacterOf("/Game/Characters/Player/078_Nitsa/ui/SK_x") == "078_nitsa");
static_assert(CharacterOf("/game/characters/player/036_zankou/a") == "036_zankou", "the case of a mod's list");
static_assert(CharacterOf("/Game/Characters/Player/051_female_fashion_Porsche/ter/b") == "051_female_fashion_porsche");
static_assert(CharacterOf("/Game/Maps_4N/Characters/Player/051_female_rpg_level1/c") == "051_female_rpg_level1");
static_assert(CharacterOf("/Game/Characters/Player/025_hathor_1/d") == "025_hathor_1");
// a model that a mod took the place of keeps its folder until the game drops it
static_assert(CharacterOf("/Game/Characters/Player/004_lacrimosa/SK_a_AnomalyRetired_1_2") == "004_lacrimosa");
static_assert(CharacterOf("/Game/Characters/NPC/051_female/SK_a").empty());
static_assert(CharacterOf("/Game/Characters/Player/endminf/SK_a").empty());
static_assert(CharacterOf("/Game/Characters/Player/051_female").empty(), "a file of that name, no folder");
static_assert(CharacterOf("/Game/Characters/Player/05_female/SK_a").empty());
static_assert(CharacterOf("/Game/Characters/Player/051_/SK_a").empty());
static_assert(CharacterOf("/Game/Characters/Player/051_a\nb/SK_a").empty(), "it goes out as a line");
static_assert(CharacterOf("/Engine/Transient").empty() && CharacterOf("").empty() && CharacterOf("/Player/").empty());

// ── when it is asked ──
static_assert(!Wanted(5000, 0), "nobody ever asked");
static_assert(Wanted(5000, 5000) && Wanted(5000, 2001) && !Wanted(5000, 2000));
static_assert(!Wanted(5000, 5001) && !Wanted(5000, ~0ull), "a time ahead of now would keep it at work for good");
static_assert(NextSearch(0) == 900 && NextSearch(300) == 900 && NextSearch(5000) == 10000);

// ── how big somebody looks ──
constexpr Camera camera{{0, 0, 150}, {1, 0, 0}};
static_assert(Size(camera, {300, 0, 0}) > Size(camera, {900, 0, 0}), "the nearer one");
static_assert(Size(camera, {300, 0, 0}) > Size(camera, {300, 250, 0}), "the one in the middle");
static_assert(Size(camera, {-300, 0, 0}) == 0, "behind the camera");
static_assert(Size(camera, {100, 400, 0}) == 0, "far to the side");
static_assert(Size(camera, {60, 0, 0}) > 0, "a close-up of a face, with the feet far below the picture");

// ── who counts ──
constexpr Who On(std::vector<Model> models, Proven proven = {}) { return Drawn(models, proven); }
constexpr Proven Both{true, true}, World{true, false};
// who, menu, timed, framed, size
static_assert(On({}).empty());
static_assert(On({{0, false, true, true, .01}, {1, false, true, true, .02}, {0, false, true, true, .03}}) == Who{0, 1}, "several models of one, the biggest counts");
static_assert(On({{0, false, true, true, .01}, {1, false, false, false, .02}}) == Who{0}, "a hidden team member");
static_assert(On({{0, false, true, true, .01}, {1, false, true, false, .02}}) == Who{0}, "only a shadow of the second falls into the picture");
static_assert(On({{0, false, true, false, 0}}, World).empty(), "nobody but a shadow");
static_assert(On({{0, false, false, true, .01}}).empty(), "the actor's weapon is drawn, the model isn't");
// the clock stands: whoever was there when the menu opened stays `timed`
static_assert(On({{0, false, true, false, .02}, {1, true, true, true, 0}}, World) == Who{1}, "the menu's character, seen by the screen's own camera");
static_assert(On({{0, false, true, true, .02}, {1, true, true, false, 0}}, World) == Who{1}, "the menu's character, seen by the menu's camera, over a world that goes on");
static_assert(On({{0, false, true, false, .02}, {1, true, true, false, 0}}, Both).empty(), "a menu that proved itself and shows nobody any more");
static_assert(On({{0, true, true, true, 0}, {1, true, true, true, 0}, {2, true, true, true, 0}}) == Who{0, 1, 2}, "a team's page keeps its order");
// the answer in frames never said yes, or isn't there in this version of the game: what lies in front of the camera counts
static_assert(On({{0, false, true, false, .02}, {1, false, true, false, 0}}) == Who{0});
static_assert(On({{0, false, true, false, .02}, {1, true, true, false, 0}}) == Who{1});
constexpr bool Learns() {
    Proven proven;
    Drawn({{0, false, true, true, .02}}, proven);
    if (!proven.world || proven.menu) return false;
    return Drawn({{0, false, true, false, .02}}, proven).empty() && Drawn({{0, true, true, false, 0}}, proven) == Who{0};
}
static_assert(Learns(), "one yes for the world, and a no counts from then on, there only");
