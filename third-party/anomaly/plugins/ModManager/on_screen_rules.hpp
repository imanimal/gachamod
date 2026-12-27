#pragma once
// gachamod: a file of its own. Who counts as on screen, without the game and without Windows: tests/on_screen_rules.cpp checks these rules
// while it compiles, so nothing of it has to run.
#include <algorithm>
#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

namespace mod_manager::on_screen {

constexpr char Small(char c) { return c >= 'A' && c <= 'Z' ? static_cast<char>(c + 32) : c; }
constexpr bool Digit(char c) { return c >= '0' && c <= '9'; }

// "051_female" for "/Game/Characters/Player/051_Female/...": the folder of a character's models, in small letters, since a name's case can
// come from a mod. An outfit has one of its own ("051_female_fashion2") and keeps the number. Empty for everything else.
constexpr std::string CharacterOf(std::string_view package) {
    constexpr std::string_view folder = "/player/";
    for (size_t at = 0; at + folder.size() < package.size(); ++at) {
        size_t same = 0;
        while (same < folder.size() && Small(package[at + same]) == folder[same]) ++same;
        if (same < folder.size()) continue;
        const auto rest = package.substr(at + folder.size());
        const auto end = rest.find('/');
        if (end == std::string_view::npos || end < 5 || end > 60 || !Digit(rest[0]) || !Digit(rest[1]) || !Digit(rest[2]) || rest[3] != '_') continue;
        std::string name;
        for (const char c : rest.substr(0, end)) {
            const char small = Small(c);
            if (!Digit(small) && small != '_' && (small < 'a' || small > 'z')) return {};
            name += small;
        }
        return name;
    }
    return {};
}

// A question is a time in milliseconds since Windows started. It counts for three seconds. One that lies ahead isn't one: the difference
// is huge then.
constexpr bool Wanted(uint64_t now, uint64_t asked) { return asked != 0 && now - asked < 3000; }

// When all models are looked for again after a search that took this long: once a second, less often where it is slow.
constexpr uint64_t NextSearch(uint64_t took_microseconds) { return std::max<uint64_t>(900, took_microseconds * 2); }

struct Vector { double x{}, y{}, z{}; };
struct Camera { Vector at, forward; };

// How big a figure looks that stands at `feet`: the nearer and the closer to the middle, the more. 0: behind the camera, or more than 60
// degrees from where it looks. The feet alone say little in a close-up, so the whole body counts. In the engine's centimetres.
constexpr double Size(const Camera& camera, const Vector& feet) {
    double best = 0;
    for (const double height : {0.0, 60.0, 120.0, 180.0}) {
        const Vector to{feet.x - camera.at.x, feet.y - camera.at.y, feet.z + height - camera.at.z};
        const double square = to.x * to.x + to.y * to.y + to.z * to.z;
        const double ahead = to.x * camera.forward.x + to.y * camera.forward.y + to.z * camera.forward.z;
        if (square < 50.0 * 50.0) best = std::max(best, 1.0 / 50.0);
        else if (ahead > 0 && ahead * ahead >= 0.25 * square) best = std::max(best, ahead / square);
    }
    return best;
}

// What the engine says about one model of a character.
struct Model {
    size_t who{};
    // It belongs to a menu's picture of a character (HTPreviewActor), which has a camera of its own.
    bool menu{};
    // Drawn a moment ago by the world's clock, by anything: also a shadow and a menu's own camera. The clock stands while a menu pauses the
    // game, so whoever was there at that moment stays "drawn a moment ago".
    bool timed{};
    // Its actor was drawn on the screen itself, counted in frames.
    bool framed{};
    double size{};
};
// Whether the answer in frames has ever been yes in this run, for the world and for menus. Until then a no says nothing.
struct Proven { bool world{}, menu{}; };

// Who is on screen, the biggest first. A menu's characters alone, when it shows any: its page lies over the world.
constexpr std::vector<size_t> Drawn(const std::vector<Model>& models, Proven& proven) {
    for (const auto& model : models) if (model.timed && model.framed) (model.menu ? proven.menu : proven.world) = true;
    std::vector<Model> shown;
    for (const bool menu : {true, false}) {
        if (!shown.empty()) break;
        for (const auto& model : models) {
            if (model.menu != menu || !model.timed) continue;
            const bool counts = model.framed || (menu ? !proven.menu : !proven.world && model.size > 0);
            if (!counts) continue;
            const auto known = std::find_if(shown.begin(), shown.end(), [&](const Model& other) { return other.who == model.who; });
            if (known == shown.end()) shown.push_back(model);
            else known->size = std::max(known->size, model.size);
        }
    }
    std::vector<size_t> who;
    while (!shown.empty()) {
        const auto biggest = std::max_element(shown.begin(), shown.end(), [](const Model& a, const Model& b) { return a.size < b.size; });
        who.push_back(biggest->who);
        shown.erase(biggest);
    }
    return who;
}
} // namespace mod_manager::on_screen
