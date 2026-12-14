//! The trainer's and manager's further training (`FUN_004a5e9c`, from
//! `FUN_006da3a9`'s state 4 as the half weeks reach 0x3c, day 210, right
//! behind the betting shop's redraw): where the game's switch for it
//! stands (`DAT_00b5d154`), every human sits the exam of dialog 65
//! (`CFortbildungTrainerManager`) — the start dialog's message 0xd2
//! (`FUN_004a5fc7`) first draws each his six questions from
//! `texte/fort.saq`, two of each grade; with the switch off, every human
//! passes as he stands (+0x17cf one). Then each human sits it in turn
//! ([`Sitting`]): six questions, a wrong answer adding fault points by its
//! grade, and the verdict going into his record once he clicks OK.

use a3_files::fort::Questions;

use crate::random::Random;
use crate::records::{MANAGERS, Records};

/// The half week of the exam (`DAT_00b5cbd2 == 0x3c`).
pub const HALF_WEEK: u16 = 0x3c;
/// The game's switch for the exam among the options (`DAT_00b5d154`,
/// one at a new game, `FUN_006c6290`; cleared by `FUN_00787d4c`'s start).
const SWITCH: usize = 0x18;
/// The grade of each of the six questions (`DAT_00881144`).
const GRADES: [usize; 6] = [0, 0, 1, 1, 2, 2];
/// The exam's verdict in the manager (the object's +0x17cf, the record's
/// +0x19bf): nought failed, 1 passed, 2 without a fault.
const VERDICT: usize = 0x19bf;
const PASSED: u8 = 1;
/// The verdict of a sitting without a fault point.
const FAULTLESS: u8 = 2;
/// The manager's word (the object's +0x17c4, the record's +0x19b4) whose
/// bit 0x80 a pass sets.
const FLAGS: usize = 0x19b4;
const PASSED_FLAG: u16 = 0x80;
/// The fault points a human may gather and still pass, by the game's
/// difficulty (`DAT_00881150`, the dialog's +0x214c).
const ALLOWED: [i16; 6] = [6, 6, 6, 5, 5, 5];
/// How long the verdict on an answer stands before the next question:
/// the thread `FUN_004a7059` posts message 0x7e7 after 2.5 s, and a click
/// before that is dropped (+0x2978 cleared by `FUN_004a79d5`).
pub const ANSWER_SECONDS: f32 = 2.5;
/// The texts of the first question's kinds (`FUN_004a70dd`'s switch on a
/// draw below 8), its club question asked where the human has a club.
pub const CLUB_TEXTS: [u16; 8] = [0x843, 0x920, 0x921, 0x922, 0x923, 0x926, 0x924, 0x925];
/// The verdict on an answer: "Richtig", and "Falsch" with the right answer
/// behind it.
pub const RIGHT_TEXT: u16 = 0xa3d;
pub const WRONG_TEXT: u16 = 0xa3c;
/// The verdict on the sitting where the question stood, under the heading
/// "Testergebnis" where the count of questions stood (`FUN_004a7eeb`).
pub const PASSED_TEXT: u16 = 0xa3e;
pub const FAILED_TEXT: u16 = 0xa3f;
pub const RESULT_TEXT: u16 = 0xa40;

/// The questions each human sits, by his number (`DAT_00b5cb90`'s order).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exam {
    pub questions: Vec<(i16, [i16; 6])>,
    /// The human's sitting while dialog 65 shows it.
    pub sitting: Option<Sitting>,
}

/// What a question asks: a club question by its text, or the file's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Club(u16),
    File(String),
}

