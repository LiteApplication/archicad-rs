//! JSON commands: call Archicad's JSON interface, and offer commands of your own to scripts.
//!
//! JSON crosses as text; bring the JSON library of your choice if you need one.
//!
//! # Your own commands
//!
//! Register them in [`Addon::load`](crate::Addon::load), and have the add-on loaded when
//! Archicad starts (`addon!(MyAddon, preload)`, or the `load =>` line of
//! [`menu_addon!`](crate::menu_addon!)), so that scripts find them:
//!
//! ```no_run
//! use archicad::commands::Command;
//!
//! fn setup() -> archicad::Result<()> {
//!     Command::new("MyAddon", "CountSelected").register(|_parameters| {
//!         Ok(format!(r#"{{"count":{}}}"#, archicad::selection()?.len()))
//!     })
//! }
//!
//! fn hello() -> archicad::Result<()> {
//!     Ok(())
//! }
//!
//! archicad::menu_addon! {
//!     load => setup,
//!     "hello" => hello,
//! }
//! # fn main() {}
//! ```
//!
//! A script calls it by posting this to Archicad's HTTP port (19723 for the first instance);
//! what the handler returned is in `result.addOnCommandResponse` of the reply:
//!
//! ```json
//! {
//!   "command": "API.ExecuteAddOnCommand",
//!   "parameters": {
//!     "addOnCommandId": { "commandNamespace": "MyAddon", "commandName": "CountSelected" },
//!     "addOnCommandParameters": {}
//!   }
//! }
//! ```
//!
//! Handlers run on Archicad's main thread. To change the model, use [`crate::undoable()`].
//! An error or panic in a handler never reaches Archicad: the caller gets
//! `{"error": {"code": ..., "message": ...}}` as the response. A handler is not re-entered;
//! a command that calls itself gets such an error.
//!
//! # Versions
//!
//! [`Command::register`] works on every supported version. [`execute`] needs Archicad 29 or
//! later: older DevKits have no function for it, and it returns an error there.
use std::cell::RefCell;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use crate::{Error, Result};

#[cfg(archicad_native)]
mod bridge;
mod json;

type Handler = Box<dyn FnMut(&str) -> Result<String>>;

thread_local! {
    // Archicad calls add-ons on its main thread only. A command's number is its index.
    static HANDLERS: RefCell<Vec<Rc<RefCell<Handler>>>> = const { RefCell::new(Vec::new()) };
    static NAMES: RefCell<HashSet<(String, String)>> = RefCell::default();
}

/// Runs a command of Archicad's JSON interface, such as `API.GetProductInfo`, without HTTP.
///
/// `parameters` is a JSON object, or empty for a command that takes none. Returns the
/// `result` object of the reply, as JSON text.
///
/// Another add-on's command is run through `API.ExecuteAddOnCommand`, with the parameters
/// shown in the [module documentation](self). An error reported by that command itself is
/// part of the returned JSON, not an `Err`.
///
/// Only Archicad 29 and later can do this; earlier versions return an error.
///
/// ```no_run
/// # fn main() -> archicad::Result<()> {
/// let info = archicad::commands::execute("API.GetProductInfo", "")?;
/// # Ok(())
/// # }
/// ```
pub fn execute(command: &str, parameters: &str) -> Result<String> {
    json::check_object(parameters, "the parameters")?;
    native!(bridge::ffi::arc_commands_execute(command, parameters))
}

/// A JSON command of this add-on, to be [registered](Command::register).
///
/// The schemas are [JSON Schema](https://json-schema.org) text. Archicad checks parameters
/// and responses against those that are given.
#[derive(Debug, Clone)]
#[must_use = "a command does nothing until it is registered"]
#[cfg_attr(not(archicad_native), allow(dead_code))]
pub struct Command {
    namespace: String,
    name: String,
    definitions: String,
    input: String,
    response: String,
}

