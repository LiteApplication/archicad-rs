#[cxx::bridge]
pub(super) mod ffi {
    struct ArcPicture {
        x_min: f64,
        y_min: f64,
        x_max: f64,
        y_max: f64,
        angle: f64,
        mirrored: bool,
        transparent: bool,
        story: i16,
        name: String,
    }

    unsafe extern "C++" {
        include!("cpp/picture.h");

        type ArcGuid = crate::Guid;

        /// `format` is the index in `picture::Format`; `story` is NaN for the current one.
        fn arc_picture_create(
            content: &[u8],
            format: u8,
            name: &str,
            picture: &ArcPicture,
            pixels_x: i16,
            pixels_y: i16,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_picture_info(guid: &ArcGuid) -> Result<ArcPicture>;
    }
}
