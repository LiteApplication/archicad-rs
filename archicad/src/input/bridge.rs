#[cxx::bridge]
pub(super) mod ffi {
    unsafe extern "C++" {
        include!("cpp/input.h");

        type ArcGuid = crate::Guid;

        fn arc_input_point(prompt: &str, x: &mut f64, y: &mut f64) -> Result<bool>;
        fn arc_input_line_from(
            prompt: &str,
            from_x: f64,
            from_y: f64,
            x: &mut f64,
            y: &mut f64,
        ) -> Result<bool>;
        fn arc_input_element(prompt: &str) -> Result<Vec<ArcGuid>>;
    }
}
