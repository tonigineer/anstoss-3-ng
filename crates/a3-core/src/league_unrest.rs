//! What a league match leaves on the minds of a club's men
//! (`FUN_00770bae`, run for the home club and then the away club once the
//! men's books are kept, `FUN_007108d3`): how the fans see each man of
//! the squad, and for each man who was free to play — the kick-off's
//! reset left him bit 0x80 of his match bits (R+0x25b, the handle's
//! +0x57) — the reasons the match gives or takes from him: a man brought
//! on or taken off less content with his trainer, one played out of his
//! position in a human's club perhaps sore at it, one far above his
//! team-mates in a club low in the table wanting more, the team's mood
//! on him, and now and then his small grievances forgotten.
//!
//! The function also counts, for each such man, the team-mates who stood
//! weaker, in worse form or weaker on his own kind of position, and
//! would weigh those counts — but only behind a test of his match bits
//! being nought, which bit 0x80 already rules out: none of it ever runs
//! (0x770d50, 0x771077), and the counts stay nought.

use crate::mood::{self, MoodTables};
use crate::random::Random;
use crate::records::{Player, Records};

/// The match bits (R+0x25b, the handle's +0x57): free to play, came on
/// (2) or went off (4).
const FREE: u8 = 0x80;
const CAME_ON_OR_OFF: u8 = 6;
const WENT_OFF: u8 = 4;
/// The main position of a keeper (R+0x21d, the handle's +0x3), and of a
/// forward.
const KEEPER: u8 = 1;
const FORWARD: u8 = 10;
/// The kind he played the match at (R+0x25d, the handle's +0x28).
const PLAYED_KIND: usize = 0x25d;
/// How often he has been played out of position, as the game counts it
/// (R+0x348, `FUN_00705aa3`).
const OUT_OF_POSITION: usize = 0x348;
/// A word of bits (R+0x1e2, the handle's +0xba): bit 0 costs the team's
/// mood and will to win; the match clears it and bit 3.
const MARKS: usize = 0x1e2;
const MARKS_CLEARED: u16 = 0xfff6;

/// The reasons the match sets or clears (`FUN_00770800`, `FUN_00770942`).
const NOT_IN_TEAM: u32 = 0x1;
const SUBSTITUTED: u32 = 0x8;
const OUT_OF_PLACE: u32 = 0x10;
const TOO_GOOD: u32 = 0x40;
const TEAM_GRIEVANCE: u32 = 0x80;
const FANS_HATE: u32 = 0x400;
const FANS_LOVE: u32 = 0x10000;
const GOOD_MOOD: u32 = 0x40000;
/// The reasons a small chance forgets (`FUN_007709c9`).
const SMALL_REASONS: u32 = 0xffff;

/// The second trait word's bits (R+0x1ca, the handle's +0x12): those that
/// double what a substitution costs him, those that may let him shrug it
/// off, the two of a man the fans are quick to turn on, the cheerful; the
/// first word's (R+0x1c8, +0x10) bit of a man who minds his position.
const TOUCHY: u16 = 0x6202;
const EASY_GOING: u16 = 0x1a4;
const FANS_TURN: u16 = 0x60;
const CHEERFUL: u16 = 0x4;
const MINDS_POSITION: u16 = 0x200;

/// The team's mood (club +0x9e) below which it may sour a man, above
/// which a cheerful man takes heart; the place in the table (club
/// +0x109) from which a man far above the team's mean wants more.
const MOOD_LOW: u8 = 50;
const MOOD_HIGH: u8 = 150;
const LOW_PLACE: u8 = 16;

/// The fans' view of him (R+0x282's low two bits, `FUN_00706467`).
const MANNER_MASK: u8 = 0xfc;
const NEUTRAL: u8 = 1;
const LOVED: u8 = 2;
const HATED: u8 = 3;