impl Command {
    /// A command called `name` in `namespace`, which is usually named after the add-on.
    /// Neither may be empty or contain a `.`.
    pub fn new(namespace: &str, name: &str) -> Self {
        Self {
            namespace: namespace.into(),
            name: name.into(),
            definitions: String::new(),
            input: String::new(),
            response: String::new(),
        }
    }

    /// Named types that the other two schemas can refer to, as in `{"$ref": "#Point"}`.
    ///
    /// Archicad 30 does not check a parameter's type against one of these: write the rules
    /// that must be enforced into [`input_schema`](Self::input_schema) itself.
    pub fn schema_definitions(mut self, schema: &str) -> Self {
        self.definitions = schema.into();
        self
    }

    /// The schema of the parameters. Give one to any command that takes parameters: the
    /// DevKit does not say whether they reach a command without it.
    pub fn input_schema(mut self, schema: &str) -> Self {
        self.input = schema.into();
        self
    }

    /// The schema of the response. Allow for the error response too, with a `oneOf` that
    /// includes `{"$ref": "APITypes.json#/definitions/ErrorItem"}`.
    pub fn response_schema(mut self, schema: &str) -> Self {
        self.response = schema.into();
        self
    }

    /// Installs the command. Call it from [`Addon::load`](crate::Addon::load): Archicad only
    /// expects new commands while the add-on initializes.
    ///
    /// The handler gets the parameters as a JSON object (`{}` when there are none) and
    /// returns the response, also a JSON object, or an empty string for an empty one.
    ///
    /// Fails if a schema is not valid JSON or the command is already registered.
    pub fn register(self, handler: impl FnMut(&str) -> Result<String> + 'static) -> Result<()> {
        let valid = |part: &str| !part.is_empty() && !part.contains('.');
        if !valid(&self.namespace) || !valid(&self.name) {
            return Err(Error::Other(
                "a command's namespace and name may not be empty or contain '.'".into(),
            ));
        }
        // Nor a second command of the same name.
        let full_name = (self.namespace.clone(), self.name.clone());
        if NAMES.with_borrow(|names| names.contains(&full_name)) {
            return Err(Error::Other(format!(
                "the command {}.{} is already registered",
                full_name.0, full_name.1
            )));
        }
        json::check_object(&self.definitions, "the schema definitions")?;
        json::check_object(&self.input, "the input schema")?;
        json::check_object(&self.response, "the response schema")?;
        let id = HANDLERS.with_borrow(Vec::len);
        let installed: Result<()> = native!(bridge::ffi::arc_commands_register(
            id,
            &self.namespace,
            &self.name,
            &self.definitions,
            &self.input,
            &self.response
        ));
        installed?;
        NAMES.with_borrow_mut(|names| names.insert(full_name));
        HANDLERS.with_borrow_mut(|all| all.push(Rc::new(RefCell::new(Box::new(handler)))));
        Ok(())
    }
}

/// Called by C++ when Archicad executes a command.
#[cfg_attr(not(archicad_native), allow(dead_code))]
fn arc_command_run(id: usize, parameters: &str) -> Result<String> {
    // Cloned out so that the handler may register commands or run other ones.
    let handler = HANDLERS
        .with_borrow(|all| all.get(id).cloned())
        .ok_or_else(|| Error::Other("unknown command".into()))?;
    let mut handler = handler
        .try_borrow_mut()
        .map_err(|_| Error::Other("the command is already running".into()))?;
    let reply = catch_unwind(AssertUnwindSafe(|| (*handler)(parameters)))
        .unwrap_or_else(|_| Err(Error::Other("panic in a command handler".into())))?;
    json::check_object(&reply, "the handler's response")?;
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked() {
        let ok = |_: &str| Ok(String::new());
        assert!(matches!(
            Command::new("a.b", "c").register(ok),
            Err(Error::Other(_))
        ));
        if cfg!(not(archicad_native)) {
            assert_eq!(Command::new("a", "c").register(ok), Err(Error::NoHost));
        }
    }
}
