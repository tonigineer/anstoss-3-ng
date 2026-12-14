//! A man who earns less than a team-mate of his strength asks the human
//! manager for more (`FUN_0060aa05`, "EreignisGehalt": the manager's own
//! news, family 9 of [`crate::private_news`]). One strength is drawn,
//! 2 to 8, and two different men of the squad with it. The less-paid one
//! asks when the gap is 15 percent of his pay or more, in the question
//! window `CEreignisFrage` (dialog 50, the question table's entry 0x11
//! at `0x88f090`). A larger gap asks for a larger raise, and a greedy man
//! asks for the larger of two.
//!
//! In the original the window comes up inside the news (`FUN_005f2813`,
//! event 0xfd), and a refusal draws the man's reaction there
//! (`FUN_0060bbb4`, roll(5)). The replica asks once the day's matches are
//! played, as it does the fine question ([`crate::fine_question`]), so
//! the draws after a refused question come in a different order. The
//! quiet days (`FUN_005ef56c`, where the original takes the second row
//! with reaction 0) draw no news in the replica at all.

use crate::mood::MoodTables;
use crate::random::Random;
use crate::records::{Player, Records};

/// The family of the manager's news ([`crate::private_news::day`]).
pub const FAMILY: u16 = 9;

/// The question waiting for the club's manager (the question struct at
/// `0xa321c8`, cleared by `FUN_007cff4b` before it is filled): the man
/// who asks (`DAT_00a321f6`) and the better-paid team-mate he names
/// (`DAT_00a321f8`). `gap` says how much more the team-mate earns: 0 for
/// 15 to 40 percent, 1 for up to 100, 2 for more (`DAT_00a321fc`). `raise`
/// is what he asks for (`DAT_00a32200`), an index into [`RAISES`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dispute {
    pub club: (u16, u16),
    pub manager: usize,
    pub asker: u16,
    pub other: u16,
    pub gap: u8,
    pub raise: u8,
}

/// The strength drawn: roll(7) + 2, compared with the handle's +2
/// (R+0x21c).
const STRENGTHS: u32 = 7;
const LEAST_STRENGTH: u8 = 2;
/// At most this many tries to draw two different men of that strength.
const TRIES: usize = 5;
/// The gap in percent at which he asks, and the bounds of the two larger
/// classes (`> 0x28`, `> 0x64`).
const ASKS_FROM: i32 = 0xf;
const MUCH_OVER: i32 = 0x28;
const DOUBLE_OVER: i32 = 0x64;
/// The trait that makes him ask for the larger raise of his class
/// (handle +0x12, R+0x1ca bit 0x40).
const GREEDY: u16 = 0x40;
/// The raise in percent for each request (`0x88ef44`).
pub const RAISES: [i32; 5] = [10, 25, 33, 50, 100];
/// The most a salary word reaches.
const MOST: i32 = 60_000;

/// The salary's unit (`DAT_00a3b3e4`) and the appearance bonus's
/// (`DAT_00a3b3fc`).
const SALARY_UNIT: i32 = 1000;
const BONUS_UNIT: i32 = 100;
/// What a fixed transfer fee (handle +0x8e, R+0x156) and a regular place
/// (handle +0x96 bit 0x4000, R+0x15e) do to his pay (f32 0x8311e8, f32
/// 0x82e5c0).
const FIXED_FEE: f32 = 0.9;
const REGULAR_PLACE: u16 = 0x4000;
const REGULAR: f32 = 1.1;

/// The question's texts (`FUN_0060ba04`): the two men, the gap's words
/// (`0x88ef90`), his salary and bonus, the raise's words (`0x88ef9c`) and
/// the closing question, joined by "%s %s %s %s %s".
const QUESTION_TEXT: u16 = 699;
const GAP_TEXTS: [u16; 3] = [700, 701, 702];
const PAY_TEXT: u16 = 0x2bf;
const RAISE_TEXTS: [u16; 5] = [704, 705, 706, 707, 708];
const CLOSING_TEXT: u16 = 0x2c5;
/// The window's two rows, "Ja, klar" and "Natürlich nicht" (the entry's
/// +8 and +0xc; the third is hidden).
pub const ANSWERS: [u16; 2] = [275, 276];
/// The reply to the first row (`DAT_0088efb0`), and to the second, one
/// of five drawn in the window (`FUN_0060bbb4`, `DAT_0088efb4`).
pub const ACCEPTED_TEXT: u16 = 710;
pub const REACTION_TEXTS: [u16; 5] = [711, 712, 713, 714, 715];
/// "Ereignis" and the manager's name in the week's message
/// (`FUN_0064f456(0x13d0)`, `FUN_005f2813`).
pub const MESSAGE: u16 = 0x13d0;

