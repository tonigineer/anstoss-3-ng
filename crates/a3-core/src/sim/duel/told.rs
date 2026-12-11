//! The live text: on a day told in it ([`crate::live::told`],
//! `DAT_00b5d19c` at 0x1b) each chosen block throws for one of its texts
//! (`FUN_007385c7`), whose placeholders take the scene's men, the keepers,
//! the referee, the duel's length, the clubs and the words of the side
//! the scene shows ([`slots`], `FUN_005eee7f`), and puts it on a line of
//! the pass's text (+0x55a) behind the lamp of the side on the ball
//! ([`lamp`], `FUN_00733d09`). A goal marks it with "}" ([`goal_mark`]).
//! A penalty opens with its club ([`penalty`]). The pass's end posts the
//! text to a marked match's commentary, or the lamps alone where the
//! chance was not told in full and then its cards ([`notices`]), then
//! the goal's line (+0x155a) ([`post_text`], [`post_goal`]).

use a3_files::textmodus::Block;

use super::effects::in_squad;
use super::steps::Attack;
use super::{weights, Duel};
use crate::live::{Card, Post, Words, WORDS};
use crate::random::Random;
use crate::records::Team;
use crate::sim::shown_at;

/// The scenes a short telling leaves untold until the live text has
/// begun the pass.
const UNTOLD_SHORT: [i16; 3] = [6, 7, 8];
/// The placeholders `%1` to `%40` (`FUN_005eee7f`'s 0x28), one past them
/// put as "?".
const SLOTS: usize = 0x28;
/// `%1` to `%5` the scene's attackers, `%6` to `%10` its defenders, by
/// their places in the cell.
const MEN: usize = 5;
const FOES_AT: usize = 5;
/// `%11` and `%12` the keepers, `%15` the referee, `%16` the length, `%17`
/// and `%18` the clubs, `%20` to `%26` the words of the side the scene
/// shows, `%30` to `%36` the other's; the rest stand empty.
const KEEPERS_AT: usize = 10;
const REFEREE_AT: usize = 14;
const LENGTH_AT: usize = 15;
const CLUBS_AT: usize = 16;
const NEAR_AT: usize = 19;
const FAR_AT: usize = 29;
/// The lane that shows the scene's mirror (+0x418), whose words are the
/// right's.
const MIRRORED: i16 = 1;
/// The first attacker's stand-in once the pass is told, by what the
/// step's move marks (+0x3be): one none, two "und", three "dieser".
const NONE: u16 = 1;
const AND: u16 = 2;
const THIS_ONE: u16 = 3;
/// The colours of the human's side and the computer's (`FUN_0073acef`),
/// and the black a name ends in.
const RED: char = '\u{4}';
const BLUE: char = '\u{5}';
const BLACK: char = '\u{6}';
/// The lamps: the first side's (2) and the second's (3); the pause each
/// stands with where the chance goes untold (0xb).
const FIRST_LAMP: char = '\u{2}';
const SECOND_LAMP: char = '\u{3}';
const PAUSE: char = '\u{b}';
/// A telling shorter than this posts its lamps alone.
const SHORTEST: usize = 3;
/// The goal's mark (0x7d) and its flag.
const GOAL: char = '}';
/// What follows the penalty's club (`DAT_008aa360`).
const PENALTY_END: &str = "...";
/// The club the national sides play as, whose article is the second
/// (`FUN_0063e6d1`), and the article past the table's four.
const NATIONAL: u8 = 200;
const NATIONAL_ARTICLE: usize = 2;
const NO_ARTICLE: usize = 4;

/// The way a chosen block puts its text (`FUN_007385c7`, the scene's
/// cell its object): a block that tells nothing ([`weights::NO_TEXT`]),
/// or any on a day not told in the live text, puts nothing; before the
/// pass is told, a chance left untold — or told short in the scenes 6 to
/// 8 — lights its lamp only. Else one throw among its texts in the
/// language (+0x36), the text's placeholders filled and its line put
/// behind the lamp; the pass is told (+0x554).
pub(super) fn tell(d: &mut Duel, a: &Attack, b: &Block, random: &mut Random) {
    if b.text(weights::LANGUAGE).starts_with(weights::NO_TEXT) || !a.clock.live_text {
        return;
    }
    if !d.begun && (!d.told || d.short && UNTOLD_SHORT.contains(&d.scene)) {
        lamp(d);
        return;
    }
    let texts = b.texts.get(weights::LANGUAGE).map_or(&[][..], Vec::as_slice);
    let way = random.below(texts.len() as u32) as usize;
    let words = a.data.map(|data| &data.words);
    let text = texts.get(way).map_or("", String::as_str);
    let text = words.map_or_else(|| text.to_owned(), |w| mark_words(text, &w.left));
    let line = fill(&text, &slots(d, a, words));
    lamp(d);
    append(&mut d.text, &line);
    append(&mut d.text, "\n");
    d.begun = true;
}

