//! Names out of letters that Segoe UI doesn't have. Without this they are boxes, because Windows is only asked for another
//! font when a whole alphabet is missing, and decorated letters don't belong to one.
use slint::fontique_012::{fontique::GenericFamily, shared_collection};

#[cfg(windows)]
const MORE: [&str; 12] = ["Segoe UI Emoji", "Segoe UI Symbol", "Cambria Math", "Segoe UI Historic", "Gadugi", "Ebrima", "Nirmala UI", "Leelawadee UI", "Javanese Text", "Microsoft YaHei UI", "Yu Gothic UI", "Malgun Gothic"];
#[cfg(not(windows))]
const MORE: [&str; 2] = ["FreeSerif", "Unifont"];

/// Has every text look in these fonts last. None is read before a letter needs it.
pub fn add() {
    let mut fonts = shared_collection();
    let found: Vec<_> = MORE.iter().filter_map(|name| fonts.family_id(name)).collect();
    fonts.append_generic_families(GenericFamily::SansSerif, found.into_iter());
}
