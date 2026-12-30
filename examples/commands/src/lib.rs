//! JSON commands: one of this add-on's own, for scripts, and running commands from Rust.
//!
//! A script reaches the command by posting to `http://127.0.0.1:19723`:
//!
//! ```json
//! {
//!   "command": "API.ExecuteAddOnCommand",
//!   "parameters": {
//!     "addOnCommandId": { "commandNamespace": "Example", "commandName": "CountSelected" },
//!     "addOnCommandParameters": {}
//!   }
//! }
//! ```
use archicad::commands::{self, Command};
use archicad::{Result, alert};

archicad::menu_addon! {
    load => register,
    "product" => product,
    "count" => count,
}

/// Runs when Archicad starts.
fn register() -> Result<()> {
    Command::new("Example", "CountSelected")
        .response_schema(
            r#"{
                "type": "object",
                "oneOf": [
                    {
                        "properties": { "count": { "type": "integer" } },
                        "additionalProperties": false,
                        "required": ["count"]
                    },
                    { "$ref": "APITypes.json#/definitions/ErrorItem" }
                ]
            }"#,
        )
        .register(|_parameters| Ok(format!(r#"{{"count":{}}}"#, archicad::selection()?.len())))
}

// Running commands needs Archicad 29; on earlier versions these show the error.
fn product() -> Result<()> {
    show(commands::execute("API.GetProductInfo", ""))
}

fn count() -> Result<()> {
    show(commands::execute(
        "API.ExecuteAddOnCommand",
        r#"{
            "addOnCommandId": { "commandNamespace": "Example", "commandName": "CountSelected" },
            "addOnCommandParameters": {}
        }"#,
    ))
}

fn show(reply: Result<String>) -> Result<()> {
    match reply {
        Ok(json) => alert!("Reply", "{json}"),
        Err(error) => alert!("No reply", "{error}"),
    }
}