/// The grievance a refusal can give him (`FUN_00770800(0x20)`).
const GRIEVANCE: u32 = 0x20;

/// What the human manager answered: the first row, or the second with
/// the reaction the window drew for it (0 to 4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Accepted,
    Refused(u8),
}

impl Answer {
    /// The answer as the window sends it back: 0 for the first row, one
    /// more than the reaction for the second.
    pub fn from_reply(reply: usize) -> Self {
        match reply.checked_sub(1) {
            None => Self::Accepted,
            Some(r) => Self::Refused(r.min(REACTION_TEXTS.len() - 1) as u8),
        }
    }

    pub fn reply(self) -> usize {
        match self {
            Self::Accepted => 0,
            Self::Refused(r) => 1 + usize::from(r),
        }
    }

    /// The window's text after the answer.
    pub fn text(self) -> u16 {
        match self {
            Self::Accepted => ACCEPTED_TEXT,
            Self::Refused(r) => REACTION_TEXTS[usize::from(r)],
        }
    }
}

/// The draw before the question (`FUN_0060aa05` up to its
/// `FUN_005f2813`): the strength, then two men of it, then for the larger
/// gaps a roll(2) for the raise. `None` when fewer than two men have the
/// strength, either earns nothing, they earn the same or the gap is under
/// 15 percent.
pub fn draw(records: &Records, (manager, club): (usize, (u16, u16)), random: &mut Random) -> Option<Dispute> {
    let strength = random.below(STRENGTHS) as u8 + LEAST_STRENGTH;
    let team = records.team(club.0, club.1)?;
    let men: Vec<u16> = team
        .players()
        .into_iter()
        .filter(|&id| records.player(id).is_some_and(|p| p.strength() == strength))
        .collect();
    if men.len() < 2 {
        return None;
    }
    let n = men.len() as u32;
    let (mut one, mut two) = (0, 0);
    for _ in 0..TRIES {
        one = men[random.below(n) as usize];
        two = men[random.below(n) as usize];
        if one != two {
            break;
        }
    }
    let matchdays = crate::interview::matchdays(records, team);
    let pay = |id: u16| records.player(id).map_or(0, |p| figure(p, matchdays));
    let (a, b) = (pay(one), pay(two));
    if a == 0 || b == 0 || a == b {
        return None;
    }
    let ((asker, less), other) = if a > b { ((two, b), one) } else { ((one, a), two) };
    // `|a − b| × 100.0f / less`, cut (`FUN_007e11c0`).
    let gap = (f64::from((a - b).abs()) * 100.0 / f64::from(less)) as i32;
    if gap < ASKS_FROM {
        return None;
    }
    let greedy = records.player(asker).is_some_and(|p| p.traits()[1] & GREEDY != 0);
    let (gap, raise) = if gap > MUCH_OVER {
        let class = if gap > DOUBLE_OVER { 2 } else { 1 };
        // The roll comes before the trait is looked at.
        let larger = random.below(2) == 0 || greedy;
        (class, 2 * class - u8::from(!larger))
    } else {
        (0, 0)
    };
    Some(Dispute { club, manager, asker, other, gap, raise })
}

/// His pay over a season (`FUN_0060b96c`): the salary in its unit and the
/// appearance bonus for each of the league's matchdays (`FUN_00692997`),
/// as a float, less with a fixed transfer fee and more with a regular
/// place, then cut.
fn figure(p: &Player, matchdays: i32) -> i32 {
    // Each step is stored as a float (`fstps`).
    let mut pay = (i32::from(p.salary()) * SALARY_UNIT) as f32;
    pay = (f64::from(pay) + f64::from(i32::from(p.appearance_bonus()) * matchdays)) as f32;
    if p.fixed_fee() != 0 {
        pay = (f64::from(pay) * f64::from(FIXED_FEE)) as f32;
    }
    if p.terms() & REGULAR_PLACE != 0 {
        pay = (f64::from(pay) * f64::from(REGULAR)) as f32;
    }
    pay as i32
}

