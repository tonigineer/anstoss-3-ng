//! `texte/textmodus.bin`: the tree of text blocks the live text's duel
//! tells a chance by and decides it with (`FUN_007345da` reads it whole
//! once, `FUN_007344f0` hangs each record under its parent,
//! `FUN_0073417d` copies a record into its block, `FUN_00733ebc` sets the
//! parents). An eight-byte head nobody reads, then the records one after
//! the other, each led by its level in the tree (an int; below one the
//! file ends) and cut to four bytes: the block's fields, five counts —
//! one for each language — and then for each language a text and as many
//! more ways to put it as its count says. Plain cp1252, not enciphered.
//!
//! A record hangs under the nearest block above it whose depth is below
//! its level: the root's children stand at level one. The game keeps a
//! block in 0x80 bytes, its fields at other offsets than the file's
//! ([`Block::byte`] reads them by the game's); the root, a block of its
//! own, has the id nought and the text "Root".

use std::path::Path;

/// The file inside the game directory.
pub const DIR: &str = "texte";
pub const FILE: &str = "textmodus.bin";

/// The head before the first record (`FUN_007345da`'s `local_1c`).
const HEAD: usize = 8;
/// The languages a record tells its text in; the game reads the one at
/// `DAT_01c6bf94`, German the first.
pub const LANGUAGES: usize = 5;
/// The record's fields before its counts, past its level, and where the
/// texts start (`FUN_0073417d`'s 0x2a): the read language's count goes
/// to the block's +0x36, one more, and its texts to +0x38 on.
const FIELDS: usize = 0x2a;
const TEXTS: usize = FIELDS + 2 * LANGUAGES;
/// Where the game keeps a record's fields in its block, by the record's
/// offset past the level (`FUN_0073417d`): the fields from +0x14 to +0x38
/// of the block, then its flags (+0x78) and its second flags (+0x7c).
const PLACES: [(usize, usize, usize); 25] = [
    (0x04, 0x14, 2),
    (0x06, 0x16, 2),
    (0x08, 0x18, 1),
    (0x09, 0x19, 1),
    (0x0a, 0x1a, 2),
    (0x0c, 0x1c, 2),
    (0x0e, 0x1e, 1),
    (0x0f, 0x1f, 1),
    (0x10, 0x20, 1),
    (0x11, 0x21, 1),
    (0x12, 0x22, 2),
    (0x14, 0x24, 1),
    (0x15, 0x25, 1),
    (0x16, 0x26, 1),
    (0x17, 0x34, 1),
    (0x18, 0x27, 1),
    (0x19, 0x28, 1),
    (0x1a, 0x29, 1),
    (0x1b, 0x2a, 1),
    (0x1c, 0x2c, 2),
    (0x1e, 0x2e, 1),
    (0x1f, 0x2f, 5),
    (0x24, 0x78, 4),
    (0x28, 0x7c, 2),
    (0x00, 0x04, 4),
];
/// The block's bytes the game keeps the record's fields in (+0x00 to
/// +0x80), the pointers and texts left out.
const BLOCK: usize = 0x80;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// Its depth in the tree, the root's nought: the record's level in a
    /// file whose levels climb one at a time.
    pub depth: i32,
    /// The block's bytes as the game keeps them (`FUN_0073417d`'s copy);
    /// its pointers (+0x08 parent, +0x0c first child, +0x10 next, +0x38
    /// texts) and the texts' count (+0x36) stand at nought — [`Block::parent`] and [`Block::children`]
    /// hold them.
    bytes: [u8; BLOCK],
    /// The texts in each language: the text, and the other ways to put
    /// it.
    pub texts: [Vec<String>; LANGUAGES],
    /// The block above it, the root none.
    pub parent: Option<usize>,
    /// The blocks below it, in the file's order.
    pub children: Vec<usize>,
}

impl Block {
    /// The byte at the game's offset in the block.
    pub fn byte(&self, at: usize) -> u8 {
        self.bytes.get(at).copied().unwrap_or(0)
    }

    /// The short at the game's offset.
    pub fn short(&self, at: usize) -> i16 {
        i16::from_le_bytes([self.byte(at), self.byte(at + 1)])
    }