/// What a human club's man who played learns of his place as his books
/// are kept (`FUN_00745281`, the cup tie's `FUN_00744a69` for each man
/// with bit 1 of his match bits): one not taken off (bit 4), neither a
/// keeper by his main position (R+0x21d, the handle's +0x3) nor played as
/// one (+0x28), who played the kind of his main position loses the
/// reason 0x10 and so has his morale reckoned anew from his contentment
/// (`FUN_00770942`) — the post-match pass having moved his contentment
/// with the team without it (`FUN_00700b12`). Seams: one played at the
/// kind of his second or third position counts towards learning it
/// (`FUN_00705930`, `FUN_007059f9`; past 0x18 a throw of two swaps the
/// two and posts the news 0x44, 0x46 or 0x47), at another kind his count
/// of it (`FUN_00705b6c`, `FUN_00745cae`, `FUN_00745d3c`).
pub(crate) fn plays_his_place(p: &mut Player, kind: impl Fn(u8) -> u8) {
    let played = p.get::<u8>(PLAYED_KIND);
    let main = p.positions()[0];
    if p.match_bits() & WENT_OFF != 0 || main == KEEPER || played == KEEPER {
        return;
    }
    if kind(played) == main {
        mood::clear_reasons(p, OUT_OF_PLACE);
    }
}

/// What the match leaves on the men of a club's squad, in its order
/// (`FUN_00770bae`). `kind` is the kind of position a position makes (the
/// table at 0x89e23c).
pub fn after_match(
    records: &mut Records,
    tables: &MoodTables,
    kind: impl Fn(u8) -> u8,
    (nation, team): (u16, u16),
    played: usize,
    random: &mut Random,
) {
    let Some(t) = records.team(nation, team) else { return };
    let squad = t.players();
    let human = t.humans() != [0, 0];
    let place = t.table_place();
    // The strength of each man free to play (`FUN_006a115b`), their sum
    // and count.
    let strengths: Vec<i32> = squad
        .iter()
        .map(|&id| {
            records.player(id).filter(|p| p.match_bits() & FREE != 0).map_or(0, |p| {
                crate::lineup::strength(&crate::load::player(records, p), crate::load::fitness(p), p.doping())
            })
        })
        .collect();
    let free: Vec<i32> = squad
        .iter()
        .zip(&strengths)
        .filter(|(id, _)| records.player(**id).is_some_and(|p| p.match_bits() & FREE != 0))
        .map(|(_, &s)| s)
        .collect();
    // The sum as the game keeps it, a short.
    let sum = free.iter().sum::<i32>() as i16;
    let count = free.len() as i32;
    for (&id, &strength) in squad.iter().zip(&strengths) {
        let Some(p) = records.player(id) else { continue };
        let (loved, hated) = (loved(records, p), hated(p, played));
        let Some(p) = records.player_mut(id) else { continue };
        // How the fans see him: a favourite, a man they turn on, or
        // neither, the view written on a small chance.
        let view = if loved {
            tables.set_reasons(p, FANS_LOVE);
            (random.below(100) == 0).then_some(LOVED)
        } else if hated {
            tables.set_reasons(p, FANS_HATE);
            (random.below(50) == 0).then_some(HATED)
        } else {
            mood::clear_reasons(p, FANS_HATE);
            mood::clear_reasons(p, FANS_LOVE);
            (random.below(100) == 0).then_some(NEUTRAL)
        };
        if let Some(view) = view {
            p.set_manner(p.manner() & MANNER_MASK | view);
        }
        let bits = p.match_bits();
        if bits & FREE == 0 {
            continue;
        }
        if p.get::<u16>(MARKS) & 1 != 0 {
            team_down(records, tables, (nation, team));
        }
        let Some(p) = records.player_mut(id) else { continue };
        mood::clear_reasons(p, NOT_IN_TEAM);
        mood::clear_reasons(p, SUBSTITUTED);
        let main = p.positions()[0];
        let [first, second] = p.traits();
        if human {
            if kind(p.get::<u8>(PLAYED_KIND)) == main || p.get::<u8>(OUT_OF_POSITION) < 6 {
                mood::clear_reasons(p, OUT_OF_PLACE);
            } else if main == KEEPER || first & MINDS_POSITION == 0 {
                if random.below(100) < 10 {
                    tables.set_reasons(p, OUT_OF_PLACE);
                }
            } else {
                mood::clear_reasons(p, OUT_OF_PLACE);
            }
        }
        // Brought on or taken off: a quarter of his strength off his
        // contentment with the trainer, a sixth if he went off, twice it
        // for the touchy, on a coin's fall nothing for the easy-going.
        // The counts that would lessen it never run (0x7711ed).
        if main != KEEPER && bits & CAME_ON_OR_OFF != 0 {
            let mut by = f32::from(p.strength()) / 4.0;
            if bits & WENT_OFF != 0 {
                by = f32::from(p.strength()) / 6.0;
            }
            if second & TOUCHY != 0 {
                by += by;
            }
            if second & EASY_GOING != 0 && random.below(2) != 0 {
                by = 0.0;
            }
            mood::change_trainer(p, -(by as i32));
        }
        // Far above the team's mean in a club low in the table.
        if place < LOW_PLACE {
            mood::clear_reasons(p, TOO_GOOD);
        } else if count > 0 && i32::from(sum) / count + 15 < strength {
            tables.set_reasons(p, TOO_GOOD);
        }
        let mood_now = records.team(nation, team).map_or(100, |t| t.mood());
        let Some(p) = records.player_mut(id) else { continue };
        if mood_now < MOOD_LOW {
            if random.below(100) < 10 {
                tables.set_reasons(p, TEAM_GRIEVANCE);
            }
        } else if mood_now > MOOD_HIGH && second & CHEERFUL != 0 {
            tables.set_reasons(p, GOOD_MOOD);
        } else {
            mood::clear_reasons(p, TEAM_GRIEVANCE);
            mood::clear_reasons(p, GOOD_MOOD);
        }
        p.put::<u16>(MARKS, p.get::<u16>(MARKS) & MARKS_CLEARED);
        if random.below(100) == 0 {
            p.set_flags(p.flags() & !SMALL_REASONS);
            p.set_morale(mood::morale(p));
        }
    }
}