impl Dispute {
    /// The question as the window shows it (`FUN_0060ba04`). `saq` gives
    /// the event texts, `money` writes an amount as the game does
    /// (`FUN_004daf8f`).
    pub fn question(&self, records: &Records, saq: &dyn Fn(u16) -> String, money: &dyn Fn(i64) -> String) -> String {
        let name = |id: u16| records.known_as(id).unwrap_or_default();
        let (salary, bonus) = records.player(self.asker).map_or((0, 0), |p| (p.salary(), p.appearance_bonus()));
        let men = saq(QUESTION_TEXT).replacen("%s", &name(self.asker), 1).replacen("%s", &name(self.other), 1);
        let pay = saq(PAY_TEXT)
            .replacen("%s", &money(i64::from(salary) * i64::from(SALARY_UNIT)), 1)
            .replacen("%s", &money(i64::from(bonus) * i64::from(BONUS_UNIT)), 1);
        let gap = saq(GAP_TEXTS[usize::from(self.gap).min(2)]);
        let raise = saq(RAISE_TEXTS[usize::from(self.raise).min(4)]);
        format!("{men} {gap} {pay} {raise} {}", saq(CLOSING_TEXT))
    }

    /// What the answer does (`FUN_0060aa05` after its `FUN_005f2813`).
    /// Accepted, his salary and bonus words go up by the raise, each held
    /// to 60000. Refused, his reaction decides: 0 his strength one down
    /// (not below 1) and the grievance 0x20; 1 the team's mood six down
    /// (`FUN_007147ce`), the fans' liking and the board's confidence five
    /// down (`FUN_0041849a`) and the grievance; 2 the confidence two up;
    /// 3 he is two more content with his trainer (`FUN_007007a1`) and the
    /// confidence two up; 4 twenty less content and the grievance.
    pub fn answer(&self, records: &mut Records, mood: &MoodTables, answer: Answer) {
        let Answer::Refused(reaction) = answer else {
            if let Some(p) = records.player_mut(self.asker) {
                let up = RAISES[usize::from(self.raise).min(4)] + 100;
                let raised = |word: u16| (i32::from(word) * up / 100).min(MOST) as u16;
                p.set_salary(raised(p.salary()));
                p.set_appearance_bonus(raised(p.appearance_bonus()));
            }
            return;
        };
        let grievance = |records: &mut Records| {
            if let Some(p) = records.player_mut(self.asker) {
                mood.set_reasons(p, GRIEVANCE);
            }
        };
        match reaction {
            0 => {
                if let Some(p) = records.player_mut(self.asker)
                    && p.strength() > 1
                {
                    p.set_strength(p.strength() - 1);
                }
                grievance(records);
            }
            1 => {
                crate::interview::team_mood(records, mood, (self.club.0 as u8, self.club.1 as i16), -6);
                self.standing(records, -5, -5);
                grievance(records);
            }
            2 => self.standing(records, 0, 2),
            3 => {
                if let Some(p) = records.player_mut(self.asker) {
                    crate::mood::change_trainer(p, 2);
                }
                self.standing(records, 0, 2);
            }
            _ => {
                if let Some(p) = records.player_mut(self.asker) {
                    crate::mood::change_trainer(p, -20);
                }
                grievance(records);
            }
        }
    }

