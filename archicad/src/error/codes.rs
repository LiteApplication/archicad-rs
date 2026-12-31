//! Names and meanings of `GSErrCode` values, from the DevKit headers.

type Entry = (i32, &'static str, &'static str);

/// `APIErrorStart`: the error flag and the API module id, 262.
const API_START: i32 = i32::MIN | (262 << 16);

/// `APIdefs_ErrorCodes.h`, as offsets from [`API_START`]. No version gives a code another meaning;
/// older DevKits only lack some.
#[rustfmt::skip]
const API: &[Entry] = &[
    (1, "APIERR_GENERAL", "general error"),
    (2, "APIERR_MEMFULL", "insufficient memory"),
    (3, "APIERR_CANCEL", "cancelled by the user"),
    (101, "APIERR_BADID", "identifier invalid or not appropriate for this operation"),
    (102, "APIERR_BADINDEX", "index out of range"),
    (103, "APIERR_BADNAME", "name not appropriate or not found"),
    (104, "APIERR_BADPARS", "bad parameters"),
    (105, "APIERR_BADPOLY", "polygon cannot be interpreted"),
    (106, "APIERR_BADDATABASE", "not possible on the current database"),
    (107, "APIERR_BADWINDOW", "not possible while the current window is active"),
    (108, "APIERR_BADKEYCODE", "key code not found in the listing database"),
    (109, "APIERR_BADPLATFORMSIGN", "invalid platform sign"),
    (110, "APIERR_BADPLANE", "incorrect plane equation"),
    (111, "APIERR_BADUSERID", "invalid Teamwork user ID"),
    (112, "APIERR_BADVALUE", "invalid value"),
    (113, "APIERR_BADELEMENTTYPE", "not applicable to this element type"),
    (114, "APIERR_IRREGULARPOLY", "irregular polygon or polyline"),
    (115, "APIERR_BADEXPRESSION", "syntax error in the expression"),
    (116, "APIERR_BADGUID", "GUID invalid or not appropriate for this operation"),
    (117, "APIERR_BADTOKEN", "invalid token"),
    (201, "APIERR_NO3D", "the element has no 3D information"),
    (202, "APIERR_NOMORE", "no more database items"),
    (203, "APIERR_NOPLAN", "no open project"),
    (204, "APIERR_NOLIB", "no library is loaded"),
    (205, "APIERR_NOLIBSECT", "library part section not found"),
    (206, "APIERR_NOSEL", "nothing is selected"),
    (207, "APIERR_NOTEDITABLE", "the element is not editable"),
    (208, "APIERR_NOTSUBTYPEOF", "the library part is not a subtype of the other"),
    (209, "APIERR_NOTEQUALMAIN", "the main GUIDs of the library parts differ"),
    (210, "APIERR_NOTEQUALREVISION", "the revisions of the library parts differ"),
    (211, "APIERR_NOTEAMWORKPROJECT", "no open project, or not in Teamwork mode"),
    (220, "APIERR_NOUSERDATA", "the element has no user data"),
    (221, "APIERR_MOREUSER", "no free storage block for the user data"),
    (222, "APIERR_LINKEXIST", "the link already exists"),
    (223, "APIERR_LINKNOTEXIST", "the link does not exist"),
    (224, "APIERR_WINDEXIST", "the window already exists"),
    (225, "APIERR_WINDNOTEXIST", "the window does not exist"),
    (226, "APIERR_UNDOEMPTY", "the undo step recorded no change"),
    (227, "APIERR_REFERENCEEXIST", "the reference already exists"),
    (228, "APIERR_NAMEALREADYUSED", "the name is already used"),
    (301, "APIERR_ATTREXIST", "the attribute already exists"),
    (302, "APIERR_DELETED", "the item is deleted or does not exist"),
    (303, "APIERR_LOCKEDLAY", "the layer is locked"),
    (304, "APIERR_HIDDENLAY", "the layer is hidden"),
    (305, "APIERR_INVALFLOOR", "story index out of range"),
    (306, "APIERR_NOTMINE", "the item is not in your Teamwork workspace"),
    (307, "APIERR_NOACCESSRIGHT", "no access right on the Teamwork server"),
    (308, "APIERR_BADPROPERTY", "property not available for this element or attribute"),
    (309, "APIERR_BADCLASSIFICATION", "classification cannot be set"),
    (310, "APIERR_NOTEXISTINGLAYER", "layer parameter index does not exist"),
    (311, "APIERR_NOCURRATTRSET", "no current attribute set"),
    (401, "APIERR_MODULNOTINSTALLED", "the add-on is not installed"),
    (402, "APIERR_MODULCMDMINE", "an add-on cannot call itself"),
    (403, "APIERR_MODULCMDNOTSUPPORTED", "command not supported by the target add-on"),
    (404, "APIERR_MODULCMDVERSNOTSUPPORTED", "command version too new for the target add-on"),
    (405, "APIERR_NOMODULEDATA", "no add-on data saved in the project"),
    (406, "APIERR_DEPRECATEDCALL", "deprecated call with no effect"),
    (501, "APIERR_PAROVERLAP", "paragraphs overlap"),
    (502, "APIERR_PARMISSING", "no paragraphs"),
    (503, "APIERR_PAROVERFLOW", "a paragraph ends past the content"),
    (504, "APIERR_PARIMPLICIT", "line break inside a paragraph"),
    (510, "APIERR_RUNOVERLAP", "text runs overlap"),
    (511, "APIERR_RUNMISSING", "no text runs"),
    (512, "APIERR_RUNOVERFLOW", "a text run ends past the content"),
    (513, "APIERR_RUNIMPLICIT", "gap between text runs"),
    (514, "APIERR_RUNPROTECTED", "attempt to overwrite a protected text run"),
    (520, "APIERR_EOLOVERLAP", "line ends are not in ascending order"),
    (530, "APIERR_TABOVERLAP", "tabulators are not in ascending order"),
    (901, "APIERR_NOTINIT", "another call must initialize this command first"),
    (902, "APIERR_NESTING", "the function is not reentrant"),
    (903, "APIERR_NOTSUPPORTED", "not supported by this Archicad"),
    (904, "APIERR_REFUSEDCMD", "command refused for this identifier"),
    (905, "APIERR_REFUSEDPAR", "command refused with these parameters"),
    (906, "APIERR_READONLY", "the location is read-only"),
    (907, "APIERR_SERVICEFAILED", "a Teamwork service failed"),
    (908, "APIERR_COMMANDFAILED", "the undoable command threw an exception"),
    (909, "APIERR_NEEDSUNDOSCOPE", "must be called inside an undoable scope"),
    (910, "APIERR_UNDOSCOPEMISUSE", "must not be called inside an undoable scope"),
    (1001, "APIERR_MISSINGCODE", "not implemented yet"),
    (1002, "APIERR_MISSINGDEF", "the library part file is missing"),
];