/// A favourite of the fans (`FUN_007709e8`): twenty league goals this
/// season (R+0x23c, the handle's +0x3e), else a keeper of more than four
/// saves (R+0x24f), else a man of 34 or more with 31 league matches played
/// through, else six goals coming on (R+0x248).
fn loved(records: &Records, p: &Player) -> bool {
    if p.goals()[0] >= 20 {
        return true;
    }
    if p.positions()[0] == KEEPER && p.saves() > 4 {
        return true;
    }
    let [came_on, went_off] = p.league_less();
    let through = i32::from(p.league_matches()) - (i32::from(went_off) + i32::from(came_on));
    if crate::free_agents::age(records, p) >= 34 && through >= 31 {
        return true;
    }
    p.joker_goals() >= 6
}

/// A man the fans turn on (`FUN_00770a72`): a forward past twenty league
/// matches with under five goals; else one whose grades of the last ten
/// matchdays he played (R+0x319 from `played` back, bits 6 and 7 played,
/// bits 2 to 5 the grade) average 45 or more in fifths over four or more
/// of them — 38 for a man of [`FANS_TURN`].
fn hated(p: &Player, played: usize) -> bool {
    if p.positions()[0] == FORWARD && p.league_matches() > 20 && p.goals()[0] < 5 {
        return true;
    }
    let played = played.min(45) as i32;
    let rows = p.matchdays();
    let (mut sum, mut count) = (0i32, 0i32);
    for at in ((played - 10).max(0)..played).rev() {
        let row = rows[at.clamp(0, 45) as usize];
        if row & 0xc0 != 0 {
            sum += i32::from((row & 0x3c) >> 2);
            count += 1;
        }
    }
    if count < 4 {
        return false;
    }
    let mean = sum * 5 / count;
    mean >= 45 || (p.traits()[1] & FANS_TURN != 0 && mean >= 38)
}

