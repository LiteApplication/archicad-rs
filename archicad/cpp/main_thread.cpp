// A command this add-on sends to itself, to get from a working thread into the main event loop.
// It carries nothing: the closures are queued on the Rust side.
#include "cpp/main_thread.h"
#include "archicad/src/main_thread/bridge.rs.h"

#include "BM.hpp"
#include "RS.hpp"

namespace {
constexpr GSType kPosted = 0x52535054; // 'RSPT'
constexpr Int32 kVersion = 1;

// Written on the main thread before the first post, only read afterwards.
API_ModulID self = {};

GSErrCode onPosted(GSHandle, GSPtr, bool) {
    const arc::Stay stay;
    arc_main_thread_drain();
    return NoError;
}

GSErrCode test(const API_ModulID &id) {
#if defined(ServerMainVers_2700)
    return ACAPI_AddOnAddOnCommunication_Test(&id, kPosted, kVersion);
#else
    return ACAPI_Command_Test(&id, kPosted, kVersion);
#endif
}

GSType swapped(std::uint32_t value) {
    return static_cast<GSType>((value >> 24) | ((value >> 8) & 0xFF00) | ((value << 8) & 0xFF0000) | (value << 24));
}
} // namespace

// Failures are ignored: arc_main_thread_enable finds them.
void arc_main_thread_register() {
#if defined(ServerMainVers_2700)
    ACAPI_AddOnAddOnCommunication_RegisterSupportedService(kPosted, kVersion);
#else
    ACAPI_Register_SupportedService(kPosted, kVersion);
#endif
}

void arc_main_thread_install() {
#if defined(ServerMainVers_2700)
    ACAPI_AddOnIntegration_InstallModulCommandHandler(kPosted, kVersion, onPosted);
#else
    ACAPI_Install_ModulCommandHandler(kPosted, kVersion, onPosted);
#endif
}

void arc_main_thread_enable() {
    // The API does not tell an add-on its own identifier; its 'MDID' resource has it.
    GSHandle data = RSLoadResource('MDID', ACAPI_GetOwnResModule(), 32500);
    if (data == nullptr)
        throw std::runtime_error("the add-on has no 'MDID' resource");
    std::uint32_t ids[2] = {};
    const bool complete = BMhGetSize(data) >= static_cast<GSSize>(sizeof ids);
    if (complete)
        std::memcpy(ids, *data, sizeof ids);
    BMhKill(&data);
    if (!complete)
        throw std::runtime_error("the add-on's 'MDID' resource is too short");

    API_ModulID id = {};
    id.developerID = static_cast<GSType>(ids[0]);
    id.localID = static_cast<GSType>(ids[1]);
    GSErrCode err = test(id);
    if (err != NoError) {
        // The resource may be stored in the other byte order.
        API_ModulID other = {};
        other.developerID = swapped(ids[0]);
        other.localID = swapped(ids[1]);
        if (test(other) == NoError) {
            id = other;
            err = NoError;
        }
    }
    arc::check(err);
    self = id;
    // Unloading would pull the code from under the threads.
    arc::keepLoaded();
}

void arc_main_thread_post() {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_AddOnAddOnCommunication_CallFromEventLoop(&self, kPosted, kVersion, nullptr, true, nullptr));
#else
    arc::check(ACAPI_Command_CallFromEventLoop(&self, kPosted, kVersion, nullptr, true, nullptr));
#endif
}