/// The placeholders' values (`FUN_007385c7`'s forty pointers): each
/// place of the cell's five attackers and five defenders a man of either
/// squad fills in his side's colour (`FUN_006968c4` with the cell's
/// +0x34, then +0x38; "%c%s\x06"), the first attacker's standing for
/// what the step's move marked once the pass is told; the keepers (the
/// elevens' first place) of their own squads; the referee's names
/// (`FUN_00637cbb` on the match's +0x44a, +0x44c); the duel's length
/// (+0x420); both clubs' phrase 0x13 in their colours (+0x43c, +0x4bc);
/// the words of the left, or of the right where the scene shows its
/// mirror (+0x418), and the others.
fn slots(d: &Duel, a: &Attack, words: Option<&Words>) -> Vec<String> {
    let mut s = vec![String::new(); SLOTS];
    let (ours, theirs) = colours(d, a);
    let (us, them) = (usize::from(!d.first), usize::from(d.first));
    let man = |id: u16, first: (Option<&Team>, usize, char), then: (Option<&Team>, usize, char)| {
        [first, then]
            .into_iter()
            .find(|&(team, _, _)| in_squad(team, id))
            .map(|(team, side, colour)| format!("{colour}{}{BLACK}", name(a, id, team, side)))
    };
    let attacker = (a.team, us, ours);
    let defender = (a.foe, them, theirs);
    if let Some(cell) = usize::try_from(d.scene).ok().and_then(|c| d.cells.get(c)) {
        for i in 0..MEN {
            s[i] = man(cell.men[i], attacker, defender).unwrap_or_default();
            s[FOES_AT + i] = man(cell.foes[i], defender, attacker).unwrap_or_default();
        }
    }
    if d.begun {
        match d.marks {
            NONE => s[0].clear(),
            AND => s[0] = words.map_or_else(String::new, |w| w.and.clone()),
            THIS_ONE => s[0] = words.map_or_else(String::new, |w| w.this_one.clone()),
            _ => {}
        }
    }
    let keeper = |team: Option<&Team>| team.map_or(0, |t| t.lineup()[0]);
    s[KEEPERS_AT] = man(keeper(a.team), attacker, (None, 0, ours)).unwrap_or_default();
    s[KEEPERS_AT + 1] = man(keeper(a.foe), defender, (None, 0, theirs)).unwrap_or_default();
    s[REFEREE_AT] = referee(a);
    s[LENGTH_AT] = d.length.to_string();
    if let Some(words) = words {
        s[CLUBS_AT] = club(words, a.team, ours);
        s[CLUBS_AT + 1] = club(words, a.foe, theirs);
        let (near, far) = if d.shown == MIRRORED { (&words.right, &words.left) } else { (&words.left, &words.right) };
        for k in 0..WORDS {
            s[NEAR_AT + k] = near[k].clone();
            s[FAR_AT + k] = far[k].clone();
        }
    }
    s
}

/// The colours of the attacker's men and the defender's
/// (`FUN_0073acef`, +0x558 and +0x559; the clubs' alike, `FUN_0073ad9b`,
/// `FUN_0073adef`): the human's side (club +0x8a) red, the computer's
/// blue; both a human's, the first side red; neither, the defender.
fn colours(d: &Duel, a: &Attack) -> (char, char) {
    let human = |team: Option<&Team>| team.is_some_and(|t| t.human() != 0);
    let (ours, theirs) = (human(a.team), human(a.foe));
    let red = if ours && theirs { d.first } else { ours };
    if red {
        (RED, BLUE)
    } else {
        (BLUE, RED)
    }
}

