//! The change journal trusts no path: nothing is written into OpenRAGE's own folder through it, and an entry
//! that someone else put into the journal cannot make Undo write or delete a file outside the game folder.

mod common;

use common::Scratch;
use openrage_app::install::undo_last;
use openrage_app::journal::Journal;

fn gta5(name: &str) -> Scratch {
    let s = Scratch::new(name);
    s.write("game/GTA5.exe", b"");
    s.write("game/mods/keep.txt", b"keep");
    s
}

/// Puts an entry into the journal the way a file dropped there from outside would.
fn forge(s: &Scratch, id: &str, text: &str, payload: Option<&[u8]>) {
    s.write(&format!("game/mods/.openrage/journal/{id}.txt"), text.as_bytes());
    if let Some(data) = payload {
        s.write(&format!("game/mods/.openrage/journal/{id}.bin"), data);
    }
}

#[test]
fn nothing_is_written_or_deleted_in_the_folder_of_openrage() {
    let s = gta5("journal-reserved");
    let journal = Journal::new(&s.join("game/mods"));
    for (in_game, rel) in [
        (true, "mods/.openrage/journal/999999.txt"),
        (false, ".openrage/journal/999999.txt"),
        (false, ".OpenRAGE\\journal\\999999.bin"),
        (true, "a/.openrage/b"),
    ] {
        let error = journal.write_file(in_game, rel, b"kind=created\n", "forged").unwrap_err();
        assert!(format!("{error:#}").contains("belongs to OpenRAGE"), "{rel}: {error:#}");
    }
    assert!(!s.join("game/mods/.openrage").exists(), "nothing was recorded either");
    s.write("game/mods/.openrage/journal/000001.txt", b"kind=created\narchive=keep.txt\n");
    assert!(journal.delete_file(".openrage/journal/000001.txt", "forged").is_err());
    assert!(s.join("game/mods/.openrage/journal/000001.txt").is_file());
}

#[test]
fn an_entry_with_a_path_outside_the_folder_is_not_undone() {
    let s = gta5("journal-escape");
    let outside = s.write("outside.txt", b"mine");
    let game = s.join("game");
    // A file "written" two folders above the game folder, and one "created" there.
    for (text, payload) in [
        ("kind=file\nin_game=true\nexisted=true\narchive=../outside.txt\n", Some(&b"overwritten"[..])),
        ("kind=file\nin_game=true\nexisted=false\narchive=../outside.txt\n", None),
        ("kind=created\narchive=../../outside.txt\n", None),
        (&format!("kind=file\nin_game=true\nexisted=true\narchive={}\n", outside.display()), Some(&b"overwritten"[..])),
        ("kind=created\narchive=.openrage/journal/000001.txt\n", None),
    ] {
        forge(&s, "000007", text, payload);
        let error = undo_last(&game).unwrap_err();
        assert!(format!("{error:#}").contains("cannot undo"), "{text}: {error:#}");
        assert_eq!(std::fs::read(&outside).unwrap(), b"mine", "{text}");
    }
    assert!(s.join("game/mods/.openrage/journal/000007.txt").is_file(), "the entry stays for the user to see");
}

#[test]
fn files_that_are_not_named_like_entries_are_no_entries() {
    let s = gta5("journal-names");
    let journal = Journal::new(&s.join("game/mods"));
    journal.write_file(false, "new.txt", b"new", "first").unwrap();
    // `+1` and `1` are the number 1 too, but an entry's files are found by its six digits.
    forge(&s, "+1", "kind=created\narchive=keep.txt\n", None);
    forge(&s, "1", "kind=created\narchive=keep.txt\n", None);
    let entries = journal.entries().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].description, "first");
    undo_last(&s.join("game")).unwrap().unwrap();
    assert!(!s.join("game/mods/new.txt").exists());
    assert!(s.join("game/mods/keep.txt").is_file());
}