/// The general codes of `GSRoot/Definitions.hpp`. DevKit 28 dropped -100, -111 and -117.
#[rustfmt::skip]
const GS: &[Entry] = &[
    (-19, "ErrRead", "read error"),
    (-34, "ErrDskFul", "disk full"),
    (-36, "ErrIO", "input/output error"),
    (-39, "ErrEof", "end of file"),
    (-43, "ErrFnf", "file not found"),
    (-50, "ErrParam", "bad parameter"),
    (-54, "ErrPerm", "permission denied"),
    (-61, "ErrWrPerm", "no write permission"),
    (-100, "ErrNoScrap", "empty clipboard"),
    (-108, "ErrMemoryFull", "out of memory"),
    (-109, "ErrNilHandle", "nil handle"),
    (-111, "ErrMemWZ", "operation on a free memory block"),
    (-117, "ErrMemLocked", "memory block is locked"),
    (-128, "ErrUserCanceled", "cancelled by the user"),
    (-2015, "ErrTime", "invalid time"),
    (-7001, "ErrNilPtr", "nil pointer"),
    (-7002, "ErrEmptyHandle", "empty handle"),
    (-7003, "Error", "unspecified error"),
    (-7004, "Cancel", "cancelled"),
    (-7005, "ExceptionError", "an exception was raised"),
];

/// The name and meaning of `code`, if the headers define it.
pub(super) fn describe(code: i32) -> Option<(&'static str, &'static str)> {
    let (table, key) = match code.checked_sub(API_START) {
        Some(offset @ 0..=0xffff) => (API, offset),
        _ => (GS, code),
    };
    table
        .iter()
        .find(|entry| entry.0 == key)
        .map(|&(_, name, meaning)| (name, meaning))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_and_general_codes_are_named() {
        let name = |code| describe(code).map(|(name, _)| name);
        assert_eq!(name(-2130313112), Some("APIERR_BADPARS"));
        assert_eq!(name(-2130312312), Some("APIERR_REFUSEDCMD"));
        assert_eq!(name(-7004), Some("Cancel"));
        assert_eq!(name(0), None);
        assert_eq!(name(API_START), None);
        assert_eq!(name(i32::MAX), None);
    }

    #[test]
    fn no_code_is_listed_twice() {
        for table in [API, GS] {
            for (i, entry) in table.iter().enumerate() {
                assert!(table[i + 1..].iter().all(|other| other.0 != entry.0));
            }
        }
    }
}