/// One human's sitting of the exam, dialog 65 (`CFortbildungTrainerManager`)
/// by its offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sitting {
    /// His number among the humans (+0x2148).
    pub human: i16,
    /// His first and last name (control 1640).
    pub name: String,
    /// The fault points he may gather and still pass (+0x214c).
    pub allowed: i16,
    /// The fault points so far (+0x214a) and the wrong answers (+0x2950).
    pub points: i16,
    pub wrong: i16,
    /// The question on show, from 1 (+0x296c).
    pub number: i16,
    pub asked: Asked,
    /// The three answers as the rows show them, and the right one's row
    /// (+0x296e) and text (+0x2930).
    pub rows: [String; 3],
    pub right_row: usize,
    pub right: String,
    /// Whether an answer is taken (+0x2978).
    pub armed: bool,
    /// The verdict on the last answer, while it stands: right, or wrong.
    pub said: Option<bool>,
    /// Whether he passed, once the sixth answer's verdict has gone.
    pub passed: Option<bool>,
    picks: [i16; 6],
    file: Questions,
}

impl Sitting {
    /// The dialog opens for a human (`FUN_004a6ad4`): his first question,
    /// one on his club where he has one (`FUN_004a70dd`), the file's
    /// otherwise (`FUN_004a7599`).
    pub fn begin(records: &Records, human: i16, picks: [i16; 6], file: Questions, random: &mut Random) -> Option<Self> {
        let manager = records.managers.get(usize::try_from(human - 1).ok()?)?;
        let difficulty = usize::from(manager.difficulty() & 0x7f);
        let mut sitting = Self {
            human,
            name: format!("{} {}", manager.first_name(), manager.last_name()),
            allowed: ALLOWED[difficulty.min(ALLOWED.len() - 1)],
            points: 0,
            wrong: 0,
            number: 1,
            asked: Asked::File(String::new()),
            rows: Default::default(),
            right_row: 0,
            right: String::new(),
            armed: false,
            said: None,
            passed: None,
            picks,
            file,
        };
        if manager.country() == 0 {
            sitting.file_question(random);
            return Some(sitting);
        }
        let kind = random.below(CLUB_TEXTS.len() as u32) as usize;
        // A kind that finds nothing to ask leaves the file's question.
        let answers = club_answers(records, kind, (manager.country(), manager.team()), random);
        match answers {
            Some([right, first, second]) => {
                sitting.asked = Asked::Club(CLUB_TEXTS[kind]);
                sitting.right_row = random.below(3) as usize;
                sitting.rows = match sitting.right_row {
                    0 => [right.clone(), first, second],
                    1 => [first, right.clone(), second],
                    _ => [second, first, right.clone()],
                };
                sitting.right = right;
                sitting.armed = true;
            }
            None => sitting.file_question(random),
        }
        Some(sitting)
    }

    /// The file's question of the slot the question's number points at
    /// (`FUN_004a7599`): two of the three wrong answers, none twice, and
    /// the right one's row.
    fn file_question(&mut self, random: &mut Random) {
        let pick = self.picks[usize::try_from(self.number - 1).unwrap_or(0).min(5)];
        let question = usize::try_from(pick).ok().and_then(|q| self.file.questions.get(q));
        let answer = |k: usize| question.and_then(|q| q.answers.get(k)).cloned().unwrap_or_default();
        self.asked = Asked::File(question.map(|q| q.text.clone()).unwrap_or_default());
        let first = random.below(3) as usize + 1;
        let mut second = random.below(3) as usize + 1;
        if second == first {
            second = if second == 3 { 1 } else { second + 1 };
        }
        self.right_row = random.below(3) as usize;
        let (right, first, second) = (answer(0), answer(first), answer(second));
        self.rows = match self.right_row {
            0 => [right.clone(), first, second],
            1 => [second, right.clone(), first],
            _ => [first, second, right.clone()],
        };
        self.right = right;
        self.armed = true;
    }

    /// An answer clicked (`FUN_004a7b4f`): taken only while armed; its
    /// sound drawn whether it plays or not (`FUN_004a91a4`, `FUN_004a91fd`),
    /// a wrong one adding three less its question's grade to the points.
    pub fn answer(&mut self, row: usize, random: &mut Random) -> bool {
        if !self.armed {
            return false;
        }
        self.armed = false;
        let right = row == self.right_row;
        if right {
            random.below(17);
        } else {
            random.below(23);
            let grade = GRADES[usize::try_from(self.number - 1).unwrap_or(0).min(5)];
            self.points += 3 - grade as i16;
            self.wrong += 1;
        }
        self.said = Some(right);
        true
    }

