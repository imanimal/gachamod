#pragma once
// gachamod: a file of its own. Tells gachamod which characters the game draws right now: in the world, a fight, a cutscene, a menu.
// gachamod asks through a page of memory both can see and gets the names there. Nobody asks: nothing is done but one look at that page a frame.
// The rules are in on_screen_rules.hpp, what only the game can answer is here. All of it runs on the Game thread, about 0.1 ms of a frame
// but for the search for all models. A question that fails inside the game ends it for this run of the game, and so does something that isn't
// there five times in a row. The redraw never waits for it.
#include "native_access.hpp"
#include "on_screen_rules.hpp"
#include <atomic>
#include <cmath>
#include <cstring>
#include <unordered_map>

namespace mod_manager {
class OnScreen {
    friend struct OnScreenWorld; // tests/on_screen_world.cpp
    using Vector = on_screen::Vector;
    using Parameter = NativeAccess::Parameter;
    // gachamod reads and writes this too (crates/gacha-core/src/paks/anomaly.rs). Another layout gets another version.
    struct Board {
        uint32_t magic, version, pid;
        std::atomic<uint32_t> state;    // 1: it answers, 2: not any more in this run
        std::atomic<uint64_t> asked;    // from gachamod, GetTickCount64
        std::atomic<uint64_t> answered; // when the look at the game began that the names are from
        std::atomic<uint32_t> turn;     // odd while the names are being written
        uint32_t length;
        char names[984];                // "051_female\n036_zankou", the biggest first
    };
    static_assert(sizeof(Board) == 1024 && offsetof(Board, asked) == 16 && offsetof(Board, turn) == 32 && offsetof(Board, names) == 40);
    static_assert(std::atomic<uint64_t>::is_always_lock_free && std::atomic<uint32_t>::is_always_lock_free);
    // A function of the game, checked against what is expected of it before its first use.
    struct Question { const char* path; uint16_t size, returned; std::vector<Parameter> shape; Handle function{}; bool unknown{}; };
    struct Found { Handle component{}, actor{}; size_t who{}; bool menu{}; };
    struct Addresses { std::vector<uintptr_t> values; bool failed{}; };
    struct Callback { uintptr_t callable{}, context{}; };
    enum class Step { Rest, Search, Sort, Look };
    struct NotThere { const char* what; };
    static constexpr uint64_t FrameShare = 100; // microseconds

    NativeAccess* n_{};
    HANDLE memory_{};
    Board* board_{};
    uint64_t open_at_{}, search_at_{}, heard_{}, begun_{};
    bool off_{};
    unsigned missed_{};
    Step step_{Step::Rest};
    size_t at_{};
    uint32_t mesh_at_{};
    uintptr_t component_class_{}, actor_class_{}, menu_class_{}, simple_class_{};
    Addresses all_;
    std::vector<Found> models_;
    std::vector<on_screen::Model> seen_;
    std::vector<std::string> names_;
    std::unordered_map<uint64_t, size_t> packages_; // a package's name in the game to the place in names_ plus one, 0 for nobody's
    std::unordered_map<uintptr_t, bool> menus_;
    on_screen::Camera camera_;
    bool camera_known_{};
    on_screen::Proven proven_;
    uint64_t search_took_{}, spent_{}, longest_{};
    std::string said_;
    unsigned lines_{};

    Question timed_{"/Script/Engine.PrimitiveComponent:WasRecentlyRendered", 5, 4, {{"Tolerance", "FloatProperty", 0, 4}, {"ReturnValue", "BoolProperty", 4, 1}}};
    // Epic's pages about Unreal don't know this one, so it seems to be the game's own, and nobody has seen it answer yet. By its name and its
    // count of frames it leaves out shadows and goes on while the world's clock stands. The rules do without it until it has said yes once.
    Question framed_{"/Script/Engine.Actor:WasRecentlyRenderedOnScreen", 5, 4, {{"Frames", "IntProperty", 0, 4}, {"ReturnValue", "BoolProperty", 4, 1}}};
    Question place_{"/Script/Engine.SceneComponent:K2_GetComponentLocation", 24, 0, {{"ReturnValue", "StructProperty", 0, 24, {}, "/Script/CoreUObject.Vector"}}};
    Question view_{"/Script/Engine.Controller:GetPlayerViewPoint", 48, UINT16_MAX, {{"Location", "StructProperty", 0, 24, {}, "/Script/CoreUObject.Vector"}, {"Rotation", "StructProperty", 24, 24, {}, "/Script/CoreUObject.Rotator"}}};
    Question attached_{"/Script/Engine.Actor:GetAttachParentActor", 8, 0, {{"ReturnValue", "ObjectProperty", 0, 8, "/Script/Engine.Actor"}}};
    Question owner_{"/Script/Engine.Actor:GetOwner", 8, 0, {{"ReturnValue", "ObjectProperty", 0, 8, "/Script/Engine.Actor"}}};

