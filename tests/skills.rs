//! Claude and Codex must read the same skills.
use std::{fs, path::Path};

#[test]
fn both_copies_match() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let names = |p: &str| {
        let mut all: Vec<_> = fs::read_dir(root.join(p)).unwrap().map(|e| e.unwrap().file_name()).collect();
        all.sort();
        all
    };
    let skills = names(".claude/skills");
    assert_eq!(skills, names(".agents/skills"));
    for skill in skills {
        let read = |p: &str| fs::read_to_string(root.join(p).join(&skill).join("SKILL.md")).unwrap();
        assert_eq!(read(".claude/skills"), read(".agents/skills"), "run tools/sync-skills.sh");
    }
}
