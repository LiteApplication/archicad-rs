#pragma once
#include "cpp/common.h"

// Defined by the cxx bridge.
struct RawAttribute;
struct RawObject;
struct CommandAction;

rust::Vec<RawAttribute> arc_callbacks_attributes(std::int32_t typeId);
void arc_callbacks_command(rust::Str name, CommandAction &action);
ArcGuid arc_callbacks_object_create(rust::Str name, rust::Slice<const std::uint8_t> content, bool clientOnly);
RawObject arc_callbacks_object_content(const ArcGuid &guid);
void arc_callbacks_object_modify(const ArcGuid &guid, bool hasName, rust::Str name, bool hasContent,
                                 rust::Slice<const std::uint8_t> content);
ArcGuid arc_callbacks_object_find(rust::Str name);
void arc_callbacks_object_delete(const ArcGuid &guid);
