// Included first by every translation unit: GS allocators must come before anything else.
#pragma once
#if defined(_MSC_VER) && !defined(WINDOWS)
#define WINDOWS
#endif
#if defined(WINDOWS)
#include "Win32Interface.hpp"
#endif
#include "GSNew.hpp"
#include "GSMalloc.hpp"
#include "ACAPinc.h"
#include "UniString.hpp"

#include <cstdint>
#include <cstring>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>

#include "rust/cxx.h"

struct ArcGuid {
    std::uint8_t bytes[16];
};
static_assert(sizeof(API_Guid) == sizeof(ArcGuid), "unexpected API_Guid layout");

// Turn every C++ exception into a Rust error instead of terminating Archicad.
namespace rust {
namespace behavior {
template <typename Try, typename Fail>
static void trycatch(Try &&func, Fail &&fail) noexcept try {
    func();
} catch (const std::exception &e) {
    fail(e.what());
} catch (...) {
    fail("unknown C++ exception");
}
} // namespace behavior
} // namespace rust

namespace arc {
inline API_Guid toApi(const ArcGuid &g) {
    API_Guid out;
    std::memcpy(&out, g.bytes, sizeof out);
    return out;
}
inline ArcGuid fromApi(const API_Guid &g) {
    ArcGuid out;
    std::memcpy(out.bytes, &g, sizeof g);
    return out;
}
inline GS::UniString uni(rust::Str s) {
    return GS::UniString(std::string(s.data(), s.size()).c_str(), CC_UTF8);
}
inline rust::String str(const GS::UniString &s) {
    auto utf8 = s.ToCStr(0, MaxUSize, CC_UTF8);
    return rust::String::lossy(utf8.Get());
}
inline void check(GSErrCode err) {
    if (err != NoError)
        throw std::runtime_error("ACAPI:" + std::to_string(static_cast<long long>(err)));
}
} // namespace arc