    /// The fans' liking and the board's confidence moved
    /// (`FUN_0041849a(0, fans, 0, confidence)`; `FUN_004184d4` holds the
    /// liking to 0..100 as a signed byte, `FUN_00418597` the confidence).
    fn standing(&self, records: &mut Records, fans: i8, confidence: i32) {
        let Some(m) = records.managers.get_mut(self.manager) else { return };
        let mut liked = m.popularity();
        liked[1] = (liked[1] as i8).wrapping_add(fans).clamp(0, 100) as u8;
        m.set_popularity(liked);
        m.set_confidence((i32::from(m.confidence()) + confidence).clamp(0, 100) as i16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Save A's squad left with two men of strength 5, the first paid
    /// 100 a year, the second 250: the first asks, the gap over a hundred
    /// percent asks for half more or double, a greedy man always double;
    /// at 130 the gap of 30 percent asks for a tenth, at 110 none. The
    /// answers: the raise held to 60000, the refusals' strength, mood,
    /// standing and contentment.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_less_paid_of_two_men_of_a_strength_asks_and_is_answered() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mood = MoodTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let slot = usize::from(r.team(club.0, club.1).unwrap().humans()[1]) - 1;
        let men = r.team(club.0, club.1).unwrap().players();
        let (one, two) = (men[0], men[1]);
        for &id in &men {
            let p = r.player_mut(id).unwrap();
            p.set_strength(if id == one || id == two { 5 } else { 1 });
            p.set_appearance_bonus(0);
            p.set_fixed_fee(0);
            p.set_terms(p.terms() & !REGULAR_PLACE);
            p.set_traits([p.traits()[0], p.traits()[1] & !GREEDY]);
        }
        r.player_mut(one).unwrap().set_salary(100);
        r.player_mut(two).unwrap().set_salary(250);
        let seed = |r: &Records, keep: &dyn Fn(Option<Dispute>) -> bool| {
            (0..10_000u64).find(|&s| keep(draw(r, (slot, club), &mut Random::new(s)))).unwrap()
        };
        let none = seed(&r, &|d| d.is_none());
        assert_ne!(Random::new(none).below(STRENGTHS), 3, "another strength draws none");
        let s = seed(&r, &|d| d.is_some());
        let d = draw(&r, (slot, club), &mut Random::new(s)).unwrap();
        assert_eq!((d.asker, d.other, d.gap, d.manager, d.club), (one, two, 2, slot, club));
        assert!([3, 4].contains(&d.raise));
        let lesser = seed(&r, &|d| d.is_some_and(|d| d.raise == 3));
        let p = r.player_mut(one).unwrap();
        p.set_traits([p.traits()[0], p.traits()[1] | GREEDY]);
        assert_eq!(draw(&r, (slot, club), &mut Random::new(lesser)).unwrap().raise, 4, "greedy asks double");
        r.player_mut(two).unwrap().set_salary(130);
        assert_eq!(draw(&r, (slot, club), &mut Random::new(s)).map(|d| (d.gap, d.raise)), Some((0, 0)));
        r.player_mut(two).unwrap().set_salary(110);
        assert_eq!(draw(&r, (slot, club), &mut Random::new(s)), None, "ten percent asks nothing");
        // A fixed fee takes a tenth off his pay, a regular place adds one.
        let p = r.player(one).unwrap().clone();
        let mut fee = p.clone();
        fee.set_fixed_fee(1);
        fee.set_terms(fee.terms() | REGULAR_PLACE);
        assert_eq!((figure(&p, 34), figure(&fee, 34)), (100_000, 99_000));

        let d = Dispute { raise: 3, ..d };
        let copy = |r: &Records| Records::from_save(r.to_save()).unwrap();
        let mut a = copy(&r);
        a.player_mut(one).unwrap().set_appearance_bonus(40_000);
        d.answer(&mut a, &mood, Answer::Accepted);
        let p = a.player(one).unwrap();
        assert_eq!((p.salary(), p.appearance_bonus()), (150, 60_000));
        let mut a = copy(&r);
        d.answer(&mut a, &mood, Answer::Refused(0));
        let p = a.player(one).unwrap();
        assert_eq!(p.strength(), 4);
        assert_ne!(p.flags() & GRIEVANCE, 0);
        let mut a = copy(&r);
        let (liked, confidence, team_mood) =
            (r.managers[slot].popularity(), r.managers[slot].confidence(), r.team(club.0, club.1).unwrap().mood());
        d.answer(&mut a, &mood, Answer::Refused(1));
        assert_eq!(a.team(club.0, club.1).unwrap().mood(), team_mood.saturating_sub(6));
        assert_eq!(a.managers[slot].popularity()[1], liked[1].saturating_sub(5));
        assert_eq!(a.managers[slot].confidence(), (confidence - 5).max(0));
        let mut a = copy(&r);
        let trainer = r.player(one).unwrap().contentment()[0];
        d.answer(&mut a, &mood, Answer::Refused(4));
        assert_eq!(i32::from(a.player(one).unwrap().contentment()[0]), (i32::from(trainer) - 20).max(0));
        assert_eq!(Answer::from_reply(Answer::Refused(4).reply()), Answer::Refused(4));
        assert_eq!(Answer::from_reply(0).text(), ACCEPTED_TEXT);
    }
}