    static uint64_t Microseconds() {
        static const uint64_t per_second = [] { LARGE_INTEGER value; QueryPerformanceFrequency(&value); return static_cast<uint64_t>(value.QuadPart); }();
        LARGE_INTEGER value;
        QueryPerformanceCounter(&value);
        return static_cast<uint64_t>(value.QuadPart) * 1000 / (per_second / 1000);
    }
    // A model that went since the search may lie in memory that is gone.
    template<class T> static bool Peek(uintptr_t at, T& out) noexcept {
        if (at <= 65536) return false;
        __try { std::memcpy(&out, reinterpret_cast<const void*>(at), sizeof(T)); return true; }
        __except (EXCEPTION_EXECUTE_HANDLER) { return false; }
    }
    static void __fastcall Collect(void* context, uintptr_t* object) noexcept {
        auto& all = *static_cast<Addresses*>(context);
        try { if (!all.failed && object && *object) all.values.push_back(*object); } catch (...) { all.failed = true; }
    }
    // Without the templates of classes (RF_ClassDefaultObject, RF_ArchetypeObject), as the redraw does it.
    static bool ForEach(uintptr_t fn, uintptr_t klass, const Callback* callback) noexcept {
        __try { reinterpret_cast<void(__fastcall*)(uintptr_t, const Callback*, bool, uint32_t, uint32_t)>(fn)(klass, callback, true, 0x30u, 0); return true; }
        __except (EXCEPTION_EXECUTE_HANDLER) { return false; }
    }

