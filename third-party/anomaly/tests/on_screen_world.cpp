// gachamod: a file of its own. plugins/ModManager/on_screen.hpp against a made-up game in one program: a page of objects, the services of
// Anomaly's core it uses, and questions asked the way gachamod asks them. It holds the plugin's code, so run it only when no game and no
// anti-cheat runs. Build it from this folder in the "x64 Native Tools" prompt, then run it. It says what failed, and 0 when nothing did:
//   cl /nologo /std:c++20 /O2 /EHsc /utf-8 /permissive- /DWIN32_LEAN_AND_MEAN /DNOMINMAX /Iinclude /Iinc tests\on_screen_world.cpp /Fe:on_screen_world.exe /link advapi32.lib
#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <functional>
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <set>
#include <span>
#include <sstream>
#include <stdexcept>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>
#include <Windows.h>
#define private public
#include <anomaly/sdk/profile.hpp>
#undef private
#include "../plugins/ModManager/on_screen.hpp"

namespace mod_manager {
struct OnScreenWorld {
static inline int failed;
static void Check(bool right, const char* what) { if (!right) { ++failed; std::printf("FAILED: %s\n", what); } }

// ── the made-up game ──
struct Figure { bool timed{}, framed{}; on_screen::Vector at; uintptr_t attached{}, owner{}; };
struct Game {
    std::vector<uintptr_t> objects;                 // by index
    std::vector<uint8_t> registry, items;
    uintptr_t chunk{};
    std::vector<std::string> names{"None"};
    std::map<std::string, uintptr_t, std::less<>> paths;
    std::map<uintptr_t, std::string> functions;
    std::map<uintptr_t, Figure> figures;
    std::vector<std::string> log;
    uintptr_t controller{};
    bool frames_there{true}, breaks{};
    unsigned questions{}, searches{};
};
static inline Game game;
static inline NativeAccess native;

template<class T> static void Put(uintptr_t at, T value) { std::memcpy(reinterpret_cast<void*>(at), &value, sizeof(T)); }
static void Name(uintptr_t at, std::string_view name) {
    const auto known = std::find(game.names.begin(), game.names.end(), name);
    Put(at, static_cast<uint64_t>(known - game.names.begin()));
    if (known == game.names.end()) game.names.emplace_back(name);
}
static void Register() {
    const auto& l = native.l;
    game.items.assign(static_cast<size_t>(l.ItemStride) * (game.objects.size() + 1), 0);
    for (size_t i = 0; i < game.objects.size(); ++i) {
        Put(reinterpret_cast<uintptr_t>(game.items.data()) + i * l.ItemStride, game.objects[i]);
        Put(reinterpret_cast<uintptr_t>(game.items.data()) + i * l.ItemStride + l.ItemSerial, static_cast<uint32_t>(i + 100));
    }
    game.chunk = reinterpret_cast<uintptr_t>(game.items.data());
    Put(native.registry + l.RegistryItems, reinterpret_cast<uintptr_t>(&game.chunk));
    Put(native.registry + l.RegistryCount, static_cast<uint32_t>(game.objects.size()));
}
static uintptr_t Object(uintptr_t type, uintptr_t outer, std::string_view name) {
    // each on a page of its own, so one that goes is really gone
    const auto at = reinterpret_cast<uintptr_t>(VirtualAlloc(nullptr, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE));
    const auto& l = native.l;
    Put(at + l.ObjectClass, type); Put(at + l.ObjectOuter, outer); Put(at + l.ObjectIndex, static_cast<uint32_t>(game.objects.size()));
    Name(at + l.ObjectName, name);
    game.objects.push_back(at);
    return at;
}
static uintptr_t Kind(const std::string& path, uintptr_t super = 0) {
    const auto at = Object(0, 0, path.substr(path.find_last_of('.') + 1));
    Put(at + native.l.StructSuper, super);
    return game.paths[path] = at;
}
struct Field { const char* name; const char* type; int32_t offset, size; const char* of; };
static void Fields(uintptr_t owner, const std::vector<Field>& fields) {
    const auto& l = native.l;
    uintptr_t link = owner + l.StructProperties;
    for (const auto& f : fields) {
        const auto at = Object(0, owner, "field"), type = Object(0, 0, "field class");
        Name(at + l.PropertyName, f.name); Name(type + l.FieldClassName, f.type);
        Put(at + l.PropertyClass, type); Put(at + l.PropertyOffset, f.offset); Put(at + l.PropertySize, f.size); Put(at + l.PropertyDim, int32_t{1});
        if (f.of) Put(at + l.ObjectPropertyClass, game.paths.at(f.of));
        Put(link, at);
        link = at + l.PropertyNext;
    }
}
static void Function(const std::string& path, uint16_t size, uint16_t returned, const std::vector<Field>& fields) {
    const auto owner = game.paths.at(path.substr(0, path.find(':')));
    const auto at = Object(game.paths.at("/Script/CoreUObject.Function"), owner, path.substr(path.find(':') + 1));
    Put(at + native.l.FunctionCount, static_cast<uint8_t>(fields.size())); Put(at + native.l.FunctionSize, size); Put(at + native.l.FunctionReturn, returned);
    Fields(at, fields);
    game.paths[path] = at;
    game.functions[at] = path;
}

// ── what Anomaly's core offers ──
static AnomalyStatusV1 ANOMALY_CALL ReadMemory(void*, uintptr_t at, AnomalyMutableByteSpanV1 to) {
    __try { std::memcpy(to.data, reinterpret_cast<const void*>(at), to.size); return {}; } __except (EXCEPTION_EXECUTE_HANDLER) { return {ANOMALY_STATUS_V1_FAILED}; }
}
static void ANOMALY_CALL Log(void*, uint32_t, AnomalyStringViewV1 text) { game.log.emplace_back(text.data, text.size); }
static AnomalyStatusV1 ANOMALY_CALL NameOf(void*, uint32_t id, char* to, size_t* size) {
    if (id >= game.names.size() || game.names[id].size() + 1 > *size) return {ANOMALY_STATUS_V1_NOT_FOUND};
    *size = game.names[id].size() + 1;
    std::memcpy(to, game.names[id].c_str(), *size);
    return {};
}
static Handle Of(size_t index) { return {(uint64_t{index + 100} << 32) | (index + 1), 1}; }
static uintptr_t At(Handle handle) {
    const auto index = static_cast<uint32_t>(handle.id) - 1;
    return index < game.objects.size() && handle.id >> 32 == index + 100 ? game.objects[index] : 0;
}
static AnomalyStatusV1 ANOMALY_CALL SnapshotAt(void*, uint32_t index, AnomalyUe5ObjectSnapshotV1* to) {
    if (index >= game.objects.size() || !game.objects[index]) return {ANOMALY_STATUS_V1_NOT_FOUND};
    to->handle = Of(index);
    return {};
}
static AnomalyStatusV1 ANOMALY_CALL SnapshotBy(void*, Handle handle, AnomalyUe5ObjectSnapshotV1* to) { to->handle = handle; return {At(handle) ? 0u : ANOMALY_STATUS_V1_NOT_FOUND}; }
static AnomalyStatusV1 ANOMALY_CALL FindExact(void*, AnomalyStringViewV1 path, Handle* to) {
    const auto found = game.paths.find(std::string_view(path.data, path.size));
    if (found == game.paths.end()) return {ANOMALY_STATUS_V1_NOT_FOUND};
    for (size_t i = 0; i < game.objects.size(); ++i) if (game.objects[i] == found->second) { *to = Of(i); return {}; }
    return {ANOMALY_STATUS_V1_NOT_FOUND};
}
static AnomalyStatusV1 ANOMALY_CALL Invoke(void*, Handle object, Handle function, void* parameters, size_t size) {
    ++game.questions;
    const auto at = At(object);
    const auto known = game.functions.find(At(function));
    if (!at || known == game.functions.end()) return {ANOMALY_STATUS_V1_NOT_FOUND};
    if (game.breaks) return {ANOMALY_STATUS_V1_FAILED};
    const auto what = known->second.substr(known->second.find(':') + 1);
    const auto& figure = game.figures[at];
    const auto to = static_cast<uint8_t*>(parameters);
    if (what == "WasRecentlyRendered") to[4] = figure.timed;
    else if (what == "WasRecentlyRenderedOnScreen") to[4] = figure.framed;
    else if (what == "K2_GetComponentLocation") std::memcpy(to, &figure.at, 24);
    else if (what == "GetPlayerViewPoint") { const double view[6]{0, 0, 150, 0, 0, 0}; std::memcpy(to, view, sizeof(view)); }
    else if (what == "GetAttachParentActor") std::memcpy(to, &figure.attached, 8);
    else if (what == "GetOwner") std::memcpy(to, &figure.owner, 8);
    Check(size >= 5, "room for the answer");
    return {};
}
static AnomalyStatusV1 ANOMALY_CALL Player(void*, Handle* pawn, Handle* controller) {
    if (pawn || !game.controller) return {ANOMALY_STATUS_V1_UNAVAILABLE};
    for (size_t i = 0; i < game.objects.size(); ++i) if (game.objects[i] == game.controller) *controller = Of(i);
    return {};
}
static void __fastcall ForEachObject(uintptr_t klass, const uintptr_t* callback, bool, uint32_t, uint32_t) {
    ++game.searches;
    for (auto object : game.objects) if (object && native.IsA(object, klass)) reinterpret_cast<void(__fastcall*)(uintptr_t, uintptr_t*)>(callback[0])(callback[1], &object);
}
static inline AnomalyCoreServiceV1 core{sizeof(AnomalyCoreServiceV1), 1, nullptr, Log, ReadMemory};
static inline AnomalyUe5NamesServiceV1 names{sizeof(AnomalyUe5NamesServiceV1), 1, nullptr, NameOf};
static inline AnomalyUe5ObjectsServiceV1 objects{sizeof(AnomalyUe5ObjectsServiceV1), 1, nullptr, nullptr, nullptr, SnapshotAt, SnapshotBy, FindExact};
static inline AnomalyUe5ProcessEventServiceV1 events{sizeof(AnomalyUe5ProcessEventServiceV1), 1, nullptr, nullptr, nullptr, Invoke};
static inline AnomalyNtePlayerServiceV1 player{};

static void Build() {
    auto& l = native.l;
    l.ObjectFlags = 8; l.ObjectIndex = 12; l.ObjectClass = 16; l.ObjectName = 24; l.ObjectOuter = 32; l.StructSuper = 64; l.StructProperties = 80; l.StructSize = 88;
    l.PropertyClass = 128; l.PropertyNext = 136; l.PropertyName = 144; l.PropertyDim = 152; l.PropertySize = 156; l.PropertyOffset = 160; l.ObjectPropertyClass = l.StructPropertyType = 168;
    l.FieldClassName = 176; l.FunctionCount = 184; l.FunctionSize = 186; l.FunctionReturn = 188;
    l.RegistryItems = 0; l.RegistryCount = 8; l.ChunkSize = 65536; l.ItemStride = 24; l.ItemSerial = 16;
    game.registry.assign(64, 0);
    native.registry = reinterpret_cast<uintptr_t>(game.registry.data());
    player.struct_size = sizeof(player); player.get_object_handles = Player;
    native.core = &core; native.names = &names; native.objects = &objects; native.events = &events; native.player = &player; native.ready = true;
    native.profile.addresses_["ForEachObjectOfClass"] = reinterpret_cast<uintptr_t>(&ForEachObject);

    Kind("/Script/CoreUObject.Function");
    for (const char* s : {"/Script/CoreUObject.Vector", "/Script/CoreUObject.Rotator"}) Put(Kind(s) + l.StructSize, int32_t{24});
    const auto actor = Kind("/Script/Engine.Actor"), scene = Kind("/Script/Engine.SceneComponent"), primitive = Kind("/Script/Engine.PrimitiveComponent", scene);
    const auto skinned = Kind("/Script/Engine.SkinnedMeshComponent", primitive);
    Kind("/Script/HTGame.HTSkeletalMeshComponentBudgeted", Kind("/Script/Engine.SkeletalMeshComponent", skinned));
    Kind("/Script/Engine.Controller", actor); Kind("/Script/HTGame.HTPreviewActor", actor); Kind("/Script/HTGame.HTPlayerCharacter", actor); Kind("mesh");
    Fields(skinned, {{"SkeletalMesh", "ObjectProperty", 0x5b0, 8, nullptr}, {"SkinnedAsset", "ObjectProperty", 0x5b8, 8, nullptr}});
    const Field yes{"ReturnValue", "BoolProperty", 4, 1, nullptr};
    Function("/Script/Engine.PrimitiveComponent:WasRecentlyRendered", 5, 4, {{"Tolerance", "FloatProperty", 0, 4, nullptr}, yes});
    if (game.frames_there) Function("/Script/Engine.Actor:WasRecentlyRenderedOnScreen", 5, 4, {{"Frames", "IntProperty", 0, 4, nullptr}, yes});
    Function("/Script/Engine.SceneComponent:K2_GetComponentLocation", 24, 0, {{"ReturnValue", "StructProperty", 0, 24, "/Script/CoreUObject.Vector"}});
    Function("/Script/Engine.Controller:GetPlayerViewPoint", 48, UINT16_MAX, {{"Location", "StructProperty", 0, 24, "/Script/CoreUObject.Vector"}, {"Rotation", "StructProperty", 24, 24, "/Script/CoreUObject.Rotator"}});
    for (const char* f : {"GetAttachParentActor", "GetOwner"}) Function(std::string("/Script/Engine.Actor:") + f, 8, 0, {{"ReturnValue", "ObjectProperty", 0, 8, "/Script/Engine.Actor"}});
    game.controller = Object(game.paths.at("/Script/Engine.Controller"), 0, "controller");
}
struct Person { uintptr_t actor{}, component{}; };
static Person Somebody(const std::string& folder, uintptr_t menu = 0) {
    const auto package = Object(0, 0, "/Game/Characters/" + folder + "/SK_body"), mesh = Object(game.paths.at("mesh"), package, "SK_body");
    Person p{Object(game.paths.at("/Script/HTGame.HTPlayerCharacter"), 0, "actor")};
    p.component = Object(game.paths.at("/Script/HTGame.HTSkeletalMeshComponentBudgeted"), p.actor, "body");
    Put(p.component + 0x5b8, mesh);
    game.figures[p.actor].attached = menu;
    return p;
}
static void Shows(const Person& p, bool timed, bool framed, double away = 300) {
    auto& c = game.figures[p.component];
    c.timed = timed; c.at = {away, 0, 0};
    game.figures[p.actor].framed = framed;
}

// ── gachamod's side ──
static inline OnScreen screen;
static inline OnScreen::Board* page;
static void Open() {
    const auto memory = OpenFileMappingW(FILE_MAP_READ | FILE_MAP_WRITE, FALSE, (L"Local\\gachamod-nte-screen-" + std::to_wstring(GetCurrentProcessId())).c_str());
    page = memory ? static_cast<OnScreen::Board*>(MapViewOfFile(memory, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, 1024)) : nullptr;
    if (memory) CloseHandle(memory);
}
static inline unsigned frames;
static std::string Ask(DWORD later = 20) {
    Sleep(later);
    const auto asked = GetTickCount64();
    page->asked.store(asked);
    for (frames = 1; frames < 2000; ++frames) {
        screen.Tick(native);
        if (page->answered.load() >= asked) return std::string(page->names, page->length);
        if (page->state.load() == 2) return "off";
    }
    return "no answer";
}

static int Run(int count, char** with) {
    game.frames_there = count < 2 || std::string_view(with[1]) != "old";
    Build();
    const auto zero = Somebody("Player/051_Female"), zankou = Somebody("Player/036_zankou"), mint = Somebody("Player/019_mint"), passer = Somebody("NPC/001_man");
    const auto preview = Object(game.paths.at("/Script/HTGame.HTPreviewActor"), 0, "preview");
    const auto shown = Somebody("Player/078_Nitsa_fashion2", preview);
    Register();

    screen.Tick(native);
    Open();
    if (!page || page->magic != 0x4E534D47 || page->version != 1 || page->pid != GetCurrentProcessId() || page->state.load() != 1) { std::printf("FAILED: no page\n"); return 1; }
    for (int i = 0; i < 100; ++i) screen.Tick(native);
    Check(game.questions == 0 && game.searches == 0, "nobody asked, so the game isn't asked either");

    Check(Ask() == "", "nobody is drawn");
    Shows(zero, true, true); Shows(passer, true, true);
    Check(Ask() == "051_female", "in the world, and a passer-by isn't one");
    Shows(mint, true, false, 100);
    // without the answer in frames a shadow can only be told by where the camera looks
    Check(Ask() == (game.frames_there ? "051_female" : "019_mint\n051_female"), "a shadow in the picture");
    Shows(mint, true, false, -100);
    Check(Ask() == "051_female", "a shadow from behind the camera");
    Shows(mint, false, false); Shows(zankou, true, true, 150);
    Check(Ask() == "036_zankou\n051_female", "a cutscene with two, the nearer one first");
    // a menu pauses the game: the clock stands for the two, and the menu's own camera draws a third
    Shows(zero, true, false); Shows(zankou, true, false); Shows(shown, true, false);
    Check(Ask() == "078_nitsa_fashion2", "a character's page");
    Shows(shown, true, true);
    Check(Ask() == "078_nitsa_fashion2", "a character's page on the screen's own camera");
    if (game.frames_there) { Shows(shown, true, false); Check(Ask() == "", "a menu that proved itself and shows nobody"); }
    Shows(shown, false, false); Shows(zero, true, true); Shows(zankou, false, false);
    Check(Ask() == "051_female", "back in the world");

    // one is destroyed, and one's memory goes in the middle of a search
    Put(zero.component + native.l.ObjectFlags, 0x40000000u);
    Check(Ask() == "", "a destroyed one still says it was drawn");
    Put(zero.component + native.l.ObjectFlags, 0u);
    screen.search_at_ = 0;
    Sleep(20);
    page->asked.store(GetTickCount64());
    screen.Tick(native);
    Check(screen.step_ == OnScreen::Step::Sort, "the search is over, the sorting comes");
    for (auto& object : game.objects) if (object == zankou.component) { VirtualFree(reinterpret_cast<void*>(object), 0, MEM_RELEASE); object = 0; }
    Register();
    for (int i = 0; i < 100; ++i) screen.Tick(native);
    Check(std::string(page->names, page->length) == "051_female" && page->state.load() == 1, "a model that went");

    // a street full of people
    for (int i = 0; i < 3000; ++i) Put(Object(game.paths.at("/Script/HTGame.HTSkeletalMeshComponentBudgeted"), passer.actor, "body") + 0x5b8, *reinterpret_cast<uintptr_t*>(passer.component + 0x5b8));
    Register();
    screen.search_at_ = 0;
    Check(Ask() == "051_female", "3,000 more models");
    std::printf("3,000 models: %u frames, search %llu us, all %llu us, longest frame %llu us\n", frames, screen.search_took_, screen.spent_, screen.longest_);
    Check(frames > 2 && frames < 60, "spread over some frames");
    Check(Ask() == "051_female", "and again");
    std::printf("asked again: %u frames, all %llu us\n", frames, screen.spent_);

    // the engine's names are gone for a moment, as when Anomaly looks at the game anew
    const auto away = std::exchange(game.paths["/Script/Engine.SkeletalMeshComponent"], 0);
    screen.search_at_ = 0;
    Check(Ask() == "no answer" && page->state.load() == 1, "no answer, and no end either");
    game.paths["/Script/Engine.SkeletalMeshComponent"] = away;
    Check(Ask() == "051_female", "and it answers again");

    game.breaks = true;
    Check(Ask() == "off", "the first failure ends it");
    const auto asked = game.questions;
    for (int i = 0; i < 100; ++i) { page->asked.store(GetTickCount64()); screen.Tick(native); }
    Check(game.questions == asked, "and it stays quiet");
    Check(std::count_if(game.log.begin(), game.log.end(), [](const std::string& s) { return s.starts_with("onscreen=off"); }) == 1, "said once");

    UnmapViewOfFile(page);
    screen.Close();
    Open();
    Check(!page, "the page goes with the plugin");
    for (const auto& line : game.log) std::printf("  %s\n", line.c_str());
    std::printf("%d failed\n", failed);
    return failed;
}
}; // OnScreenWorld
} // namespace mod_manager

int main(int count, char** with) { return mod_manager::OnScreenWorld::Run(count, with); }
