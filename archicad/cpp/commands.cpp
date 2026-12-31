// JSON commands: calling Archicad's, and installing the add-on's own.
#include "cpp/commands.h"
#include "archicad/src/commands/bridge.rs.h"

#include "ObjectState.hpp"
#include "ObjectStateJSONConversion.hpp"

namespace {
std::string utf8(const GS::UniString &s) { return std::string(s.ToCStr(0, MaxUSize, CC_UTF8).Get()); }

// Empty text stands for an empty object.
GS::ObjectState parse(rust::Str json, const char *what) {
    GS::ObjectState out;
    const GS::UniString text = arc::uni(json);
    if (!text.IsEmpty() && JSON::ConvertToObjectState(text, out) != NoError)
        throw std::runtime_error(std::string(what) + " are not a JSON object");
    return out;
}

rust::String print(const GS::ObjectState &object) {
    GS::UniString json;
    if (JSON::CreateFromObjectState(object, json) != NoError)
        throw std::runtime_error("could not write JSON");
    return arc::str(json);
}

// The error shape of Archicad's JSON interface.
GS::ObjectState failure(const char *message) {
    return GS::ObjectState("error", GS::ObjectState("code", static_cast<Int32>(APIERR_GENERAL), "message",
                                                    GS::UniString(message, CC_UTF8)));
}

GS::Optional<GS::UniString> optional(const GS::UniString &text) {
    if (text.IsEmpty())
        return GS::NoValue;
    return text;
}

class RustCommand final : public API_AddOnCommand {
public:
    RustCommand(std::size_t id, rust::Str space, rust::Str name, rust::Str definitions, rust::Str input,
            rust::Str response)
        : id(id), space(std::string(space.data(), space.size()).c_str()),
          name(std::string(name.data(), name.size()).c_str()), definitions(arc::uni(definitions)),
          input(arc::uni(input)), response(arc::uni(response)) {}

    GS::String GetName() const override { return name; }
    GS::String GetNamespace() const override { return space; }
    GS::Optional<GS::UniString> GetSchemaDefinitions() const override { return optional(definitions); }
    GS::Optional<GS::UniString> GetInputParametersSchema() const override { return optional(input); }
    GS::Optional<GS::UniString> GetResponseSchema() const override { return optional(response); }
    // The handlers live on the main thread, and may use all of the API there.
    API_AddOnCommandExecutionPolicy GetExecutionPolicy() const override {
        return API_AddOnCommandExecutionPolicy::ScheduleForExecutionOnMainThread;
    }
#if defined(ServerMainVers_2600)
    bool IsProcessWindowVisible() const override { return false; }
#endif

    // Nothing may be thrown into Archicad.
    GS::ObjectState Execute(const GS::ObjectState &parameters, GS::ProcessControl &) const override {
    const arc::Stay stay;
        try {
            const rust::String request = print(parameters);
            const rust::String reply = arc_command_run(id, rust::Str(request));
            return parse(rust::Str(reply), "the handler's response: its contents");
        } catch (const std::exception &e) {
            return failure(e.what());
        } catch (...) {
            return failure("unknown C++ exception");
        }
    }

    void OnResponseValidationFailed(const GS::ObjectState &) const override {
        const GS::UniString text =
            GS::UniString(name.ToCStr()) + ": the response does not match its schema";
        ACAPI_WriteReport("%T", false, text.ToPrintf());
    }

private:
    std::size_t id;
    GS::String space, name;
    GS::UniString definitions, input, response;
};
} // namespace

rust::String arc_commands_execute(rust::Str command, rust::Str parameters) {
#if defined(ServerMainVers_2900)
    GS::ObjectState request("command", arc::uni(command));
    if (!parameters.empty())
        request.Add("parameters", parse(parameters, "the parameters"));
    GS::ObjectState response;
    const GSErrCode err = ACAPI_Command_ExecuteJSONRequest(request, response);
    GS::ObjectState error;
    if (response.Get("error", error)) {
        GS::UniString message;
        if (error.Get("message", message))
            throw std::runtime_error(std::string(command.data(), command.size()) + ": " + utf8(message));
    }
    arc::check(err);
    GS::ObjectState result;
    return print(response.Get("result", result) ? result : response);
#else
    throw std::runtime_error("running JSON commands needs Archicad 29 or later");
#endif
}

void arc_commands_register(std::size_t id, rust::Str space, rust::Str name, rust::Str definitions,
                           rust::Str input, rust::Str response) {
    GS::Owner<API_AddOnCommand> command(new RustCommand(id, space, name, definitions, input, response));
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_AddOnAddOnCommunication_InstallAddOnCommandHandler(std::move(command)));
#else
    arc::check(ACAPI_Install_AddOnCommandHandler(std::move(command)));
#endif
}
