//! Reader for RAGE RPF archives.
//!
//! Supports RPF7 (GTA V Legacy and Enhanced, including nested archives),
//! the GTA IV archives (IMG3, RPF2, RPF3), the unencrypted data of RPF9
//! (GTA VI; see [`rpf9`]) and, with the `rdr2` feature, RPF8 (RDR2).
//!
//! # Licence of the `rdr2` feature
//!
//! RPF8 decryption uses `rage-tfit2`, which is licensed under the
//! AGPL-3.0-only. The feature is off by default; enabling it puts the whole
//! program under the AGPL.
//!
//! # Process-wide defaults
//!
//! [`vfs::resolve`] opens archives by itself, so it takes their keys from
//! registries set once at start-up: [`gta4::set_default_key`] (and
//! `rpf8::set_defaults` with `rdr2`). Programs that open archives directly
//! can pass keys explicitly instead ([`Gta4Archive::open`],
//! `Rpf8::open_with_keys`) and need not touch the registries.
#![forbid(unsafe_code)]

mod error;
pub mod gta4;
pub mod rpf7;
#[cfg(feature = "rdr2")]
pub mod rpf8;
pub mod rpf9;
pub mod vfs;

// The modules had flat names before they were grouped by archive version;
// these keep `rage_rpf::rpf8_names` and the like working.
pub use gta4::{img_editor as gta4_editor, rpf_editor as gta4_rpf_editor};
pub use rpf7::{editor, writer};
#[cfg(feature = "rdr2")]
pub use rpf8::{editor as rpf8_editor, exe as rpf8_exe, keys as rpf8_keys, names as rpf8_names};
pub use rpf9::{index as rpf9_index, names as rpf9_names};

/// How deep archives may be nested in each other. The game nests at most a
/// few levels; a crafted archive that contains itself would recurse forever.
pub const MAX_NESTING: u8 = 16;

/// How deep folders may be nested inside one archive. The games stay well
/// below it; the walks over an archive go one call deeper per folder, and a
/// crafted table of a million folders inside each other would end them with
/// a stack overflow.
pub const MAX_FOLDER_DEPTH: usize = 64;

/// Whether `path` has no more folders above its file than [`MAX_FOLDER_DEPTH`].
pub(crate) fn is_shallow(path: &str) -> bool {
    path.bytes().filter(|b| matches!(b, b'/' | b'\\')).count() <= MAX_FOLDER_DEPTH
}

/// Of the byte ranges (start, length) of the archives inside one archive,
/// those that share bytes with another of them.
///
/// A real archive keeps each archive inside it in a place of its own. A
/// crafted one can list the same small archive a thousand times, and do so
/// again inside it, level after level: walking it would open a thousand to
/// the sixteenth archives from a file of a few hundred KiB. An archive that
/// shares its bytes is therefore not opened ([`RpfError::NotAnArchive`]),
/// which leaves at most as many archives to open as fit into the file.
pub(crate) fn shared_ranges(mut ranges: Vec<(u64, u64)>) -> std::collections::HashSet<(u64, u64)> {
    ranges.retain(|&(_, len)| len > 0);
    ranges.sort_unstable();
    let mut shared = std::collections::HashSet::new();
    // The range seen so far that reaches furthest.
    let mut furthest: Option<(u64, u64)> = None;
    for range in ranges {
        let end = range.0.saturating_add(range.1);
        match furthest {
            Some(before) if range.0 < before.0.saturating_add(before.1) => {
                shared.insert(before);
                shared.insert(range);
                if end > before.0.saturating_add(before.1) {
                    furthest = Some(range);
                }
            }
            _ => furthest = Some(range),
        }
    }
    shared
}

/// The reason given for an archive that [`shared_ranges`] lists.
pub(crate) const SHARED: &str = "shares its data with another archive";

/// Most bytes one entry may unpack to. The largest files of the games are a
/// few hundred MB; the limit keeps a crafted entry from exhausting memory.
pub const MAX_UNPACKED: u64 = 2 << 30;

/// Most bytes reserved up front for an entry whose size comes from the archive.
pub(crate) const PREALLOCATE: u64 = 64 << 20;

/// The little-endian u32 at `at`; 0 past the end. Callers check the table
/// sizes first, so a short read only happens on a bug, never a panic.
pub(crate) fn word(b: &[u8], at: usize) -> u32 {
    use rage_core::bytes::LeRead;
    b.u32_at(at).unwrap_or(0)
}

pub use error::RpfError;
pub use gta4::{Gta4Archive, Gta4Entry, Gta4EntryId, Gta4EntryKind, Gta4Format};
pub use rpf7::editor::{ArchiveEditor, Backup, CommitStats};
pub use rpf7::writer::{ArchiveWriter, RawEntry, entry_for, file_entry, resource_entry};
pub use rpf7::{Encryption, Entry, EntryId, EntryKind, Rpf7};
#[cfg(feature = "rdr2")]
pub use rpf8::Rpf8;
pub use rpf9::Rpf9;

/// Runs something parallel that others wait for, on threads of its own. The
/// shared ones may all be waiting for it; and one that waited for it there
/// could meanwhile take up work that needs the result, and wait for itself.
pub fn in_own_threads<R: Send>(work: impl FnOnce() -> R + Send) -> R {
    std::thread::scope(|scope| {
        let thread = scope.spawn(|| match rayon::ThreadPoolBuilder::new().build() {
            Ok(pool) => pool.install(work),
            Err(_) => work(),
        });
        match thread.join() {
            Ok(result) => result,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

#[cfg(test)]
mod depth_tests {
    use super::{MAX_FOLDER_DEPTH, is_shallow};

    #[test]
    fn a_path_is_shallow_up_to_the_limit_of_folders() {
        let folders = |n: usize| format!("{}file.txt", "d/".repeat(n));
        assert!(is_shallow("file.txt"));
        assert!(is_shallow(&folders(MAX_FOLDER_DEPTH)));
        assert!(!is_shallow(&folders(MAX_FOLDER_DEPTH + 1)));
        assert!(!is_shallow(&folders(MAX_FOLDER_DEPTH + 1).replace('/', "\\")));
    }
}

#[cfg(test)]
mod shared_tests {
    use super::shared_ranges;

    fn shared(ranges: &[(u64, u64)]) -> Vec<(u64, u64)> {
        let mut out: Vec<_> = shared_ranges(ranges.to_vec()).into_iter().collect();
        out.sort_unstable();
        out
    }

    #[test]
    fn archives_in_places_of_their_own_share_nothing() {
        assert!(shared(&[]).is_empty());
        assert!(shared(&[(512, 512), (1024, 512), (0, 512)]).is_empty(), "side by side");
        assert!(shared(&[(512, 0), (512, 0), (512, 100)]).is_empty(), "empty entries are no archives");
    }

    #[test]
    fn the_same_place_twice_and_overlapping_places_are_shared() {
        assert_eq!(shared(&[(512, 512), (512, 512)]), [(512, 512)]);
        assert_eq!(shared(&[(512, 512), (1023, 10), (2048, 8)]), [(512, 512), (1023, 10)]);
        // One archive around two others that do not touch each other.
        assert_eq!(shared(&[(600, 10), (512, 1000), (700, 10), (4096, 1)]), [(512, 1000), (600, 10), (700, 10)]);
        // Ends beyond what a number holds do not wrap around.
        assert_eq!(shared(&[(u64::MAX - 8, 100), (u64::MAX - 4, 100)]), [(u64::MAX - 8, 100), (u64::MAX - 4, 100)]);
    }
}