    /// The word at the game's offset.
    pub fn word(&self, at: usize) -> u32 {
        u32::from_le_bytes([self.byte(at), self.byte(at + 1), self.byte(at + 2), self.byte(at + 3)])
    }

    /// +0x04: the record's number in the file, which tells one chosen
    /// block from the next.
    pub fn key(&self) -> u32 {
        self.word(0x04)
    }

    /// +0x14: the id the duel looks the block up by (`FUN_0073faf0`),
    /// nought for most.
    pub fn id(&self) -> u16 {
        self.short(0x14) as u16
    }

    /// +0x16: the block's plain weight among its siblings
    /// (`FUN_0073fb10`).
    pub fn weight(&self) -> i16 {
        self.short(0x16)
    }

    /// +0x26: the state the duel goes on in once the block is chosen,
    /// nought to stay (`FUN_0073fc60`).
    pub fn next_state(&self) -> u8 {
        self.byte(0x26)
    }

    /// +0x78: the block's flags.
    pub fn flags(&self) -> u32 {
        self.word(0x78)
    }

    /// +0x7c: the block's second flags.
    pub fn second_flags(&self) -> u16 {
        self.short(0x7c) as u16
    }

    /// The text in a language.
    pub fn text(&self, language: usize) -> &str {
        self.texts.get(language).and_then(|t| t.first()).map_or("", String::as_str)
    }

    /// A block under no parent telling `text` in every language, its
    /// bytes laid at the game's offsets: what a test weighs.
    pub fn with(text: &str, fields: &[(usize, &[u8])]) -> Block {
        let mut bytes = [0; BLOCK];
        for &(at, value) in fields {
            bytes[at..at + value.len()].copy_from_slice(value);
        }
        let texts = std::array::from_fn(|_| vec![text.to_owned()]);
        Block { depth: 1, bytes, texts, parent: None, children: Vec::new() }
    }
}

/// The tree, its root first and every block after the one above it, in
/// the file's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    pub blocks: Vec<Block>,
}

impl Tree {
    /// The first block in the tree's order carrying the id
    /// (`FUN_00737061` from the root: the block, then its children, then
    /// its siblings); the id nought finds the root.
    pub fn find(&self, id: u16) -> Option<usize> {
        self.blocks.iter().position(|b| b.id() == id)
    }

    pub fn get(&self, at: usize) -> Option<&Block> {
        self.blocks.get(at)
    }
}

fn root() -> Block {
    Block {
        depth: 0,
        bytes: [0; BLOCK],
        texts: std::array::from_fn(|_| vec!["Root".to_owned()]),
        parent: None,
        children: Vec::new(),
    }
}

/// The tree of the file; none if a record is cut short.
pub fn parse(file: &[u8]) -> Option<Tree> {
    let mut blocks = vec![root()];
    // the path from the root down to the last block, by index
    let mut path = vec![0usize];
    let mut at = HEAD;
    while let Some(level) = file.get(at..at + 4).map(|b| i32::from_le_bytes(b.try_into().unwrap())) {
        if level < 1 {
            break;
        }
        let r = file.get(at + 4..)?;
        let mut bytes = [0; BLOCK];
        for &(from, to, len) in &PLACES {
            bytes[to..to + len].copy_from_slice(r.get(from..from + len)?);
        }
        let mut counts = [0usize; LANGUAGES];
        for (k, c) in counts.iter_mut().enumerate() {
            let at = FIELDS + 2 * k;
            *c = i16::from_le_bytes([*r.get(at)?, *r.get(at + 1)?]).max(0) as usize;
        }
        let mut end = TEXTS;
        let texts = std::array::from_fn(|k| {
            let mut t = Vec::new();
            for _ in 0..=counts[k] {
                let Some(len) = r.get(end..).and_then(|s| s.iter().position(|&b| b == 0)) else { break };
                t.push(crate::sav::cp1252(&r[end..end + len]));
                end += len + 1;
            }
            t
        });
        if texts.iter().zip(&counts).any(|(t, &c)| t.len() != c + 1) {
            return None;
        }
        // FUN_007344f0: a record whose level is not past the last
        // block's depth goes up to that block's parent, and so on
        while path.len() > 1 && blocks[*path.last()?].depth >= level {
            path.pop();
        }
        let parent = *path.last()?;
        let me = blocks.len();
        blocks[parent].children.push(me);
        blocks.push(Block { depth: blocks[parent].depth + 1, bytes, texts, parent: Some(parent), children: Vec::new() });
        path.push(me);
        at += 4 + ((end + 3) & !3);
    }
    Some(Tree { blocks })
}