    /// The answer's verdict has stood its time (`OnUser7E7`): the next
    /// question, the file's, or after the sixth the sitting's verdict
    /// (`FUN_004a7eeb`, its sound's draw below 2).
    pub fn go_on(&mut self, random: &mut Random) {
        self.said = None;
        self.number += 1;
        if self.number < 7 {
            self.file_question(random);
        } else {
            random.below(2);
            self.rows = Default::default();
            self.passed = Some(self.points <= self.allowed);
        }
    }

    /// Whether the answer's verdict stands, waiting for the next question.
    pub fn waiting(&self) -> bool {
        !self.armed && self.passed.is_none()
    }

    /// OK clicked on the verdict: it goes into his record
    /// (`FUN_004a5fc7` behind the dialog), nought failed, 1 passed and 2
    /// without a fault point, a pass setting his bit 0x80.
    pub fn finish(&self, records: &mut Records) {
        let Some(m) = usize::try_from(self.human - 1).ok().and_then(|i| records.managers.get_mut(i)) else { return };
        if self.points > self.allowed {
            m.put::<u8>(VERDICT, 0);
        } else {
            m.put::<u8>(VERDICT, if self.points == 0 { FAULTLESS } else { PASSED });
            let flags = m.get::<u16>(FLAGS);
            m.put::<u16>(FLAGS, flags | PASSED_FLAG);
        }
    }
}

/// The first question's answers of `kind` on the human's club
/// (`FUN_004a70dd`'s switch): the right one first, none where the kind
/// finds nothing to ask.
fn club_answers(records: &Records, kind: usize, club: (u16, u16), random: &mut Random) -> Option<[String; 3]> {
    match kind {
        0 => first_match(records, club, random),
        1 => first_round_goals(records, club, false, random),
        2 => first_round_goals(records, club, true, random),
        3 => forwards(records, club),
        4 => goals_extreme(records, club, true),
        5 => goals_extreme(records, club, false),
        6 => table_end(records, club, true),
        7 => table_end(records, club, false),
        _ => None,
    }
}

/// Kinds 1 and 2 (`FUN_004a8491` the goals conceded, `FUN_004a867b` those
/// scored): the club's goals over the first round's played matchdays,
/// 1 to the teams less one (the copy's +2, `FUN_006907da`), at home its
/// own the first figure of the result (`FUN_0068ff59`, `FUN_0040dd10`);
/// two wrong counts drawn about it, none below nought nor twice — the
/// first up to five off (below 10), the second up to seven (below 15).
fn first_round_goals(records: &Records, (country, number): (u16, u16), scored: bool, random: &mut Random) -> Option<[String; 3]> {
    let team = records.team(country, number)?;
    let league = crate::opponent::League::of(records, team.country().into(), team.level())?;
    let place = usize::from(team.league_place());
    let mut goals: i16 = 0;
    for matchday in 1..league.teams() {
        let Some((home, _, Some((h, a)))) = league.result(matchday, place) else { continue };
        let own = if (home == place) == scored { h } else { a };
        goals = goals.wrapping_add(i16::from(own));
    }
    let first = loop {
        let g = goals - 5 + random.below(10) as i16;
        if g != goals && g >= 0 {
            break g;
        }
    };
    let second = loop {
        let g = goals - 7 + random.below(15) as i16;
        if g != goals && g != first && g >= 0 {
            break g;
        }
    };
    Some([goals.to_string(), first.to_string(), second.to_string()])
}

/// The forwards' position, the first of a man's (the handle's +3).
const FORWARD: u8 = 10;

