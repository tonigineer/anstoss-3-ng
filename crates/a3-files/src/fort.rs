//! `texte/fort.saq`: the questions of the trainer's and manager's further
//! training (dialog 65, `CFortbildungTrainerManager`). Three counts — the
//! questions of each grade, one after the other (`FUN_004a5fc7` reads only
//! these, into `DAT_008ec514`) —, the count of offsets and the size of the
//! texts, then two offsets for each question (its text, its answers) and
//! the texts, each byte stored as 255 less itself (`FUN_004a6ad4`). The
//! answers stand in one text, split at the commas outside quotes
//! (`FUN_004a78e9`): the right one first, then three wrong ones.

use std::path::Path;

pub const DIR: &str = "texte";
pub const FILE: &str = "fort.saq";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    /// The right answer first.
    pub answers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Questions {
    /// How many questions each grade holds, the easiest first.
    pub counts: [i32; 3],
    pub questions: Vec<Question>,
}

fn i32_at(b: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The answers' text split at its commas outside quotes, which stay.
fn split(answers: &[u8]) -> Vec<String> {
    let mut parts = Vec::new();
    let (mut from, mut quoted) = (0, false);
    for (k, &b) in answers.iter().enumerate() {
        if b == b'"' {
            quoted = !quoted;
        } else if b == b',' && !quoted {
            parts.push(crate::sav::cp1252(&answers[from..k]));
            from = k + 1;
        }
    }
    parts.push(crate::sav::cp1252(&answers[from..]));
    parts
}

/// The file's counts and questions; none if it is cut short.
pub fn parse(file: &[u8]) -> Option<Questions> {
    let counts = [i32_at(file, 0)?, i32_at(file, 4)?, i32_at(file, 8)?];
    let offsets = usize::try_from(i32_at(file, 12)?).ok()?;
    let size = usize::try_from(i32_at(file, 16)?).ok()?;
    let texts: Vec<u8> = file.get(20 + 4 * offsets..20 + 4 * offsets + size)?.iter().map(|&b| !b).collect();
    let text = |k: usize| -> Option<&[u8]> {
        let at = usize::try_from(i32_at(file, 20 + 4 * k)?).ok()?;
        let rest = texts.get(at..)?;
        Some(&rest[..rest.iter().position(|&b| b == 0).unwrap_or(rest.len())])
    };
    let questions = (0..offsets / 2)
        .map(|q| Some(Question { text: crate::sav::cp1252(text(2 * q)?), answers: split(text(2 * q + 1)?) }))
        .collect::<Option<Vec<_>>>()?;
    Some(Questions { counts, questions })
}

/// Reads the file of an installation; none where it is missing, and the
/// exam does not take place (`FUN_004a5fc7`).
pub fn load(game_dir: &Path) -> Option<Questions> {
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

    /// The installation's file: 236, 275 and 201 questions by grade, the
    /// first on the final of Bern with Rahn its right answer.
    #[test]
    #[ignore]
    fn the_installations_questions_parse() {
        let Some(dir) = std::env::var_os("ANSTOSS3_DIR") else { return };
        let fort = load(Path::new(&dir)).expect("fort.saq");
        assert_eq!(fort.counts, [236, 275, 201]);
        assert_eq!(fort.questions.len(), 712);
        let first = &fort.questions[0];
        assert!(first.text.starts_with("Wer erzielte 1954 im Finale von Bern"), "{}", first.text);
        assert_eq!(first.answers, ["Rahn", "Turek", "Morlock", "Schmidt"]);
        assert!(fort.questions.iter().all(|q| q.answers.len() == 4));
    }

    #[test]
    fn commas_inside_quotes_stay_in_their_answer() {
        assert_eq!(split(b"\"Ja, sicher\",Nein,Vielleicht,Nie"), ["\"Ja, sicher\"", "Nein", "Vielleicht", "Nie"]);
    }
}
