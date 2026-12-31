// Add-on to add-on calls: one command, without parameters, that every add-on offers.
#include "cpp/addons.h"
#include "archicad/src/addons/bridge.rs.h"

namespace {
constexpr GSType kCall = 0x5253434C; // 'RSCL'
constexpr Int32 kVersion = 1;

GSErrCode onCall(GSHandle, GSPtr, bool) {
    const arc::Stay stay;
    return arc_on_call() ? NoError : APIERR_GENERAL;
}
} // namespace

// Failures are ignored: an add-on that cannot be called still has to load.
void arc_addons_register() {
#if defined(ServerMainVers_2700)
    ACAPI_AddOnAddOnCommunication_RegisterSupportedService(kCall, kVersion);
#else
    ACAPI_Register_SupportedService(kCall, kVersion);
#endif
}

void arc_addons_install() {
#if defined(ServerMainVers_2700)
    ACAPI_AddOnIntegration_InstallModulCommandHandler(kCall, kVersion, onCall);
#else
    ACAPI_Install_ModulCommandHandler(kCall, kVersion, onCall);
#endif
}

void arc_addons_call(std::uint32_t developer_id, std::uint32_t local_id) {
    API_ModulID id = {};
    id.developerID = static_cast<GSType>(developer_id);
    id.localID = static_cast<GSType>(local_id);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_AddOnAddOnCommunication_Call(&id, kCall, kVersion, nullptr, nullptr, true));
#else
    arc::check(ACAPI_Command_Call(&id, kCall, kVersion, nullptr, nullptr, true));
#endif
}
