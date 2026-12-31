#include "cpp/progress.h"
#include "archicad/src/progress/bridge.rs.h"

void arc_pw_open(rust::Str title, std::int32_t phases) {
    const GS::UniString text = arc::uni(title);
    // Archicad 25 and 26 document a short here: an Int32 reads the same on their little-endian targets.
    Int32 count = phases;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProcessWindow_InitProcessWindow(&text, &count));
#else
    arc::check(ACAPI_Interface(APIIo_InitProcessWindowID, const_cast<GS::UniString *>(&text), &count));
#endif
}

void arc_pw_next_phase(rust::Str subtitle, std::int32_t max) {
    const GS::UniString text = arc::uni(subtitle);
    Int32 limit = max;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProcessWindow_SetNextProcessPhase(&text, &limit));
#else
    arc::check(ACAPI_Interface(APIIo_SetNextProcessPhaseID, const_cast<GS::UniString *>(&text), &limit));
#endif
}

void arc_pw_set(std::int32_t value) {
    Int32 number = value;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProcessWindow_SetProcessValue(&number));
#else
    arc::check(ACAPI_Interface(APIIo_SetProcessValueID, &number));
#endif
}

bool arc_pw_canceled() {
#if defined(ServerMainVers_2700)
    const GSErrCode err = ACAPI_ProcessWindow_IsProcessCanceled();
#else
    const GSErrCode err = ACAPI_Interface(APIIo_IsProcessCanceledID);
#endif
    if (err == APIERR_CANCEL)
        return true;
    arc::check(err);
    return false;
}

void arc_pw_close() {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProcessWindow_CloseProcessWindow());
#else
    arc::check(ACAPI_Interface(APIIo_CloseProcessWindowID));
#endif
}
