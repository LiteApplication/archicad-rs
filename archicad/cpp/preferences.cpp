#include "cpp/preferences.h"
#include "archicad/src/preferences/bridge.rs.h"

namespace {
GSErrCode readPreferences(Int32 *version, GSSize *size, void *data, unsigned short *sign) {
#if defined(ServerMainVers_2700)
    return ACAPI_Preferences_Platform(version, size, data, sign);
#else
    return ACAPI_GetPreferences_Platform(version, size, data, sign);
#endif
}

// The plan file format of an Archicad older than this one.
API_FTypeID planFile(std::uint32_t archicad) {
    switch (archicad) {
    case 23:
        return APIFType_PlanFile2300;
    case 24:
        return APIFType_PlanFile2400;
#if defined(ServerMainVers_2600)
    case 25:
        return APIFType_PlanFile2500;
#endif
#if defined(ServerMainVers_2700)
    case 26:
        return APIFType_PlanFile2600;
#endif
#if defined(ServerMainVers_2800)
    case 27:
        return APIFType_PlanFile2700;
#endif
#if defined(ServerMainVers_2900)
    case 28:
        return APIFType_PlanFile2800;
#endif
#if defined(ServerMainVers_3000)
    case 29:
        return APIFType_PlanFile2900;
#endif
    default:
        throw std::invalid_argument("no older plan file format for Archicad " +
                                    std::to_string(archicad));
    }
}
} // namespace

std::int32_t arc_load_preferences(rust::Vec<std::uint8_t> &data, bool &foreign) {
    Int32 version = 0;
    GSSize size = 0;
    unsigned short sign = GS::Act_Platform_Sign;
    // The size first: the DevKit writes that many bytes into the buffer it is given.
    arc::check(readPreferences(&version, &size, nullptr, &sign));
    if (version == 0)
        return 0;
    if (size > 0) {
        std::vector<std::uint8_t> buffer(static_cast<std::size_t>(size));
        arc::check(readPreferences(&version, &size, buffer.data(), &sign));
        data.reserve(buffer.size());
        for (const std::uint8_t byte : buffer)
            data.push_back(byte);
    }
    foreign = sign != GS::Act_Platform_Sign;
    return version;
}

void arc_save_preferences(std::int32_t version, rust::Slice<const std::uint8_t> data) {
    arc::check(
        ACAPI_SetPreferences(version, static_cast<GSSize>(data.size()), data.data()));
}

void arc_save_old_preferences(std::uint32_t archicad, std::int32_t version,
                              rust::Slice<const std::uint8_t> data) {
    const API_FTypeID format = planFile(archicad);
    const GSSize size = static_cast<GSSize>(data.size());
#if defined(ServerMainVers_2800)
    arc::check(ACAPI_Preferences_SetOldVersion(version, size, data.data(),
                                               GS::Act_Platform_Sign, format));
#elif defined(ServerMainVers_2700)
    arc::check(ACAPI_Preferences_OldVersion(version, size, data.data(),
                                            GS::Act_Platform_Sign, format));
#else
    arc::check(ACAPI_SetPreferences_OldVersion(version, size, data.data(),
                                               GS::Act_Platform_Sign, format));
#endif
}