/// The team's mood ten down, the squad of a human's club told
/// (`FUN_007147ce`, `FUN_00771701`), and its will to win ten down within
/// ±200 (`FUN_0069efe8`).
fn team_down(records: &mut Records, tables: &MoodTables, (nation, team): (u16, u16)) {
    let Some(t) = records.team_mut(nation, team) else { return };
    let human = t.humans() != [0, 0];
    if human {
        crate::interview::team_mood(records, tables, (nation as u8, team as i16), -10);
    } else {
        t.set_mood(i32::from(t.mood()).saturating_sub(10).clamp(0, 200) as u8);
    }
    if let Some(t) = records.team_mut(nation, team) {
        t.set_will_to_win((i32::from(t.will_to_win()) - 10).clamp(-200, 200) as i16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use a3_files::an3::Save;
    use a3_files::exe::Exe;

    /// A computer club of save A's first German league, placed
    /// seventeenth: of its squad only two men were free to play, one
    /// brought on, of strength 4, one of strength 12. The man brought on
    /// loses a quarter of his strength off his contentment with the
    /// trainer; the strong one, far above the two's mean, wants more and
    /// is no longer sore at being left out; a man not free to play keeps
    /// his contentment. Each man of the squad draws once for the fans'
    /// view, each free man once more for his small grievances.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_man_brought_on_minds_it_and_one_far_above_a_low_team_wants_more() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let mood = MoodTables::load(&Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let league = crate::opponent::League::of(&records, 14, 0).unwrap();
        let team = (0..league.teams())
            .map(|place| league.team(place) as u16)
            .find(|&n| records.team(14, n).is_some_and(|t| t.humans() == [0, 0] && t.players().len() > 3))
            .expect("a computer club");
        let t = records.team_mut(14, team).unwrap();
        t.set_table_place(17);
        t.set_mood(100);
        let squad = t.players();
        let outfield: Vec<u16> =
            squad.iter().copied().filter(|&id| records.player(id).is_some_and(|p| p.positions()[0] != KEEPER)).collect();
        let (on, strong, out) = (outfield[0], outfield[1], outfield[2]);
        for &id in &squad {
            let p = records.player_mut(id).unwrap();
            p.set_match_bits(0);
            p.set_traits([0, 0]);
            p.set_flags(0);
            p.put::<u16>(MARKS, 0);
            let mut parts = p.contentment();
            parts[0] = 100;
            p.set_contentment(parts);
        }
        records.player_mut(on).unwrap().set_strength(4);
        records.player_mut(on).unwrap().set_match_bits(FREE | 1 | 2);
        records.player_mut(strong).unwrap().set_strength(12);
        records.player_mut(strong).unwrap().set_match_bits(FREE | 1);
        records.player_mut(strong).unwrap().set_flags(NOT_IN_TEAM);
        let mut random = Random::new(7);
        let mut counted = random.clone();
        after_match(&mut records, &mood, |k| k, (14, team), 0, &mut random);
        let trainer = |id: u16| records.player(id).unwrap().contentment()[0];
        assert_eq!(trainer(on), 99);
        assert_eq!(trainer(strong), 100);
        assert_eq!(trainer(out), 100);
        let flags = records.player(strong).unwrap().flags();
        assert!(flags & TOO_GOOD != 0 && flags & NOT_IN_TEAM == 0, "{flags:#x}");
        assert_eq!(records.player(on).unwrap().flags() & TOO_GOOD, 0);
        for _ in 0..squad.len() + 2 {
            counted.below(100);
        }
        assert_eq!(random.below(1000), counted.below(1000));
    }

    /// A defender of a human club who played his place through takes the
    /// morale his contentment holds now, the post-match pass having lifted
    /// it without one; taken off, or a keeper, or played elsewhere, he keeps
    /// the stale one.
    #[test]
    fn a_man_who_played_his_place_has_his_morale_reckoned_anew() {
        let kind = |k: u8| if k == 7 { 3 } else { k };
        let man = |main: u8, played: u8, bits: u8| {
            let mut p = Player::new(&vec![0; Player::SIZE]).unwrap();
            p.set_contentment([100, 100, 100, 100, 100, 100, 100]);
            p.set_flags(OUT_OF_PLACE | TOO_GOOD);
            p.set_morale(80);
            p.set_positions([main, 0, 0]);
            p.put::<u8>(PLAYED_KIND, played);
            p.set_match_bits(bits);
            plays_his_place(&mut p, kind);
            (p.morale(), p.flags())
        };
        assert_eq!(man(3, 7, 0x81), (90, TOO_GOOD));
        assert_eq!(man(3, 7, 0x85), (80, OUT_OF_PLACE | TOO_GOOD));
        assert_eq!(man(KEEPER, KEEPER, 0x81), (80, OUT_OF_PLACE | TOO_GOOD));
        assert_eq!(man(3, 9, 0x81), (80, OUT_OF_PLACE | TOO_GOOD));
    }
}