/// The name the live text calls a man of the side `side` by
/// (`FUN_007383ed`): in full where a man before him in his eleven
/// carries his surname (the match's +0x24c, +0x440 by his place,
/// [`crate::sim::Side::twin_names`]), else by his surname.
fn name(a: &Attack, id: u16, team: Option<&Team>, side: usize) -> String {
    let Some(records) = a.records else { return String::new() };
    let place = team.and_then(|t| t.lineup().iter().position(|&p| p == id));
    let twin = place.is_some_and(|k| a.m.sides[side].twin_names & 1 << k != 0);
    (if twin { records.known_as(id) } else { records.called(id) }).unwrap_or_default()
}

/// The referee's names (`FUN_00637cbb` on his record's two shorts, as
/// `FUN_0063161e` lays them at the match's +0x44a): both, the one there
/// is, or none.
fn referee(a: &Attack) -> String {
    let Some(records) = a.records else { return String::new() };
    let record = records.referee_record(a.m.referee_id);
    let short = |k: usize| record.and_then(|r| r.get(k..k + 2)).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
    match (short(0), short(2)) {
        (0, 0) => String::new(),
        (0, n) | (n, 0) => records.name(n).to_owned(),
        (first, last) => format!("{} {}", records.name(first), records.name(last)),
    }
}

/// A club's phrase 0x13 (`FUN_00732f44` with `FUN_00732dde`): the phrase
/// of its name's article with the name for its "1", the name alone where
/// the table names none, its two "%c" the club's colour and black (the
/// 6 `FUN_0073ae43` leaves on the stack).
fn club(words: &Words, team: Option<&Team>, colour: char) -> String {
    let Some(t) = team else { return String::new() };
    let article = if t.number() == NATIONAL {
        NATIONAL_ARTICLE
    } else {
        usize::from(t.article()).min(NO_ARTICLE)
    };
    let name = t.name();
    let phrase = &words.club[article];
    let text = match phrase.find('1') {
        _ if phrase.is_empty() => name,
        Some(at) => format!("{}{name}{}", &phrase[..at], &phrase[at + 1..]),
        None => phrase.clone(),
    };
    let mut args = [colour, BLACK].into_iter();
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' && chars.peek() == Some(&'c') {
            chars.next();
            out.extend(args.next());
        } else {
            out.push(c);
        }
    }
    out
}

/// The left's words in a text marked as the placeholders `%20` to `%26`
/// (`FUN_00733fc6`, as `texte/textmodus.bin` is read): each sweep looks
/// for each word at the first place its first letter stands, from the
/// second word on once one is marked; a word standing there whole, no
/// letter behind it, is marked and the sweep goes on behind it, and a
/// sweep that marks nothing more keeps the text up to the farthest of
/// those first letters and sweeps on behind.
fn mark_words(text: &str, words: &[String; WORDS]) -> String {
    let src: Vec<char> = text.chars().collect();
    let words: Vec<Vec<char>> = words.iter().map(|w| w.chars().collect()).collect();
    let mut out = String::new();
    let mut at = 0;
    loop {
        let mut far: Option<usize> = None;
        let mut k = 0;
        while k < WORDS {
            let word = &words[k];
            let found = word.first().and_then(|&c| src[at..].iter().position(|&s| s == c)).map(|p| p + at);
            if let Some(p) = found {
                if src[p..].starts_with(word) && !src.get(p + word.len()).is_some_and(char::is_ascii_alphabetic) {
                    out.extend(&src[at..p]);
                    out.push_str(&format!("%{}", k + NEAR_AT + 1));
                    at = p + word.len();
                    far = None;
                    k = 1;
                    continue;
                }
                far = far.max(Some(p));
            }
            k += 1;
        }
        let Some(far) = far else {
            out.extend(&src[at..]);
            return out;
        };
        out.extend(&src[at..=far]);
        at = far + 1;
    }
}

/// A text's placeholders filled (`FUN_005eee7f`): `%` and one digit from
/// 1, or two, the value of their number (`%1` the first); an empty value
/// takes the space behind it along, a number past the values puts "?".
fn fill(text: &str, values: &[String]) -> String {
    let c: Vec<char> = text.chars().collect();
    let digit = |i: usize| c.get(i).and_then(|d| d.to_digit(10)).map(|d| d as usize);
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        let Some(first) = (c[i] == '%').then(|| digit(i + 1)).flatten().filter(|&d| d > 0) else {
            out.push(c[i]);
            i += 1;
            continue;
        };
        i += 2;
        let number = match digit(i) {
            Some(second) => {
                i += 1;
                first * 10 + second
            }
            None => first,
        };
        match values.get(number - 1) {
            Some(value) => {
                out.push_str(value);
                if value.is_empty() && c.get(i) == Some(&' ') {
                    i += 1;
                }
            }
            None => out.push('?'),
        }
    }
    out
}