/// Reads the file of an installation; none where it is missing.
pub fn load(game_dir: &Path) -> Option<Tree> {
    let dir = game_dir.join(DIR);
    let path = std::fs::read_dir(&dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(FILE)))?;
    parse(&std::fs::read(path).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record of the level, id, weight, next state and flags with one
    /// German text and one English.
    fn record(level: i32, id: u16, weight: i16, next: u8, flags: u32, text: &str) -> Vec<u8> {
        let mut r = level.to_le_bytes().to_vec();
        let mut f = [0u8; TEXTS];
        f[4..6].copy_from_slice(&id.to_le_bytes());
        f[6..8].copy_from_slice(&weight.to_le_bytes());
        f[0x16] = next;
        f[0x24..0x28].copy_from_slice(&flags.to_le_bytes());
        r.extend_from_slice(&f);
        for t in [text, "en", "", "", ""] {
            r.extend_from_slice(t.as_bytes());
            r.push(0);
        }
        while r.len() % 4 != 0 {
            r.push(0);
        }
        r
    }

    /// A level two under a level one hangs below it, a level three after
    /// a level one hangs below that one too, and the next level one goes
    /// back to the root; the fields land at the game's offsets.
    #[test]
    fn the_records_hang_under_their_parents() {
        let mut file = vec![0; HEAD];
        for r in [
            record(1, 1000, 1, 0, 5, "LM / RM"),
            record(2, 1010, 20, 9, 0x8000_0005, "Passspiel"),
            record(1, 2000, 3, 0, 0, "b"),
            record(3, 0, 2, 0, 0, "c"),
        ] {
            file.extend(r);
        }
        file.extend([0; 4]);
        let tree = parse(&file).unwrap();
        assert_eq!(tree.blocks.len(), 5);
        assert_eq!(tree.blocks[0].children, vec![1, 3]);
        assert_eq!((tree.blocks[1].children.clone(), tree.blocks[3].children.clone()), (vec![2], vec![4]));
        assert_eq!((tree.blocks[4].parent, tree.blocks[4].depth), (Some(3), 2));
        let b = &tree.blocks[2];
        assert_eq!((b.id(), b.weight(), b.next_state(), b.flags()), (1010, 20, 9, 0x8000_0005));
        assert_eq!((b.text(0), b.text(1), b.byte(0x18)), ("Passspiel", "en", 0));
        assert_eq!((tree.find(2000), tree.find(0), tree.find(7)), (Some(3), Some(0), None));
    }

    /// The installation's tree: 4912 records under the root, 21 at the
    /// first level; the open attack's "LM / RM" first, its pass's "Paß zu
    /// S" two levels down, and the steps' block 2044 nowhere.
    #[test]
    #[ignore]
    fn the_installations_tree_parses() {
        let Some(dir) = std::env::var_os("ANSTOSS3_DIR") else { return };
        let tree = load(Path::new(&dir)).expect("textmodus.bin");
        assert_eq!((tree.blocks.len(), tree.blocks[0].children.len()), (4913, 21));
        let first = &tree.blocks[1];
        assert_eq!((first.id(), first.text(0), first.key()), (1000, "LM / RM", 2));
        let pass = tree.find(1018).unwrap();
        assert_eq!((tree.blocks[pass].text(0), tree.blocks[pass].depth), ("Paß zu S", 3));
        let high = &tree.blocks[tree.blocks[pass].children[0]];
        assert_eq!(high.texts[0].len(), 5);
        assert_eq!(high.text(1), "%1 sends a high ball into the penalty area...");
        assert_eq!(tree.find(2044), None);
        assert_eq!(tree.blocks[tree.find(6020).unwrap()].text(0), "Ball kommt hoch in den Strafraum");
    }
}