/// Kind 3 (`FUN_004a8865`): the forwards of the club's squad (+0xb50,
/// +0xe2), one more, and one less — two more where that is not above
/// nought.
fn forwards(records: &Records, (country, number): (u16, u16)) -> Option<[String; 3]> {
    let team = records.team(country, number)?;
    let count = team
        .players()
        .into_iter()
        .filter_map(|id| records.player(id))
        .filter(|p| p.positions()[0] == FORWARD)
        .count() as i16;
    let fewer = if count - 1 > 0 { count - 1 } else { count + 2 };
    Some([count.to_string(), (count + 1).to_string(), fewer.to_string()])
}

/// The club's league table as the exam reads it (`FUN_00692045`,
/// `FUN_007293ea(0, played, 0)`): the penalties counted only once the
/// season is over.
fn league_table(records: &Records, (country, number): (u16, u16)) -> Option<Vec<crate::statistics::Row>> {
    use crate::statistics::{ALL, table, unpenalised_table};
    let team = records.team(country, number)?;
    let league = crate::opponent::League::of(records, team.country().into(), team.level())?;
    Some(if league.played() == league.matchdays() {
        table(records, &league, ALL)
    } else {
        unpenalised_table(records, &league, ALL)
    })
}

/// A table row's club by name (`FUN_0063e52f` with the club's +0x104).
fn row_name(records: &Records, country: u16, rows: &[crate::statistics::Row], at: usize) -> String {
    rows.get(at)
        .and_then(|r| records.team(country, u16::try_from(r.team).ok()?))
        .map_or_else(String::new, |t| t.name())
}

/// Kinds 4 and 5 (`FUN_004a8944` the most goals scored, `FUN_004a8bcf`
/// the fewest, from 200 down): the one club with them, none where two
/// share them; the wrong ones the top two of the table not it, or the
/// bottom two.
fn goals_extreme(records: &Records, club: (u16, u16), most: bool) -> Option<[String; 3]> {
    let rows = league_table(records, club)?;
    let mut best: i32 = if most { -1 } else { 200 };
    let (mut at, mut shared) = (0, true);
    for (i, row) in rows.iter().enumerate() {
        if (most && row.goals_for > best) || (!most && row.goals_for < best) {
            (best, at, shared) = (row.goals_for, i, false);
        } else if row.goals_for == best {
            shared = true;
        }
    }
    if shared {
        return None;
    }
    let n = rows.len();
    let (first, second) = if most {
        match at {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        }
    } else if at == n - 1 {
        (n.wrapping_sub(2), n.wrapping_sub(3))
    } else if at == n.wrapping_sub(2) {
        (n - 1, n.wrapping_sub(3))
    } else {
        (n - 1, n.wrapping_sub(2))
    };
    let name = |k| row_name(records, club.0, &rows, k);
    Some([name(at), name(first), name(second)])
}

/// Kinds 6 and 7 (`FUN_004a8eb6` the leader, `FUN_004a8fc7` the last):
/// the table's first, the second and third wrong; or its last, the two
/// above wrong.
fn table_end(records: &Records, club: (u16, u16), top: bool) -> Option<[String; 3]> {
    let rows = league_table(records, club)?;
    let n = rows.len();
    let at = |k: usize| if top { k } else { n.wrapping_sub(1 + k) };
    let name = |k| row_name(records, club.0, &rows, at(k));
    Some([name(0), name(1), name(2)])
}

/// The first question's kind 0 (`FUN_004a829d`): how the club's first
/// league match of the season ended, from its league's results
/// (`FUN_00692045`, `FUN_006907da` on matchday 1), with two wrong scores
/// of up to two goals a side, neither the right one nor each other; none
/// before that match is played.
fn first_match(records: &Records, (country, number): (u16, u16), random: &mut Random) -> Option<[String; 3]> {
    let team = records.team(country, number)?;
    let league = crate::opponent::League::of(records, team.country().into(), team.level())?;
    let (_, _, played) = league.result(1, usize::from(team.league_place()))?;
    let right = played?;
    // `FUN_004a9330` takes the second draw for the first goals.
    let mut score = || {
        let away = random.below(3) as u8;
        (random.below(3) as u8, away)
    };
    let first = loop {
        let s = score();
        if s != right {
            break s;
        }
    };
    let second = loop {
        let s = score();
        if s != right && s != first {
            break s;
        }
    };
    let text = |(a, b): (u8, u8)| format!("{a}:{b}");
    Some([text(right), text(first), text(second)])
}