/// The lamp of the side on the ball — the attacker's, the defender's
/// once countered (+0x3a8) — lit once a pass (`FUN_00733d09`): its mark
/// (2 the first side's, 3 the second's) put into the text and kept in
/// turn (+0x53c, +0x540; +0x544 and +0x548 the place it took).
fn lamp(d: &mut Duel) {
    let first = d.first != d.countered;
    let side = usize::from(!first);
    if d.lit[side] {
        return;
    }
    let mark = if first { FIRST_LAMP } else { SECOND_LAMP };
    append(&mut d.text, &mark.to_string());
    d.lamps.push(mark);
    d.lit[side] = true;
}

/// `strcat` onto the pass's text: what stands behind its first nought is
/// written over.
fn append(text: &mut String, s: &str) {
    if let Some(at) = text.find('\0') {
        text.truncate(at);
    }
    text.push_str(s);
}

/// The text up to its first nought, as C reads it.
fn c_str(text: &str) -> &str {
    text.split('\0').next().unwrap_or("")
}

/// The goal's mark in the pass's text (`FUN_0073ae43` at 0x73cbe8): "}"
/// and its flag, 1 where the attacker led on the match's +0x50/+0x54 —
/// the other way round once countered — else nought, which ends the
/// text there; the next line is written over it.
pub(super) fn goal_mark(d: &mut Duel, goals: [i16; 2]) {
    let (ours, theirs) = if d.first { (goals[0], goals[1]) } else { (goals[1], goals[0]) };
    let flag = (theirs < ours) != d.countered;
    append(&mut d.text, &format!("{GOAL}{}", if flag { '\u{1}' } else { '\0' }));
}

/// The pass's text at its end (0x73d5f0): told in full and three
/// characters long at least, posted as it stands; else its lamps, each
/// with its pause ("%c%c%c%c" with +0x53c, 0xb, +0x53d, 0xb), up to the
/// first not lit. Nothing posts where the text is empty. Returns whether
/// the text went out in full (`local_23c`).
pub(super) fn post_text(d: &Duel, a: &Attack) -> bool {
    let text = c_str(&d.text);
    if text.is_empty() {
        return false;
    }
    let full = d.told && text.chars().count() >= SHORTEST;
    let buffer = if full {
        text.to_owned()
    } else {
        d.lamps.iter().take(2).flat_map(|&lamp| [lamp, PAUSE]).collect()
    };
    if !buffer.is_empty() {
        crate::live::post(a.m, shown_at(&a.clock), Post::Pass(buffer));
    }
    full
}

/// The cards of a pass whose text did not go out in full (0x73d68c on):
/// each man shown red (+0x3e4) with his kind (+0x3fa), then each a
/// second yellow sent off (+0x3e0, +0x3ee), told as the attacker's man
/// where the attacker's squad holds him (`FUN_006968c4` on +0x304),
/// else as the defender's, a man of neither not at all
/// ([`crate::sim::card_notice`]).
pub(super) fn notices(d: &Duel, a: &Attack) {
    let Some(records) = a.records else { return };
    let (us, them) = (usize::from(!d.first), usize::from(d.first));
    let reds = d.shown_red.iter().map(|&(id, kind)| (Card::Red, id, kind as i16));
    let told = reds.chain(d.carded_off.iter().map(|&(id, kind)| (Card::YellowRed, id, i16::from(kind))));
    for (card, id, kind) in told {
        let side = if in_squad(a.team, id) {
            us
        } else if in_squad(a.foe, id) {
            them
        } else {
            continue;
        };
        crate::sim::card_notice(a.m, &a.clock, records, card, side, id, kind);
    }
}

