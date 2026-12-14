//! The map generator's templates, `map_generator/**/*.txt` in the game
//! directory: lines like `Create_building_of_type 0002 at 047 048`, a kind
//! of building and the tile it stands on. The original reads them with
//! `fscanf("%s %d %s %d %d")` till a field fails (`FUN_007bfcf7`), so the
//! words between the numbers are not checked.

use std::io;
use std::path::{Path, PathBuf};

/// One line: the kind of building and its tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub kind: i32,
    pub x: i32,
    pub y: i32,
}

/// The lines of a template, as `FUN_007bfcf7` takes them: five fields at
/// a time, word, number, word, number, number; a number that is none ends
/// the file.
pub fn parse(bytes: &[u8]) -> Vec<Line> {
    let mut words = bytes.split(|b| b.is_ascii_whitespace()).filter(|w| !w.is_empty());
    let number = |w: Option<&[u8]>| -> Option<i32> { std::str::from_utf8(w?).ok()?.parse().ok() };
    let mut lines = Vec::new();
    loop {
        let Some(_) = words.next() else { break };
        let Some(kind) = number(words.next()) else { break };
        let Some(_) = words.next() else { break };
        let (Some(x), Some(y)) = (number(words.next()), number(words.next())) else { break };
        lines.push(Line { kind, x, y });
    }
    lines
}

/// A template named as the original's strings name it
/// (`map_generator/stadion1/gross.txt`), found under `game` whatever the
/// case of the directories on disk (`Stadion1`).
pub fn find(game: &Path, name: &str) -> io::Result<PathBuf> {
    let mut path = game.to_path_buf();
    for part in name.split(['/', '\\']) {
        let exact = path.join(part);
        if exact.exists() {
            path = exact;
            continue;
        }
        let found = std::fs::read_dir(&path)?
            .filter_map(Result::ok)
            .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("{name} under {}", game.display())))?;
        path = found.path();
    }
    Ok(path)
}

/// A template's lines, read from the game directory.
pub fn read(game: &Path, name: &str) -> io::Result<Vec<Line>> {
    Ok(parse(&std::fs::read(find(game, name)?)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_reads_as_fscanf_takes_it() {
        let text = b"Create_building_of_type 0002 at 047 048\r\nCreate_building_of_type 0083 at 049 048\r\nend";
        assert_eq!(parse(text), vec![Line { kind: 2, x: 47, y: 48 }, Line { kind: 83, x: 49, y: 48 }]);
    }
}
