//! The talk with the club's president over his board's crisis (dialog
//! 440, `CDiPraesidentenGespraech`): `texte\Praesid.txt` keeps three
//! blocks of lines — three questions the seed picks one of, then four
//! answers (`FUN_00531c20`'s parse, `strtok` by `\r`); the president
//! speaks to the manager by his first name and the manager to the
//! president by his (`FUN_005eee7f`'s `%2` and `%1`). Three rounds,
//! stepped by answer clicks (`FUN_00531f89`'s counter), then the talk
//! closes and the third round's answer comes back to the turn
//! (`CMyStartDialog::FUN_006d36bd`).

use a3_core::cycle::dialogs::PRESIDENT_TALK;

use super::{Args, Cx, Outcome, Reply, Screen, control, set};
use crate::pointer::Target;
use crate::view::View;

/// The president's words, his four answers to click.
const WORDS: u16 = 3610;
const ANSWERS: [u16; 4] = [4735, 4736, 4737, 5389];
/// The file's lines by block: three questions, four answers.
const BLOCK_LINES: usize = 7;
const ROUNDS: i32 = 3;

/// `FUN_005eee7f`: replace `%N` by the Nth word — the president's first
/// name for `%1`, the manager's for `%2` —; an empty word swallows one
/// space standing after it, a word not in the table becomes a `?`.
fn said(line: &str, president: &str, manager: &str) -> String {
    let words = [president, manager];
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '%' && chars.get(i + 1).is_some_and(|&d| d.is_ascii_digit() && d > '0') {
            let mut n = (chars[i + 1] as u8 - b'1') as usize;
            let mut j = i + 2;
            if chars.get(j).is_some_and(|d| d.is_ascii_digit()) {
                // The original's second digit enters as `d − 0x27`,
                // which keeps the index at N − 1 even for a `0` — so
                // `%10` takes the tenth word.
                n = n * 10 + chars[j] as u32 as usize - 39;
                j += 1;
            }
            if n < words.len() {
                out.push_str(words[n]);
                if words[n].is_empty() && chars.get(j) == Some(&' ') {
                    j += 1;
                }
            } else {
                out.push('?');
            }
            i = j;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

#[derive(Default)]
pub struct PresidentTalk {
    /// The talk's club and the seeds its lines were picked by.
    club: (u16, u16),
    seeds: [u16; 3],
    /// The round standing, on the dialog's own counter (`+0xa44`,
    /// nought before the first page).
    round: i32,
    /// The file's lines, decoded once per game (`FUN_00531c20` reads
    /// the text once into the dialog's statics).
    lines: Option<Vec<String>>,
}

impl PresidentTalk {
    /// The round's page: the block's seeded question and its four
    /// answers, each with the two names in its places.
    fn show(&mut self, cx: &mut Cx, view: &mut View) {
        let (Some(lines), Some(records)) =
            (self.lines.as_deref(), cx.state.records.as_ref())
        else {
            return;
        };
        let block = self.round as usize * BLOCK_LINES;
        let Some(page) = lines.get(block..block + BLOCK_LINES) else {
            return;
        };
        let president = a3_core::board_election::president_first(records, self.club);
        let slot = cx
            .state
            .season
            .as_ref()
            .and_then(|s| records.human_slot(s.current))
            .and_then(|slot| records.managers.get(slot));
        let manager = slot.map(|m| m.first_name()).unwrap_or_default();
        let round = self.round as usize;
        let question = usize::from(self.seeds[round]).min(page.len() - 1);
        set(view, cx.dialog, WORDS, said(&page[question], &president, &manager));
        for (id, line) in ANSWERS.iter().zip(&page[3..]) {
            set(view, cx.dialog, *id, said(line, &president, &manager));
        }
    }
}

impl Screen for PresidentTalk {
    fn ids(&self) -> &[u16] {
        &[PRESIDENT_TALK]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        if let Args::PresidentTalk { club, seeds } = args {
            self.club = club;
            self.seeds = seeds;
        }
        self.round = -1;
        if self.lines.is_none() {
            self.lines = cx.game.file("texte/Praesid.txt").ok().map(|bytes| {
                bytes
                    .split(|&b| b == b'\r')
                    .map(|line| {
                        let line = line.strip_suffix(&[b'\n'][..]).unwrap_or(line);
                        a3_files::sav::cp1252(line)
                    })
                    .collect()
            });
        }
        let dialog = cx.dialog;
        for id in ANSWERS {
            if let Some(c) = control(dialog, id) {
                view.set_clickable(c, true);
            }
        }
        self.round = 0;
        self.show(cx, view);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        match target {
            Target::Control(c) => match ANSWERS.iter().position(|&id| dialog.controls[c].id == Some(id)) {
                Some(choice) => {
                    // The original stores the choice by round in its
                    // word table and steps; the third round's step
                    // closes, and only that choice counts (`FUN_006d36bd`).
                    if self.round + 1 < ROUNDS {
                        self.round += 1;
                        self.show(cx, view);
                        Outcome::Stay
                    } else {
                        Outcome::Close(Reply::Choice(choice))
                    }
                }
                None => Outcome::Stay,
            },
            _ => Outcome::Stay,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::said;

    #[test]
    fn names_fill_both_places() {
        assert_eq!(said("Ach, %2, schwere Zeiten.", "Rudi", "Toni"), "Ach, Toni, schwere Zeiten.");
        assert_eq!(said("Keine Sorgen, %1.", "Rudi", "Toni"), "Keine Sorgen, Rudi.");
    }

    #[test]
    fn empty_name_swallows_one_space() {
        // Only a space standing right behind the word is eaten — the
        // comma behind it stays, as in the original's scan.
        assert_eq!(said("Du, %2, hallo.", "Rudi", ""), "Du, , hallo.");
        assert_eq!(said("%1 hallo.", "", "Toni"), "hallo.");
    }

    #[test]
    fn word_beyond_the_table_is_a_question_mark() {
        assert_eq!(said("%3", "Rudi", "Toni"), "?");
    }
}