/// The half week's exam. `counts` are the questions of each grade the
/// file holds, none where it is missing, and nobody sits it then.
pub fn half_week(records: &mut Records, counts: Option<[i32; 3]>, random: &mut Random) -> Option<Exam> {
    let order = records.globals.order();
    let humans = &order[..usize::from(records.globals.humans()).min(order.len())];
    if records.globals.game_options()[SWITCH] != 1 {
        for &human in humans {
            if let Some(m) = usize::try_from(human - 1).ok().and_then(|i| records.managers.get_mut(i)) {
                m.put::<u8>(VERDICT, PASSED);
            }
        }
        return None;
    }
    let counts = counts?;
    // The questions of every human, cleared before (`FUN_007cff4b` on
    // `DAT_008ec4b8`): six slots by his number, none twice among them all
    // — a nought still standing in a slot to come keeps the first question
    // out (`FUN_004a64f4`).
    let mut drawn = [[0i16; 6]; MANAGERS + 1];
    for &human in humans {
        let Some(at) = usize::try_from(human).ok().filter(|&h| h <= MANAGERS) else { continue };
        for (slot, &grade) in GRADES.iter().enumerate() {
            // `FUN_004a6479`: past the grades before it.
            let before: i32 = counts[..grade].iter().sum();
            let pick = loop {
                let pick = random.below(u32::try_from(counts[grade]).unwrap_or(0)) as i32 + before;
                let taken = humans
                    .iter()
                    .filter_map(|&h| drawn.get(usize::try_from(h).ok()?))
                    .any(|row| row.contains(&(pick as i16)));
                if !taken {
                    break pick;
                }
            };
            drawn[at][slot] = pick as i16;
        }
    }
    Some(Exam {
        questions: humans
            .iter()
            .filter_map(|&h| Some((h, *drawn.get(usize::try_from(h).ok()?)?)))
            .collect(),
        sitting: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One human draws two questions of each grade, none twice and never
    /// the first; with the switch off he passes without one.
    #[test]
    fn a_human_draws_two_questions_of_each_grade() {
        let mut records = Records::blank();
        records.globals.set_humans(1);
        records.globals.set_order([1, -1, -1, -1]);
        let mut options = records.globals.game_options();
        options[SWITCH] = 1;
        records.globals.set_game_options(options);
        let mut random = Random::from_state(12345, 67890);
        let exam = half_week(&mut records, Some([3, 4, 2]), &mut random).unwrap();
        let [(human, picks)] = exam.questions[..] else { panic!("{exam:?}") };
        assert_eq!(human, 1);
        assert!(picks[..2].iter().all(|&q| (1..3).contains(&q)) && picks[0] != picks[1], "{picks:?}");
        assert!(picks[2..4].iter().all(|&q| (3..7).contains(&q)) && picks[2] != picks[3], "{picks:?}");
        assert!(picks[4..].iter().all(|&q| (7..9).contains(&q)) && picks[4] != picks[5], "{picks:?}");
        assert_eq!(half_week(&mut records, None, &mut random), None);

        options[SWITCH] = 0;
        records.globals.set_game_options(options);
        assert_eq!(half_week(&mut records, Some([3, 4, 2]), &mut random), None);
        assert_eq!(records.managers[0].get::<u8>(VERDICT), PASSED);
    }

    /// On the kept saves: each club kind asks three answers, none twice —
    /// the leader and the last the table's ends, the goals of the first
    /// round as its results add up, the forwards those of the squad.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_club_questions_ask_the_club_and_its_league() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept").join("S2late.an3");
        if !path.exists() {
            eprintln!("no S2late.an3 among the kept saves");
            return;
        }
        let records = Records::from_save(a3_files::an3::Save::read(&path).unwrap()).unwrap();
        let human = records.globals.order()[0];
        let m = &records.managers[usize::try_from(human - 1).unwrap()];
        let club = (m.country(), m.team());
        let mut random = Random::from_state(12345, 67890);
        let rows = league_table(&records, club).unwrap();
        let team = records.team(club.0, club.1).unwrap();
        let league = crate::opponent::League::of(&records, team.country().into(), team.level()).unwrap();
        assert!(league.played() >= league.teams(), "{} of {}", league.played(), league.teams());
        for kind in 1..8 {
            let answers = club_answers(&records, kind, club, &mut random);
            eprintln!("kind {kind}: {answers:?}");
            let Some([right, first, second]) = answers else {
                assert!(kind == 4 || kind == 5, "kind {kind} asks nothing");
                continue;
            };
            assert!(!right.is_empty() && right != first && right != second && first != second, "{kind}");
            let name = |k: usize| records.team(club.0, rows[k].team as u16).unwrap().name();
            match kind {
                1 | 2 => {
                    let place = usize::from(team.league_place());
                    let (mut scored, mut conceded) = (0, 0);
                    for (home, away, result) in (1..league.teams()).filter_map(|d| league.result(d, place)) {
                        let (h, a) = result.unwrap();
                        let (own, other) = if home == place { (h, a) } else { (a, h) };
                        assert!(home == place || away == place);
                        scored += i32::from(own);
                        conceded += i32::from(other);
                    }
                    assert_eq!(right, if kind == 1 { conceded } else { scored }.to_string());
                }
                3 => {
                    let n = team.players().iter().filter(|&&id| records.player(id).unwrap().positions()[0] == FORWARD).count();
                    assert_eq!((right, first), (n.to_string(), (n + 1).to_string()));
                }
                4 => assert!(rows.iter().filter(|r| r.goals_for >= rows.iter().map(|r| r.goals_for).max().unwrap()).count() == 1),
                6 => assert_eq!([right, first, second], [name(0), name(1), name(2)]),
                7 => assert_eq!(right, name(rows.len() - 1)),
                _ => {}
            }
        }
    }

    /// A human without a club sits six of the file's questions: each the
    /// right answer and two of the three wrong ones in its rows, a wrong
    /// answer costing three less its grade, a click while the verdict
    /// stands dropped; passing sets his verdict and his bit 0x80.
    #[test]
    fn a_sitting_scores_wrong_answers_by_their_grade() {
        let mut records = Records::blank();
        let file = Questions {
            counts: [2, 2, 2],
            questions: (0..6)
                .map(|q| a3_files::fort::Question {
                    text: format!("Q{q}"),
                    answers: (0..4).map(|a| format!("{q}.{a}")).collect(),
                })
                .collect(),
        };
        let mut random = Random::from_state(12345, 67890);
        let picks = [5, 4, 3, 2, 1, 0];
        let mut s = Sitting::begin(&records, 1, picks, file, &mut random).unwrap();
        assert_eq!((s.allowed, s.number, s.asked.clone()), (6, 1, Asked::File("Q5".into())));
        for number in 1..=6 {
            let q = picks[number - 1];
            assert_eq!(s.rows[s.right_row], format!("{q}.0"));
            let wrong: Vec<_> = (0..3).filter(|&r| r != s.right_row).map(|r| s.rows[r].clone()).collect();
            assert!(wrong[0] != wrong[1] && wrong.iter().all(|w| w.starts_with(&format!("{q}.")) && !w.ends_with(".0")), "{:?}", s.rows);
            // The first two answered wrong: grade 0, three points each.
            let row = if number <= 2 { (s.right_row + 1) % 3 } else { s.right_row };
            assert!(s.answer(row, &mut random));
            assert!(!s.answer(row, &mut random) && s.waiting());
            s.go_on(&mut random);
        }
        assert_eq!((s.points, s.wrong, s.passed), (6, 2, Some(true)));
        s.finish(&mut records);
        assert_eq!(records.managers[0].get::<u8>(VERDICT), PASSED);
        assert_eq!(records.managers[0].get::<u16>(FLAGS), PASSED_FLAG);
    }
}
