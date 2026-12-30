use super::arc_command_run;

#[cxx::bridge]
pub(super) mod ffi {
    extern "Rust" {
        fn arc_command_run(id: usize, parameters: &str) -> Result<String>;
    }

    unsafe extern "C++" {
        include!("cpp/commands.h");

        fn arc_commands_execute(command: &str, parameters: &str) -> Result<String>;
        fn arc_commands_register(
            id: usize,
            space: &str,
            name: &str,
            definitions: &str,
            input: &str,
            response: &str,
        ) -> Result<()>;
    }
}
