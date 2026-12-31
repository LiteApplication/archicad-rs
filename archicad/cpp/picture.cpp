#include "cpp/picture.h"
#include "archicad/src/picture/bridge.rs.h"

#include <algorithm>
#include <cmath>

namespace {
// Frees the handles of a memo, also when something fails.
struct Memo {
    API_ElementMemo data = {};
    ~Memo() { ACAPI_DisposeElemMemoHdls(&data); }
};

API_PictureFormat pictureFormat(std::uint8_t format) {
    switch (format) {
    case 0: return APIPictForm_PNG;
    case 1: return APIPictForm_JPEG;
    case 2: return APIPictForm_GIF;
    case 3: return APIPictForm_Bitmap;
    case 4: return APIPictForm_TIFF;
    default: throw std::runtime_error("unknown picture format");
    }
}

// Archicad creates elements on stories that do not exist.
void requireStory(short index) {
    API_StoryInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectSetting_GetStorySettings(&info));
#else
    arc::check(ACAPI_Environment(APIEnv_GetStorySettingsID, &info));
#endif
    if (info.data != nullptr)
        BMKillHandle(reinterpret_cast<GSHandle *>(&info.data));
    if (index < info.firstStory || index > info.lastStory)
        throw std::runtime_error("there is no story with that index");
}
} // namespace

ArcGuid arc_picture_create(rust::Slice<const std::uint8_t> content, std::uint8_t format, rust::Str name,
                           const ArcPicture &picture, std::int16_t pixels_x, std::int16_t pixels_y, double story) {
    API_Element element = {};
#if defined(ServerMainVers_2600)
    element.header.type = API_ElemType(API_PictureID);
#else
    element.header.typeID = API_PictureID;
#endif
    arc::check(ACAPI_Element_GetDefaults(&element, nullptr));
    element.picture.usePixelSize = false; // the box gives the size
    element.picture.directCreate = false;
    element.picture.mirrored = picture.mirrored;
    element.picture.transparent = picture.transparent;
    element.picture.pixelSizeX = pixels_x;
    element.picture.pixelSizeY = pixels_y;
    element.picture.rotAngle = picture.angle;
    element.picture.destBox.xMin = picture.x_min;
    element.picture.destBox.yMin = picture.y_min;
    element.picture.destBox.xMax = picture.x_max;
    element.picture.destBox.yMax = picture.y_max;
    element.picture.anchorPoint = APIAnc_LB;
    element.picture.storageFormat = pictureFormat(format);
    const std::size_t length = sizeof(element.picture.pictName) / sizeof(element.picture.pictName[0]);
    std::fill(element.picture.pictName, element.picture.pictName + length, GS::uchar_t(0));
    GS::ucsncpy(element.picture.pictName, arc::uni(name).ToUStr().Get(), length - 1);
    if (!std::isnan(story)) {
        element.header.floorInd = static_cast<short>(story);
        requireStory(element.header.floorInd);
    }

    Memo memo;
    memo.data.pictHdl = BMAllocateHandle(static_cast<GSSize>(content.size()), ALLOCATE_CLEAR, 0);
    if (memo.data.pictHdl == nullptr)
        throw std::runtime_error("out of memory");
    std::memcpy(*memo.data.pictHdl, content.data(), content.size());
    arc::check(ACAPI_Element_Create(&element, &memo.data));
    return arc::fromApi(element.header.guid);
}

ArcPicture arc_picture_info(const ArcGuid &guid) {
    API_Element element = {};
    element.header.guid = arc::toApi(guid);
    arc::check(ACAPI_Element_Get(&element));
#if defined(ServerMainVers_2600)
    const API_ElemTypeID type = element.header.type.typeID;
#else
    const API_ElemTypeID type = element.header.typeID;
#endif
    if (type != API_PictureID)
        throw std::runtime_error("the element is not a picture");
    ArcPicture out = {};
    out.x_min = element.picture.destBox.xMin;
    out.y_min = element.picture.destBox.yMin;
    out.x_max = element.picture.destBox.xMax;
    out.y_max = element.picture.destBox.yMax;
    out.angle = element.picture.rotAngle;
    out.mirrored = element.picture.mirrored;
    out.transparent = element.picture.transparent;
    out.story = element.header.floorInd;
    out.name = arc::str(GS::UniString(element.picture.pictName));
    return out;
}