/// The penalty's opening on a day told in the live text (`FUN_0073ae43`
/// case 0xd, 0x73c150): "Elfmeter für " (0x1335, [`Words::penalty`]),
/// the attacker's club as the blocks name it (+0x43c, [`club`]) and
/// "..." go before its blocks' lines, told in full or not.
pub(super) fn penalty(d: &mut Duel, a: &Attack) {
    if !a.clock.live_text {
        return;
    }
    let Some(words) = a.data.map(|data| &data.words) else { return };
    let (ours, _) = colours(d, a);
    let line = format!("{}{}{PENALTY_END}", words.penalty, club(words, a.team, ours));
    append(&mut d.text, &line);
}

/// The goal's line the pass kept (+0x155a), posted behind its text.
pub(super) fn post_goal(d: &mut Duel, a: &Attack) {
    if let Some((at, line)) = d.goal_line.take() {
        crate::live::post(a.m, at, line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a day told in the live text a penalty opens with "Elfmeter für "
    /// and the attacker's club as the corners name it, in its colour.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_penalty_opens_with_its_club() {
        use crate::records::Records;
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let union = records.team(14, 84).unwrap();
        let mut m = crate::sim::Match::default();
        let clock = crate::sim::Clock { live_text: true, ..Default::default() };
        let a = Attack { m: &mut m, clock, team: Some(union), foe: None, records: Some(&records), data: Some(&data), texts: None, special: 0 };
        let mut d = Duel { first: true, ..Duel::default() };
        penalty(&mut d, &a);
        let colour = if union.human() != 0 { RED } else { BLUE };
        assert_eq!(d.text, format!("Elfmeter für {}{colour}{}{BLACK}...", club_article(&data.words, union), union.name()));
        let a = Attack { clock: crate::sim::Clock::default(), ..a };
        let mut d = Duel::default();
        penalty(&mut d, &a);
        assert_eq!(d.text, "", "a day not told puts nothing");
    }

    /// The part of the club's phrase before its colour.
    fn club_article(words: &Words, team: &Team) -> String {
        let phrase = &words.club[usize::from(team.article()).min(NO_ARTICLE)];
        phrase.split("%c").next().unwrap_or("").to_owned()
    }

    /// The left's words become placeholders where they stand whole; a
    /// sweep marks a word from the second on once one is marked.
    #[test]
    fn the_left_words_become_placeholders() {
        let words = ["Linksaußen", "links", "linkes", "linken", "linker", "linke", "halblinks"].map(String::from);
        assert_eq!(mark_words("links und linke", &words), "%21 und %25");
        assert_eq!(mark_words("über den linken Flügel", &words), "über den %23 Flügel");
        assert_eq!(mark_words("der Linksaußen flankt", &words), "der %20 flankt");
        assert_eq!(mark_words("linksherum", &words), "linksherum");
        assert_eq!(mark_words("halblinks", &words), "%26");
    }

    /// Placeholders take their values, two digits as one number; an
    /// empty value takes its space along, one past the forty "?".
    #[test]
    fn the_placeholders_fill() {
        let mut values = vec![String::new(); SLOTS];
        values[0] = "\u{4}Müller\u{6}".into();
        values[19] = "rechts".into();
        assert_eq!(fill("%1 läuft %20 vorbei", &values), "\u{4}Müller\u{6} läuft rechts vorbei");
        assert_eq!(fill("%2 und %1", &values), "und \u{4}Müller\u{6}");
        assert_eq!(fill("%45%0 100%", &values), "?%0 100%");
    }

    /// The lamp of the side on the ball lights once a pass and goes
    /// before the text; the goal's mark with the flag nought ends the
    /// text, the next line written over the flag.
    #[test]
    fn the_lamps_and_the_goal_mark() {
        let mut d = Duel { first: false, ..Duel::default() };
        lamp(&mut d);
        append(&mut d.text, "Tor!\n");
        lamp(&mut d);
        d.countered = true;
        lamp(&mut d);
        assert_eq!(d.text, "\u{3}Tor!\n\u{2}");
        assert_eq!(d.lamps, ['\u{3}', '\u{2}']);
        goal_mark(&mut d, [0, 1]);
        assert_eq!(c_str(&d.text), "\u{3}Tor!\n\u{2}}");
        append(&mut d.text, "Jubel");
        assert_eq!(d.text, "\u{3}Tor!\n\u{2}}Jubel");
        let mut d = Duel { first: true, ..Duel::default() };
        goal_mark(&mut d, [1, 0]);
        assert_eq!(d.text, "}\u{1}");
    }
}
