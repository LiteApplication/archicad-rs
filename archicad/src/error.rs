use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A DevKit call returned this `GSErrCode`.
    Api(i32),
    /// A C++ exception, or an error of your own.
    Other(String),
    /// The code is not running as an add-on (built without a DevKit).
    NoHost,
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Api(code) => write!(f, "Archicad API error {code}"),
            Error::Other(message) => f.write_str(message),
            Error::NoHost => f.write_str("not running inside Archicad"),
        }
    }
}

impl std::error::Error for Error {}

/// Parses the message the C++ side throws for a failed `GSErrCode`.
#[cfg_attr(not(archicad_native), allow(dead_code))]
pub(crate) fn from_message(message: &str) -> Error {
    match message
        .strip_prefix("ACAPI:")
        .and_then(|code| code.parse().ok())
    {
        Some(code) => Error::Api(code),
        None => Error::Other(message.to_owned()),
    }
}

#[cfg(archicad_native)]
impl From<cxx::Exception> for Error {
    fn from(e: cxx::Exception) -> Self {
        from_message(e.what())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_codes_are_recovered() {
        assert_eq!(from_message("ACAPI:-2130313112"), Error::Api(-2130313112));
        assert_eq!(from_message("boom"), Error::Other("boom".into()));
    }

    #[test]
    fn calls_outside_archicad_fail_cleanly() {
        if cfg!(not(archicad_native)) {
            assert_eq!(crate::selection(), Err(Error::NoHost));
            assert_eq!(crate::undoable("x", || Ok(())), Err(Error::NoHost));
        }
    }
}
