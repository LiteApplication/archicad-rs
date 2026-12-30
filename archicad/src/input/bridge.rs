use super::Feedback;

#[cxx::bridge]
pub(super) mod ffi {
    extern "Rust" {
        type Feedback<'a>;
        fn draw(self: &mut Feedback, x: f64, y: f64) -> Vec<f64>;
        #[allow(clippy::too_many_arguments)]
        fn over(
            self: &mut Feedback,
            element: &ArcGuid,
            x: f64,
            y: f64,
            z: f64,
            nx: f64,
            ny: f64,
            nz: f64,
        );
    }

    unsafe extern "C++" {
        include!("cpp/input.h");

        type ArcGuid = crate::Guid;

        fn arc_input_point(prompt: &str, x: &mut f64, y: &mut f64) -> Result<bool>;
        fn arc_input_point_fed(
            prompt: &str,
            feedback: &mut Feedback,
            x: &mut f64,
            y: &mut f64,
        ) -> Result<bool>;
        fn arc_input_line_from(
            prompt: &str,
            from_x: f64,
            from_y: f64,
            x: &mut f64,
            y: &mut f64,
        ) -> Result<bool>;
        fn arc_input_line_fed(
            prompt: &str,
            from_x: f64,
            from_y: f64,
            feedback: &mut Feedback,
            x: &mut f64,
            y: &mut f64,
        ) -> Result<bool>;
        #[allow(clippy::too_many_arguments)]
        fn arc_input_arc(
            prompt: &str,
            center_x: f64,
            center_y: f64,
            from_x: f64,
            from_y: f64,
            feedback: &mut Feedback,
            x: &mut f64,
            y: &mut f64,
            negative: &mut bool,
        ) -> Result<bool>;
        fn arc_input_element(prompt: &str) -> Result<Vec<ArcGuid>>;
    }
}
