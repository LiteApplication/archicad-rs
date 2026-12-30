//! Shorthands for the things most add-ons do.

/// Declares the whole add-on as a list of menu items and what they run.
/// The ids are those under `[package.metadata.archicad]` in Cargo.toml.
///
/// ```
/// fn hello() -> archicad::Result<()> {
///     archicad::alert!("Hello", "Hi from Rust")
/// }
///
/// archicad::menu_addon! {
///     "hello" => hello,
/// }
/// # fn main() {}
/// ```
///
/// A first line `load => function,` runs that function when the add-on is loaded, and makes
/// Archicad load it at startup. This is the place to subscribe to
/// [`events`](crate::events).
#[macro_export]
macro_rules! menu_addon {
    (load => $load:expr $(, $id:literal => $handler:expr)* $(,)?) => {
        $crate::menu_addon!(@build preload, ($load), $($id => $handler),*);
    };
    ($($id:literal => $handler:expr),+ $(,)?) => {
        $crate::menu_addon!(@build lazy, (|| $crate::Result::Ok(())), $($id => $handler),+);
    };
    (@build $mode:ident, ($load:expr), $($id:literal => $handler:expr),*) => {
        $(const _: () = ::std::assert!(
            $crate::__declares_menu_id($id, ::std::option_env!("ARCHICAD_MENU_IDS")),
            ::std::concat!("no menu item with id \"", $id, "\" in Cargo.toml"),
        );)*

        #[derive(Default)]
        struct ArchicadMenuAddon;

        impl $crate::Addon for ArchicadMenuAddon {
            fn load(&mut self) -> $crate::Result<()> {
                ($load)()
            }

            fn menu(&mut self, id: &str) -> $crate::Result<()> {
                match id {
                    $($id => ($handler)(),)*
                    _ => Ok(()),
                }
            }
        }

        $crate::menu_addon!(@register $mode);
    };
    (@register preload) => {
        $crate::addon!(ArchicadMenuAddon, preload);
    };
    (@register lazy) => {
        $crate::addon!(ArchicadMenuAddon);
    };
}

/// A message box: `alert!("Title", "{} walls", count)`.
#[macro_export]
macro_rules! alert {
    ($title:expr, $($text:tt)+) => {
        $crate::alert($title, &::std::format!($($text)+))
    };
}

/// A yes/no question, `Ok(true)` for yes: `confirm!("Title", "Delete {n} elements?")`.
#[macro_export]
macro_rules! confirm {
    ($title:expr, $($text:tt)+) => {
        $crate::confirm($title, &::std::format!($($text)+))
    };
}

/// A formatted line in the report window.
#[macro_export]
macro_rules! report {
    ($($text:tt)+) => {
        $crate::report(&::std::format!($($text)+))
    };
}

/// Model changes as one undo step. `?` works inside; an error rolls everything back.
#[macro_export]
macro_rules! undoable {
    ($name:expr, $body:block) => {
        $crate::undoable($name, || {
            $body;
            Ok(())
        })
    };
}

/// Creates an element of one of the types in the crate root, such as [`Wall`](crate::Wall)
/// or [`Slab`](crate::Slab), naming only what you care about:
/// `create!(Wall { to: (5.0, 0.0), height: 3.0 })`.
#[macro_export]
macro_rules! create {
    ($kind:ident { $($field:ident: $value:expr),* $(,)? }) => {{
        #[allow(clippy::needless_update, clippy::useless_conversion)]
        let element = $crate::$kind {
            $($field: ::std::convert::Into::into($value),)*
            ..::std::default::Default::default()
        };
        element.create()
    }};
}
