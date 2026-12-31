// Notification callbacks. ACAPI_Notify_* up to Archicad 26, ACAPI_<Area>_* from 27 on.
#include "cpp/events.h"
#include "archicad/src/events/bridge.rs.h"

// events.rs decodes these numbers itself.
static_assert(APINotifyElement_BeginEvents == -1 && APINotifyElement_EndEvents == -2, "element events");
static_assert(APINotifyElement_New == 1 && APINotifyElement_Delete == 5, "element events");
static_assert(APINotifyElement_Undo_Created == 11 && APINotifyElement_Redo_Deleted == 16, "element events");
static_assert(APINotify_New == 0x1 && APINotify_Quit == 0x40 && APINotify_ChangeLibrary == 0x200000,
              "project events");
static_assert(APINotifyView_Inserted == 0x1 && APINotifyView_Opened == 0x8, "view events");
static_assert(APINotifyWindow_Rebuild == 1 && APINotifyWindow_Close == 3, "window events");
static_assert(API_ProjectMap == 1 && API_PublisherSets == 5, "navigator maps");

namespace {
// Nothing may be thrown into Archicad, whose callbacks are not prepared for it.
template <class Body> GSErrCode guarded(Body &&body) noexcept {
    try {
        body();
    } catch (...) {
    }
    return NoError;
}

std::int32_t typeOf(const API_Elem_Head &head) {
#if defined(ServerMainVers_2600)
    return static_cast<std::int32_t>(head.type.typeID);
#else
    return static_cast<std::int32_t>(head.typeID);
#endif
}

std::int32_t typeOf(const API_ToolBoxItem *item) {
    if (item == nullptr)
        return 0;
#if defined(ServerMainVers_2600)
    return static_cast<std::int32_t>(item->type.typeID);
#else
    return static_cast<std::int32_t>(item->typeID);
#endif
}

template <class Index> std::int32_t toInt(const Index &index) {
#if defined(ServerMainVers_2700)
    return index.ToInt32_Deprecated();
#else
    return static_cast<std::int32_t>(index);
#endif
}

rust::Slice<const ArcGuid> slice(const std::vector<ArcGuid> &v) { return {v.data(), v.size()}; }
rust::Slice<const std::int32_t> slice(const std::vector<std::int32_t> &v) { return {v.data(), v.size()}; }

GSErrCode onElement(const API_NotifyElementType *event) {
    const arc::Stay stay;
    return guarded([&] {
        arc_emit_element(static_cast<std::int32_t>(event->notifID), arc::fromApi(event->elemHead.guid),
                         typeOf(event->elemHead));
    });
}

GSErrCode onSelection(const API_Neig *neig) {
    const arc::Stay stay;
    return guarded([&] {
        const bool none = neig == nullptr || neig->neigID == APINeig_None;
        arc_emit_selection(arc::fromApi(none ? APINULLGuid : neig->guid));
    });
}

GSErrCode onTool(const API_ToolBoxItem *item) {
    const arc::Stay stay;
    return guarded([&] { arc_emit_tool(typeOf(item)); });
}

GSErrCode onDefaults(const API_ToolBoxItem *item) {
    const arc::Stay stay;
    return guarded([&] { arc_emit_defaults(typeOf(item)); });
}

GSErrCode onProject(API_NotifyEventID id, Int32) {
    const arc::Stay stay;
    return guarded([&] { arc_emit_project(static_cast<std::int32_t>(id)); });
}

GSErrCode onView(const API_NotifyViewEventType *event) {
    const arc::Stay stay;
    return guarded([&] {
        arc_emit_view(static_cast<std::int32_t>(event->notifID), static_cast<std::int32_t>(event->mapId),
                      arc::fromApi(event->itemGuid));
    });
}

GSErrCode onReplacement(const API_AttributeReplaceIndexTable &table) {
    const arc::Stay stay;
    return guarded([&] {
        std::vector<std::int32_t> triples;
        table.Enumerate([&](const auto &type, const auto &indices) {
            indices.Enumerate([&](const auto &from, const auto &to) {
                triples.push_back(static_cast<std::int32_t>(type));
                triples.push_back(toInt(from));
                triples.push_back(toInt(to));
            });
        });
        arc_emit_replacements(slice(triples));
    });
}

GSErrCode onReservation(const GS::HashTable<API_Guid, short> &reserved, const GS::HashSet<API_Guid> &released,
                        const GS::HashSet<API_Guid> &deleted) {
    const arc::Stay stay;
    return guarded([&] {
        std::vector<ArcGuid> taken, freed, gone;
        std::vector<std::int32_t> owners;
        reserved.Enumerate([&](const API_Guid &guid, const short &owner) {
            taken.push_back(arc::fromApi(guid));
            owners.push_back(owner);
        });
        released.Enumerate([&](const API_Guid &guid) { freed.push_back(arc::fromApi(guid)); });
        deleted.Enumerate([&](const API_Guid &guid) { gone.push_back(arc::fromApi(guid)); });
        arc_emit_reservation(slice(taken), slice(owners), slice(freed), slice(gone));
    });
}

GSErrCode onLock(const API_Guid &object, short owner) {
    const arc::Stay stay;
    return guarded([&] { arc_emit_lock(arc::fromApi(object), owner); });
}

GSErrCode onLicense(API_LicenseBorrowStatusTypeID status) {
    const arc::Stay stay;
    return guarded([&] { arc_emit_license(status == API_LicenseBorrowed); });
}

GSErrCode onWindow(const API_Guid &id, API_NotifyWindowEventID event) {
    const arc::Stay stay;
    return guarded([&] { arc_emit_window(arc::fromApi(id), static_cast<std::int32_t>(event)); });
}

#if defined(ServerMainVers_2600)
class AttributeHandler final : public API_IAttributeEventHandler {
public:
    void OnCreated(const GS::HashSet<API_Guid> &guids) const override {
    const arc::Stay stay;
    emit(0, guids); }
    void OnModified(const GS::HashSet<API_Guid> &guids) const override {
    const arc::Stay stay;
    emit(1, guids); }
    void OnDeleted(const GS::HashSet<API_Guid> &guids) const override {
    const arc::Stay stay;
    emit(2, guids); }

private:
    static void emit(std::int32_t kind, const GS::HashSet<API_Guid> &guids) {
        guarded([&] {
            std::vector<ArcGuid> list;
            guids.Enumerate([&](const API_Guid &guid) { list.push_back(arc::fromApi(guid)); });
            arc_emit_attributes(kind, slice(list));
        });
    }
};

API_Guid attributeHandlerId = APINULLGuid;
#endif

GSErrCode listenElements(bool on) {
    APIElementEventHandlerProc *proc = on ? onElement : nullptr;
#if defined(ServerMainVers_2700)
    GSErrCode err = ACAPI_Element_CatchNewElement(nullptr, proc);
    if (err == NoError)
        err = ACAPI_Element_InstallElementObserver(proc);
    if (err != NoError && on)
        ACAPI_Element_CatchNewElement(nullptr, nullptr);
#else
    GSErrCode err = ACAPI_Notify_CatchNewElement(nullptr, proc);
    if (err == NoError)
        err = ACAPI_Notify_InstallElementObserver(proc);
    if (err != NoError && on)
        ACAPI_Notify_CatchNewElement(nullptr, nullptr);
#endif
    return err;
}

#if defined(ServerMainVers_2700)
#define ARC_NOTIFY(modern, legacy) modern
#else
#define ARC_NOTIFY(modern, legacy) legacy
#endif

GSErrCode listen(std::int32_t source, API_NavigatorMapID map, bool on) {
    switch (source) {
    case 0:
        return listenElements(on);
    case 1:
        return ARC_NOTIFY(ACAPI_Notification_CatchSelectionChange,
                          ACAPI_Notify_CatchSelectionChange)(on ? onSelection : nullptr);
    case 2:
        return ARC_NOTIFY(ACAPI_Notification_CatchToolChange,
                          ACAPI_Notify_CatchToolChange)(on ? onTool : nullptr);
    case 3:
        return ARC_NOTIFY(ACAPI_Element_CatchChangeDefaults,
                          ACAPI_Notify_CatchChangeDefaults)(nullptr, on ? onDefaults : nullptr);
    case 4:
        return ARC_NOTIFY(ACAPI_ProjectOperation_CatchProjectEvent, ACAPI_Notify_CatchProjectEvent)(
            API_AllNotificationMask, on ? onProject : nullptr);
    case 5:
        return ARC_NOTIFY(ACAPI_Notification_CatchViewEvent, ACAPI_Notify_CatchViewEvent)(
            API_AllViewNotificationMask, map, on ? onView : nullptr);
    case 6:
        return ARC_NOTIFY(ACAPI_Notification_CatchAttributeReplacement,
                          ACAPI_Notify_CatchAttributeReplacement)(on ? onReplacement : nullptr);
    case 7:
        return ARC_NOTIFY(ACAPI_Notification_CatchElementReservationChange,
                          ACAPI_Notify_CatchElementReservationChange)(on ? onReservation : nullptr, nullptr);
    case 8:
        return ARC_NOTIFY(ACAPI_Notification_CatchLockableReservationChange,
                          ACAPI_Notify_CatchLockableReservationChange)(on ? onLock : nullptr, nullptr);
    case 9:
        return ARC_NOTIFY(ACAPI_Licensing_CatchLicenseBorrowStatusChange,
                          ACAPI_Notify_CatchLicenseBorrowStatusChange)(on ? onLicense : nullptr);
    case 10:
#if defined(ServerMainVers_2600)
        if (on) {
            GS::Owner<API_IEventHandler> handler(new AttributeHandler());
            return ARC_NOTIFY(ACAPI_Notification_RegisterEventHandler,
                              ACAPI_Notify_RegisterEventHandler)(std::move(handler), attributeHandlerId);
        }
        return ARC_NOTIFY(ACAPI_Notification_UnregisterEventHandler,
                          ACAPI_Notify_UnregisterEventHandler)(attributeHandlerId);
#else
        throw std::runtime_error("Archicad 25 has no attribute change notifications");
#endif
    default:
        return APIERR_BADPARS;
    }
}
} // namespace

void arc_events_listen(std::int32_t source, std::int32_t map, bool on) {
    arc::check(listen(source, static_cast<API_NavigatorMapID>(map), on));
    // Unloading would lose the handlers.
    if (on)
        arc::keepLoaded();
}

void arc_events_observe(const ArcGuid &guid, bool on) {
    const API_Guid id = arc::toApi(guid);
    const GSErrCode err = on ? ACAPI_Element_AttachObserver(id) : ACAPI_Element_DetachObserver(id);
    if (err != (on ? APIERR_LINKEXIST : APIERR_LINKNOTEXIST))
        arc::check(err);
}

void arc_events_open_window(const ArcGuid &id, rust::Str title) {
    API_NewWindowPars pars = {};
    pars.typeID = APIWind_MyDrawID;
    pars.userRefId = arc::toApi(id);
    GS::ucsncpy(pars.wTitle, arc::uni(title).ToUStr().Get(), API_UniLongNameLen - 1);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Window_NewWindow(&pars, onWindow));
#else
    arc::check(ACAPI_Database(APIDb_NewWindowID, &pars, reinterpret_cast<void *>(onWindow)));
#endif
    arc::keepLoaded();
}