    // The page, for this Windows user only. The game may run as administrator and gachamod not, so the rights are said outright.
    bool Open() {
        HANDLE token{};
        if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &token)) return false;
        alignas(TOKEN_USER) std::array<uint8_t, sizeof(TOKEN_USER) + SECURITY_MAX_SID_SIZE> user{};
        alignas(ACL) std::array<uint8_t, sizeof(ACL) + sizeof(ACCESS_ALLOWED_ACE) + SECURITY_MAX_SID_SIZE> list{};
        DWORD size{};
        const bool known = GetTokenInformation(token, TokenUser, user.data(), static_cast<DWORD>(user.size()), &size) != FALSE;
        CloseHandle(token);
        const auto acl = reinterpret_cast<ACL*>(list.data());
        SECURITY_DESCRIPTOR rights{};
        if (!known || !InitializeAcl(acl, static_cast<DWORD>(list.size()), ACL_REVISION) ||
            !AddAccessAllowedAce(acl, ACL_REVISION, FILE_MAP_READ | FILE_MAP_WRITE, reinterpret_cast<const TOKEN_USER*>(user.data())->User.Sid) ||
            !InitializeSecurityDescriptor(&rights, SECURITY_DESCRIPTOR_REVISION) || !SetSecurityDescriptorDacl(&rights, TRUE, acl, FALSE)) return false;
        SECURITY_ATTRIBUTES attributes{sizeof(attributes), &rights, FALSE};
        const auto name = L"Local\\gachamod-nte-screen-" + std::to_wstring(GetCurrentProcessId());
        memory_ = CreateFileMappingW(INVALID_HANDLE_VALUE, &attributes, PAGE_READWRITE, 0, sizeof(Board), name.c_str());
        // somebody else's page of that name is never written to
        const bool taken = GetLastError() == ERROR_ALREADY_EXISTS;
        if (memory_ && !taken) board_ = static_cast<Board*>(MapViewOfFile(memory_, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, sizeof(Board)));
        if (!board_) {
            if (memory_) CloseHandle(memory_);
            memory_ = nullptr;
            return false;
        }
        board_->magic = 0x4E534D47; board_->version = 1; board_->pid = GetCurrentProcessId();
        board_->state.store(1, std::memory_order_release);
        return true;
    }
    void Say(uint32_t level, const std::string& text) const noexcept {
        if (n_->core->log) n_->core->log(n_->core->user, level, anomaly::sdk::StringView(text));
    }
    void TurnOff(const char* why) noexcept {
        off_ = true;
        board_->state.store(2, std::memory_order_release);
        try { Say(ANOMALY_CORE_LOG_LEVEL_V1_WARNING, std::string("onscreen=off for this run of the game, it failed or isn't there: ") + why); } catch (...) {}
    }

    uintptr_t Class(std::string_view path) const {
        const auto value = n_->Resolve(n_->Find(path));
        if (!value) throw NotThere{"a class of the engine"};
        return value;
    }
    // Where every object of this class keeps the pointer of that name.
    uint32_t PointerAt(uintptr_t klass, std::string_view name) const {
        uintptr_t field{};
        if (!n_->Read(klass + n_->l.StructProperties, field)) return 0;
        for (unsigned i = 0; field && i < 4096; ++i) {
            if (n_->Name(field + n_->l.PropertyName) == name) {
                uintptr_t type{}; int32_t size{}, offset{};
                return n_->Read(field + n_->l.PropertyClass, type) && n_->Name(type + n_->l.FieldClassName) == "ObjectProperty" &&
                    n_->Read(field + n_->l.PropertySize, size) && size == sizeof(uintptr_t) &&
                    n_->Read(field + n_->l.PropertyOffset, offset) && offset > 0 && offset < 65536 ? static_cast<uint32_t>(offset) : 0;
            }
            if (!n_->Read(field + n_->l.PropertyNext, field)) return 0;
        }
        return 0;
    }
    Handle HandleOf(uintptr_t object) const {
        uint32_t index{}; AnomalyUe5ObjectSnapshotV1 snapshot{sizeof(snapshot)};
        if (!n_->Read(object + n_->l.ObjectIndex, index) || n_->objects->snapshot_at(n_->objects->user, index, &snapshot).code ||
            n_->Resolve(snapshot.handle) != object) return {};
        return snapshot.handle;
    }
    // Not destroyed. One that is stays in memory for a while, and stays "drawn a moment ago" while the clock stands (the flags of the redraw).
    bool Alive(Handle handle) const {
        const auto object = n_->Resolve(handle);
        uint32_t flags{};
        return object && n_->Read(object + n_->l.ObjectFlags, flags) && !(flags & 0x4001b400u);
    }
    // False: no answer from this object, it may be gone.
    template<class T> bool Ask(Question& question, Handle object, T& parameters) {
        static_assert(sizeof(T) <= 48);
        if (question.unknown || !object.id || sizeof(T) < question.size) return false;
        if (!question.function.id) {
            if (!n_->Resolve(object)) return false;
            question.function = n_->ValidateFunction(object, question.path, question.size, question.shape, question.returned);
            if (!question.function.id) { question.unknown = true; return false; }
        }
        const auto code = n_->events->invoke(n_->events->user, object, question.function, &parameters, sizeof(T)).code;
        if (code == ANOMALY_STATUS_V1_FAILED) throw "a question to the game failed";
        if (code) question.function = {};
        return code == 0;
    }

    size_t WhoseModel(uintptr_t package) {
        uint64_t name{};
        if (!Peek(package + n_->l.ObjectName, name)) return 0;
        const auto known = packages_.find(name);
        if (known != packages_.end()) return known->second;
        const auto path = n_->Name(package + n_->l.ObjectName);
        if (path.empty()) return 0;
        const auto who = on_screen::CharacterOf(path);
        size_t place{};
        if (!who.empty()) {
            place = static_cast<size_t>(std::find(names_.begin(), names_.end(), who) - names_.begin()) + 1;
            if (place > names_.size()) names_.push_back(who);
        }
        packages_.emplace(name, place);
        return place;
    }
    // A menu shows a character through an actor with a camera of its own, and the character hangs on it.
    bool InMenu(uintptr_t actor) {
        if (const auto known = menus_.find(actor); known != menus_.end()) return known->second;
        bool menu{};
        auto at = actor;
        for (unsigned i = 0; at && !menu && i < 4; ++i) {
            menu = n_->IsA(at, menu_class_) || n_->IsA(at, simple_class_);
            const auto handle = HandleOf(at);
            uintptr_t next{};
            if (!menu && (!Ask(attached_, handle, next) || !next)) Ask(owner_, handle, next);
            at = next;
        }
        menus_.emplace(actor, menu);
        return menu;
    }
    void Keep(uintptr_t address, size_t who) {
        Found model{HandleOf(address), {}, who};
        if (!model.component.id || !n_->IsA(address, component_class_)) return;
        auto outer = address;
        for (unsigned i = 0; i < 4 && n_->Read(outer + n_->l.ObjectOuter, outer) && outer; ++i) {
            if (!n_->IsA(outer, actor_class_)) continue;
            model.actor = HandleOf(outer);
            model.menu = InMenu(outer);
            break;
        }
        models_.push_back(model);
    }

    void Search() {
        for (auto* question : {&timed_, &framed_, &place_, &view_, &attached_, &owner_}) question->unknown = false;
        component_class_ = Class("/Script/Engine.SkeletalMeshComponent");
        actor_class_ = Class("/Script/Engine.Actor");
        menu_class_ = n_->Resolve(n_->Find("/Script/HTGame.HTPreviewActor"));
        simple_class_ = n_->Resolve(n_->Find("/Script/HTGame.HTUIShowSimpleCharacter"));
        if (!mesh_at_ && !(mesh_at_ = PointerAt(Class("/Script/Engine.SkinnedMeshComponent"), "SkinnedAsset"))) throw NotThere{"the place of a model's mesh"};
        all_.values.clear();
        const auto fn = n_->profile.Address("ForEachObjectOfClass");
        const Callback callback{reinterpret_cast<uintptr_t>(&Collect), reinterpret_cast<uintptr_t>(&all_)};
        if (!fn) throw NotThere{"the list of models"};
        if (!ForEach(fn, component_class_, &callback) || all_.failed) throw "the list of models can't be read";
        models_.clear();
        menus_.clear();
        at_ = 0;
    }
    bool Sort(uint64_t since) {
        while (at_ < all_.values.size()) {
            const auto address = all_.values[at_++];
            uintptr_t mesh{}, package{};
            if (Peek(address + mesh_at_, mesh) && Peek(mesh + n_->l.ObjectOuter, package)) {
                if (const auto who = WhoseModel(package); who && models_.size() < 256) { Keep(address, who - 1); if (Microseconds() - since > FrameShare) break; }
            }
            if (at_ % 16 == 0 && Microseconds() - since > FrameShare) break;
        }
        if (at_ < all_.values.size()) return false;
        at_ = 0;
        return true;
    }
    bool See() {
        Handle controller{};
        if (n_->player->get_object_handles(n_->player->user, nullptr, &controller).code) return false;
        struct { Vector at; double pitch, yaw, roll; } view{};
        if (!Ask(view_, controller, view)) return false;
        constexpr double radians = 3.14159265358979323846 / 180;
        const auto level = std::cos(view.pitch * radians);
        camera_ = {view.at, {level * std::cos(view.yaw * radians), level * std::sin(view.yaw * radians), std::sin(view.pitch * radians)}};
        return std::isfinite(camera_.at.x + camera_.at.y + camera_.at.z + camera_.forward.x + camera_.forward.y + camera_.forward.z);
    }
    bool Look(uint64_t since) {
        if (at_ == 0) { seen_.clear(); camera_known_ = See(); }
        while (at_ < models_.size()) {
            const auto& model = models_[at_++];
            struct { float seconds; bool result; } timed{0.5f, false};
            const bool answered = Alive(model.component) && Ask(timed_, model.component, timed);
            if (timed_.unknown) throw NotThere{"WasRecentlyRendered as it is known"};
            if (answered && timed.result) {
                struct { int32_t frames; bool result; } framed{10, false};
                Ask(framed_, model.actor, framed);
                Vector feet;
                const bool placed = camera_known_ && Ask(place_, model.component, feet);
                seen_.push_back({model.who, model.menu, true, framed.result, placed ? on_screen::Size(camera_, feet) : 1.0});
            }
            if (Microseconds() - since > FrameShare) break;
        }
        return at_ >= models_.size();
    }
    void Answer() {
        std::string text;
        for (const auto who : on_screen::Drawn(seen_, proven_)) {
            if (text.size() + names_[who].size() + 1 > sizeof(Board::names)) break;
            if (!text.empty()) text += '\n';
            text += names_[who];
        }
        const auto turn = board_->turn.load(std::memory_order_relaxed);
        board_->turn.store(turn + 1, std::memory_order_relaxed);
        std::atomic_thread_fence(std::memory_order_release);
        std::memcpy(board_->names, text.data(), text.size());
        board_->length = static_cast<uint32_t>(text.size());
        board_->answered.store(begun_, std::memory_order_relaxed);
        board_->turn.store(turn + 2, std::memory_order_release);
        missed_ = 0;

        // one line for each change, so a run of the game shows what each answer came from and what it cost
        std::replace(text.begin(), text.end(), '\n', ',');
        if (text.empty()) text = "nobody";
        if (text == said_ || lines_ >= 300) return;
        ++lines_;
        said_ = text;
        const auto count = [&](auto what) { return std::to_string(std::count_if(seen_.begin(), seen_.end(), what)); };
        Say(ANOMALY_CORE_LOG_LEVEL_V1_INFO, "onscreen=" + text + " models=" + std::to_string(models_.size()) +
            " of-menus=" + std::to_string(std::count_if(models_.begin(), models_.end(), [](const Found& m) { return m.menu; })) +
            " timed=" + count([](const on_screen::Model&) { return true; }) + " timed-menus=" + count([](const on_screen::Model& m) { return m.menu; }) +
            " framed=" + count([](const on_screen::Model& m) { return m.framed; }) + " framed-menus=" + count([](const on_screen::Model& m) { return m.framed && m.menu; }) +
            " frames-known=" + (framed_.unknown ? "never" : proven_.world && proven_.menu ? "both" : proven_.world ? "world" : proven_.menu ? "menus" : "not-yet") +
            " camera=" + (camera_known_ ? "yes" : "no") + " searched=" + std::to_string(all_.values.size()) + " search-us=" + std::to_string(search_took_) +
            " all-us=" + std::to_string(spent_) + " longest-frame-us=" + std::to_string(longest_));
    }

