use archicad::Result;

#[derive(Default)]
struct Hello;

impl archicad::Addon for Hello {
    fn menu(&mut self, id: &str) -> Result<()> {
        match id {
            "count" => {
                let count = archicad::selection()?.len();
                archicad::alert("Hello from Rust", &format!("{count} element(s) selected"))
            }
            "walls" => list_walls(),
            _ => Ok(()),
        }
    }
}

// Code using the generated bindings only exists in add-on builds.
archicad::native_only! {
    fn list_walls() -> Result<()> {
        use archicad::api::{Elem_Head, element, enums::ElemTypeID::WallID};

        let stories = archicad::project::stories()?;
        for guid in archicad::elements(WallID)? {
            let mut header = Elem_Head::new();
            header.pin_mut().set_guid(&guid);
            if let Err(error) = element::get_header(header.pin_mut(), 0) {
                let error = archicad::Error::from(error);
                // Deleted since it was listed, in Teamwork for example.
                if matches!(error.name(), Some("APIERR_BADID" | "APIERR_DELETED")) {
                    continue;
                }
                return Err(error);
            }
            let story = stories
                .iter()
                .find(|story| story.index == header.floorInd())
                .map_or("?", |story| &story.name);
            archicad::report(&format!("{guid} on story {} {story}", header.floorInd()))?;
        }
        Ok(())
    }
}

archicad::without_host! {
    fn list_walls() -> Result<()> {
        Err(archicad::Error::NoHost)
    }
}

archicad::addon!(Hello);
