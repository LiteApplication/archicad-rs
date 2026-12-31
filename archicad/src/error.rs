use std::fmt;

mod codes;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A DevKit call returned this `GSErrCode`. See [`Error::name`].
    Api(i32),
    /// A C++ exception, or an error of your own.
    Other(String),
    /// The code is not running as an add-on (built without a DevKit).
    NoHost,
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// The DevKit name of an [`Error::Api`] code, such as `"APIERR_BADPARS"`.
    ///
    /// `None` for a code the headers do not name, and for the other variants.
    ///
    /// ```
    /// use archicad::Error;
    ///
    /// let error = Error::Api(-2130313112);
    /// assert_eq!(error.name(), Some("APIERR_BADPARS"));
    /// assert_eq!(
    ///     error.to_string(),
    ///     "Archicad error APIERR_BADPARS: bad parameters (-2130313112)"
    /// );
    /// ```
    pub fn name(&self) -> Option<&'static str> {
        match self {
            Error::Api(code) => codes::describe(*code).map(|(name, _)| name),
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Api(code) => match codes::describe(*code) {
                Some((name, meaning)) => write!(f, "Archicad error {name}: {meaning} ({code})"),
                None => write!(f, "Archicad error {code}"),
            },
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
    fn api_errors_display_readably() {
        assert_eq!(
            Error::Api(-2130313112).to_string(),
            "Archicad error APIERR_BADPARS: bad parameters (-2130313112)"
        );
        assert_eq!(Error::Api(-1).to_string(), "Archicad error -1");
        assert_eq!(Error::Api(-1).name(), None);
        assert_eq!(Error::NoHost.name(), None);
    }

    #[test]
    fn calls_outside_archicad_fail_cleanly() {
        if cfg!(not(archicad_native)) {
            assert_eq!(crate::selection(), Err(Error::NoHost));
            assert_eq!(crate::undoable("x", || Ok(())), Err(Error::NoHost));
        }
    }
}
