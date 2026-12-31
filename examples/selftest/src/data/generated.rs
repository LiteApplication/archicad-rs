//! A sample of the generated API across its namespaces, checked against the library.
//! Classifications and property definitions are covered by `custom`.

use archicad::Result;

use crate::harness::Tester;

pub(super) fn run(t: &mut Tester) {
    t.test("generated api: general", general);
    t.test("generated api: add-on objects", add_on_objects);
    let spot = t.spot();
    t.test("generated api: elements", || elements(spot));
}

archicad::native_only! {
    use archicad::Guid;
    use archicad::api::{self, add_on_object, element, general as app};
    use archicad::callbacks::objects;
    use archicad::{Error, create, properties, undoable};

    use crate::harness::ensure;

    const NAME: &str = "archicad-rs.selftest generated";

    fn general() -> Result<()> {
        let mut info = api::ServerApplicationInfo::new();
        app::get_release_number(info.pin_mut())?;
        ensure!(info.mainVersion() >= 25, "version {}", info.mainVersion());
        ensure!(info.buildNum() > 0, "build {}", info.buildNum());
        ensure!(!info.language().is_empty());
        let mut location = String::new();
        app::get_own_location(&mut location)?;
        ensure!(!location.is_empty(), "no location of the add-on");
        Ok(())
    }

    fn add_on_objects() -> Result<()> {
        if let Some(left) = objects::find(NAME)? {
            undoable!("Selftest remove object", { objects::delete(left)? })?;
        }
        let mut created = Guid::NULL;
        undoable!("Selftest object", {
            created = objects::create(NAME, b"generated")?
        })?;
        let mut found = Guid::NULL;
        add_on_object::get_object_guid_from_name(NAME, &mut found)?;
        ensure!(found == created, "found {found}, made {created}");
        let mut exists = false;
        add_on_object::exists_object(&created, &mut exists)?;
        ensure!(exists);
        let mut all = Vec::new();
        add_on_object::get_object_list(&mut all)?;
        ensure!(all.contains(&created), "not listed");
        undoable!("Selftest delete object", {
            add_on_object::delete_object(&created)?;
        })?;
        ensure!(objects::find(NAME)?.is_none(), "still there");
        Ok(())
    }

    fn elements((x, y): (f64, f64)) -> Result<()> {
        let mut wall = Guid::NULL;
        undoable!("Selftest wall", {
            wall = create!(Wall {
                from: (x, y),
                to: (x + 5.0, y)
            })?;
        })?;
        let id = properties::definitions(wall)?
            .into_iter()
            .find(|p| p.built_in && p.name == "Element ID")
            .ok_or_else(|| Error::Other("no \"Element ID\" property".into()))?;
        ensure!(element::is_property_definition_available(&wall, &id.id)?);

        // Errors of generated functions arrive with their DevKit codes.
        let mut header = api::Elem_Head::new();
        header.pin_mut().set_guid(&Guid::NULL);
        let failed = element::get_header(header.pin_mut(), 0).map_err(Error::from);
        ensure!(
            matches!(&failed, Err(e) if e.name().is_some()),
            "a null guid gave {failed:?}"
        );
        Ok(())
    }
}

archicad::without_host! {
    fn general() -> Result<()> {
        Err(archicad::Error::NoHost)
    }

    fn add_on_objects() -> Result<()> {
        Err(archicad::Error::NoHost)
    }

    fn elements(_spot: (f64, f64)) -> Result<()> {
        Err(archicad::Error::NoHost)
    }
}
