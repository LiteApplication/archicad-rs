#[cxx::bridge]
pub(super) mod ffi {
    unsafe extern "C++" {
        include!("cpp/body.h");

        type ArcGuid = crate::Guid;
        type ArcBody;

        fn arc_body_new() -> Result<UniquePtr<ArcBody>>;
        fn add_vertex(self: Pin<&mut ArcBody>, x: f64, y: f64, z: f64) -> Result<u32>;
        fn add_edge(self: Pin<&mut ArcBody>, from: u32, to: u32) -> Result<i32>;
        fn add_normal(self: Pin<&mut ArcBody>, x: f64, y: f64, z: f64) -> Result<i32>;
        fn add_polygon(
            self: Pin<&mut ArcBody>,
            edges: &[i32],
            normal: i32,
            material: i32,
        ) -> Result<()>;
        fn create_morph(
            self: Pin<&mut ArcBody>,
            x: f64,
            y: f64,
            z: f64,
            story: f64,
            edges: i32,
        ) -> Result<ArcGuid>;
    }
}