public:
    // Once a frame.
    void Tick(NativeAccess& native) noexcept {
        if (off_ || !native.ready) return;
        n_ = &native;
        const auto now = GetTickCount64();
        if (!board_) {
            if (now < open_at_) return;
            open_at_ = now + 1000;
            if (!Open()) return;
        }
        if (step_ == Step::Rest) {
            const auto asked = board_->asked.load(std::memory_order_acquire);
            if (asked == heard_ || !on_screen::Wanted(now, asked)) return;
            heard_ = asked;
            begun_ = now;
            spent_ = longest_ = 0;
            step_ = now >= search_at_ ? Step::Search : Step::Look;
            at_ = 0;
        }
        try {
            const auto since = Microseconds();
            bool done{};
            if (step_ == Step::Search) { Search(); step_ = Step::Sort; search_took_ = Microseconds() - since; search_at_ = now + on_screen::NextSearch(search_took_); }
            else if (step_ == Step::Sort) { if (Sort(since)) step_ = Step::Look; }
            else done = Look(since);
            const auto took = Microseconds() - since;
            spent_ += took;
            longest_ = std::max(longest_, took);
            if (done) { step_ = Step::Rest; Answer(); }
        } catch (const NotThere& missing) {
            step_ = Step::Rest;
            search_at_ = 0;
            if (++missed_ == 5) TurnOff(missing.what);
        } catch (const char* why) { TurnOff(why); } catch (...) { TurnOff("it failed inside"); }
    }
    // After the last frame, when the plugin goes.
    void Close() noexcept {
        if (board_) UnmapViewOfFile(board_);
        if (memory_) CloseHandle(memory_);
        board_ = nullptr;
        memory_ = nullptr;
        step_ = Step::Rest;
        search_at_ = open_at_ = heard_ = missed_ = 0;
    }
};
} // namespace mod_manager
