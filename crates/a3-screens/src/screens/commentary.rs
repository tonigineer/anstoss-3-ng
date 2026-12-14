//! The match page's commentary (control 6066 of dialog 478, the page's
//! `CStaticKommentar` at +0x17a8): what the walk posts to a human's match
//! ([`a3_core::live::Post`]), written out as the original writes it —
//! the pass's text in the live text's words as the duel told it, its
//! men in their side's colour.
//!
//! A post is one buffer (`DAT_01bae6ea`) the page cuts into pieces
//! (`FUN_0054331b`): at its end, at each new line, around the lamps'
//! marks (2, 3) and the pauses (0xb), at a "|" that opens a piece in the
//! italic style, at a "}" with its sound. The page writes each piece of
//! text in turn (`CSpiel1::OnUser7E8` with `FUN_00720631`): it starts
//! black in the plain style, `\x07 n` takes the font style `n` (the
//! game's fonts by their number: 3 the caption font, 5 the bold), 4 red,
//! 5 blue, 6 black, 8 green, a new line goes to the next row; its words
//! wrap at 65 characters, and a piece that wrote ends its row. The
//! minute stands on a row of its own in the caption font, green
//! (`FUN_007204b1`), or over the minute before when nothing came since.
//! The rows stand 16 pixels apart, twelve kept above the one written
//! (the commentary's +0x1ce8), the older scrolled off (`FUN_00720a01`).
//!
//! The pieces come one by one ([`Step`]): behind each piece of text the
//! page waits `strlen·(speed + 1)·8 + 30` milliseconds, 2 at the speed
//! 100, behind a pause (0xb, alone or behind a lamp) 400, behind a sound
//! 10; the minute writes at once (the speed 0x65, `FUN_00543802`), and
//! the walk waits until the post's pieces are all out.
//!
//! A text mode (`CSpielTextmodus`, dialog 480, its posts cut alike by
//! `FUN_005706bf`) writes them likewise (its `OnUser7E8`), with the rows
//! kept above the one written its page sets (`FUN_005706a0`), and waits
//! as the page does only while it shows: behind a lamp it waits 400 when
//! a pause follows or it stands hidden, a lone pause it writes as text,
//! and a piece of text hidden it writes without a wait.

use a3_core::live::{Post, Posted};

use super::finances::printf;
use crate::controls::text::Run;
use crate::game::Game;

/// The colours of the codes 4, 5, 6 and 8 (COLORREFs 0xff, 0xff0000, 0,
/// 0xac00).
const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const BLACK: [u8; 3] = [0, 0, 0];
const GREEN: [u8; 3] = [0, 0xac, 0];
/// The styles: the plain at each piece's start, the italic a "|" opens,
/// the minute's caption font.
const PLAIN: u8 = 0;
const ITALIC: u8 = 4;
const CAPTION: u8 = 3;
/// A row's characters before its words wrap (`FUN_00720631`'s 0x41).
const ROW_CHARS: usize = 0x41;
/// The rows kept above the one written, the pieces it keeps at most.
const ROWS: usize = 12;
const MOST: usize = 0x100;
/// "%d. Minute", the goal's "%s Tor" and "Vorlage: %s", the own goal's
/// line (`FUN_0073f237`, `FUN_00738ef9`, `FUN_0073944d`).
const MINUTE: u16 = 0x1139;
const GOAL_COUNT: u16 = 0x13fd;
const ASSIST: u16 = 0x13ff;
const OWN_GOAL: u16 = 0x1211;
/// The suffix of the goal's ordinal (`FUN_00730af1`: "%d%s" with the
/// table at 0x8a8408, the units' from 25 on).
const ORDINALS: [u16; 25] = [
    0x42c, 0x423, 0x424, 0x425, 0x426, 0x427, 0x428, 0x429, 0x42a, 0x42b, 0x5fa, 0x5fb, 0x5fc, 0x5fd, 0x5fe, 0x5ff,
    0x600, 0x601, 0x602, 0x603, 0x604, 0x605, 0x606, 0x607, 0x608,
];
/// The codes of the goal's line: the caption style (`%c%c` with 7, 3).
const STYLE: char = '\u{7}';
const NEW_LINE: char = '\n';
/// The lamps' marks, the pause, the sounds a "}" leaves (9 behind a
/// flag, 10 else).
const LAMPS: [char; 2] = ['\u{2}', '\u{3}'];
const PAUSE: char = '\u{b}';
const SOUNDS: [char; 2] = ['\t', '\n'];
/// The speeds (`DAT_01bae6e8`): the called texts' (`FUN_0073f1a6`), the
/// slowest a text speed gives (`10 - speed`, from nought to ten); the
/// waits behind a pause, a sound, a piece of text at the speed 100, and
/// a piece's per character and speed step and its least
/// (`CSpiel1::OnUser7E8`).
const CALLED_SPEED: u32 = 100;
const SLOWEST: u8 = 10;
const PAUSE_MS: u32 = 400;
const SOUND_MS: u32 = 10;
const CALLED_MS: u32 = 2;
const CHAR_MS: u32 = 8;
const PIECE_MS: u32 = 0x1e;

/// What a piece does when its turn comes.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    /// The minute (`FUN_007204b1`).
    Minute(String),
    /// A piece of text (`FUN_00720631`).
    Text(Vec<char>),
    /// A lone pause: the page only waits, a text mode writes it as text.
    Pause,
    /// A lamp, a sound or nothing: it only waits, if at all.
    Still,
}

/// A step of the page's writing: a piece of a post at the minute the
/// screen shows it, and the milliseconds the page waits behind it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub at: i16,
    pub ms: u32,
    /// A text mode's wait behind it, hidden and shown.
    pub mode_ms: [u32; 2],
    piece: Piece,
}

/// The steps of the posts in order, the duels' at the text speed.
pub fn steps(game: &Game, records: Option<&a3_core::records::Records>, posts: &[Posted]) -> Vec<Step> {
    let speed = u32::from(SLOWEST.saturating_sub(records.map_or(0, a3_core::live::text_speed)));
    let mut steps = Vec::new();
    for p in posts {
        match p.post {
            Post::Minute(minute) => {
                steps.push(Step { at: p.at, ms: 0, mode_ms: [0; 2], piece: Piece::Minute(printf(game.text(MINUTE), &[&minute])) })
            }
            Post::Called(_) => steps.extend(post_steps(&buffer(game, records, &p.post), p.at, CALLED_SPEED)),
            _ => steps.extend(post_steps(&buffer(game, records, &p.post), p.at, speed)),
        }
    }
    steps
}

/// The steps of a post's buffer at the speed (`FUN_00543802`), each
/// piece's wait as `CSpiel1::OnUser7E8` sets it, and as
/// `CSpielTextmodus::OnUser7E8` does hidden and shown.
fn post_steps(buffer: &str, at: i16, speed: u32) -> impl Iterator<Item = Step> {
    let text = move |len: usize| if speed == CALLED_SPEED { CALLED_MS } else { len as u32 * (speed + 1) * CHAR_MS + PIECE_MS };
    pieces(buffer).into_iter().map(move |piece| {
        let (ms, mode_ms, piece) = match piece.first() {
            None => (0, [0, 0], Piece::Still),
            Some(c) if LAMPS.contains(c) => {
                let ms = if piece.get(1) == Some(&PAUSE) { PAUSE_MS } else { 0 };
                (ms, [PAUSE_MS, ms], Piece::Still)
            }
            Some(&PAUSE) => (PAUSE_MS, [0, text(1)], Piece::Pause),
            Some(c) if SOUNDS.contains(c) => (SOUND_MS, [SOUND_MS; 2], Piece::Still),
            Some(_) => (text(piece.len()), [0, text(piece.len())], Piece::Text(piece)),
        };
        Step { at, ms, mode_ms, piece }
    })
}

/// The commentary as written so far.
#[derive(Clone, Debug)]
pub struct Commentary {
    pub runs: Vec<Run>,
    /// The rows kept above the one written (+0x1ce8), and whether it is a
    /// text mode's, which writes a lone pause.
    rows: usize,
    text_mode: bool,
    /// The row written (+0x1ce0 in rows).
    row: usize,
    /// The minute stands last (+0x1cf0).
    minute: bool,
    /// The piece being written: its characters, the row's before it, its
    /// colour and style, whether the row has any.
    text: String,
    on_row: usize,
    ink: [u8; 3],
    font: u8,
    written: bool,
}

impl Default for Commentary {
    fn default() -> Self {
        Self {
            runs: Vec::new(),
            rows: ROWS,
            text_mode: false,
            row: 0,
            minute: false,
            text: String::new(),
            on_row: 0,
            ink: BLACK,
            font: PLAIN,
            written: false,
        }
    }
}

impl Commentary {
    /// The steps shown so far.
    pub fn of<'a>(steps: impl IntoIterator<Item = &'a Step>) -> Self {
        Self::default().with(steps)
    }

    /// The steps a text mode wrote, keeping so many rows above the one
    /// written.
    pub fn in_text_mode<'a>(steps: impl IntoIterator<Item = &'a Step>, rows: usize) -> Self {
        Self { rows, text_mode: true, ..Self::default() }.with(steps)
    }

    fn with<'a>(mut self, steps: impl IntoIterator<Item = &'a Step>) -> Self {
        for step in steps {
            match &step.piece {
                Piece::Minute(text) => self.minute(text),
                Piece::Text(piece) => self.write(piece),
                Piece::Pause if self.text_mode => self.write(&[PAUSE]),
                Piece::Pause | Piece::Still => {}
            }
        }
        self
    }

    /// The piece of text kept so far onto the row (`FUN_007202a1`).
    fn flush(&mut self) {
        if self.text.is_empty() && self.on_row == 0 || self.runs.len() >= MOST {
            return;
        }
        let text = std::mem::take(&mut self.text);
        self.on_row += text.chars().count();
        self.written |= !text.is_empty();
        self.runs.push(Run { row: self.row, text, ink: self.ink, font: self.font });
    }

    /// The next row (`FUN_0072045d`), what was kept of the piece dropped.
    fn next_row(&mut self) {
        self.text.clear();
        self.on_row = 0;
        self.written = false;
        self.row += 1;
    }

    /// The rows past those kept scrolled off.
    fn scroll(&mut self) {
        if self.row <= self.rows {
            return;
        }
        let by = self.row - self.rows;
        self.runs.retain(|r| r.row >= by);
        for r in &mut self.runs {
            r.row -= by;
        }
        self.row -= by;
    }

    /// A piece of text (`FUN_00720631`).
    fn write(&mut self, piece: &[char]) {
        if self.minute {
            self.next_row();
        }
        self.minute = false;
        self.text.clear();
        self.on_row = 0;
        self.written = false;
        self.ink = BLACK;
        self.font = PLAIN;
        // Where the piece kept starts, and its last space, by index.
        let (mut from, mut space) = (0usize, 0usize);
        let mut i = 0usize;
        loop {
            let c = piece.get(i).copied().unwrap_or('\0');
            match c {
                '\0' | ' ' => {
                    if self.on_row + self.text.chars().count() < ROW_CHARS {
                        self.text.push(' ');
                        space = i;
                    } else if space < 1 {
                        self.flush();
                        self.next_row();
                        from = i;
                    } else {
                        let keep = space.saturating_sub(from);
                        self.text = self.text.chars().take(keep).collect();
                        i = space;
                        self.flush();
                        self.next_row();
                        from = i;
                        space = 0;
                    }
                }
                '\u{4}' | '\u{5}' | '\u{6}' | '\u{8}' => {
                    self.flush();
                    space = 0;
                    from = i + usize::from(c == '\u{8}');
                    self.ink = match c {
                        '\u{4}' => RED,
                        '\u{5}' => BLUE,
                        '\u{8}' => GREEN,
                        _ => BLACK,
                    };
                }
                STYLE => {
                    self.flush();
                    space = 0;
                    from = i + 2;
                    self.font = piece.get(i + 1).map_or(PLAIN, |&n| n as u8);
                    i += 1;
                }
                NEW_LINE => {
                    self.flush();
                    space = 0;
                    self.next_row();
                    from = i;
                }
                c => self.text.push(c),
            }
            if piece.get(i).is_none_or(|&c| c == '\0') {
                break;
            }
            i += 1;
        }
        self.flush();
        if self.written {
            self.next_row();
        }
        self.scroll();
    }

    /// The minute, on a row of its own or over the minute before
    /// (`FUN_007204b1`).
    fn minute(&mut self, text: &str) {
        if self.minute && !self.runs.is_empty() {
            if let Some(last) = self.runs.last_mut() {
                last.text = text.to_owned();
            }
            return;
        }
        self.next_row();
        self.ink = GREEN;
        self.font = CAPTION;
        self.text = text.to_owned();
        self.flush();
        self.minute = true;
        self.scroll();
    }
}

/// The buffer a post writes (`DAT_01bae6ea`).
fn buffer(game: &Game, records: Option<&a3_core::records::Records>, post: &Post) -> String {
    let name = |id: u16| records.and_then(|r| r.known_as(id)).unwrap_or_default();
    let style = '\u{3}';
    match *post {
        Post::Called(id) => format!("{STYLE}\u{5}\u{8}{}{STYLE}\u{1}", game.text(id)),
        Post::Minute(minute) => printf(game.text(MINUTE), &[&minute]),
        Post::Goal { score: [home, away], scorer, minute, count, assist } => {
            let mut line = match count {
                Some(n) => {
                    let suffix = ORDINALS.get(usize::from(n)).or(ORDINALS.get(usize::from(n % 10))).copied().unwrap_or(0);
                    let count = printf(game.text(GOAL_COUNT), &[&format!("{n}{}", game.text(suffix))]);
                    format!("{STYLE}{style}{home}:{away} {} ({minute}.,{count})\n", name(scorer))
                }
                None => format!("{STYLE}{style}{home}:{away} {} ({minute}.)\n", name(scorer)),
            };
            if assist != 0 && assist != scorer {
                line.push_str(&printf(game.text(ASSIST), &[&name(assist)]));
                line.push('\n');
            }
            line
        }
        Post::OwnGoal { score: [home, away], man, minute } => {
            let line = printf(game.text(OWN_GOAL), &[&STYLE, &style, &home, &away, &name(man), &minute]);
            format!("{line}\n")
        }
        Post::Pass(ref text) => text.clone(),
        Post::Card { card, man, red, reason } => {
            let colour = if red { '\u{4}' } else { '\u{5}' };
            let man = format!("{colour}{}\u{6}", name(man));
            format!("{}\n", printf(game.text(card.text()), &[&man, &game.text(reason)]))
        }
        Post::Note { text, man, red } => {
            let colour = if red { '\u{4}' } else { '\u{5}' };
            printf(game.text(text), &[&format!("{colour}{}\u{6}", name(man))])
        }
    }
}

/// The pieces of a post (`FUN_0054331b`): cut at each new line, around
/// the lamps' marks (2, 3, a pause behind kept with them) and the pauses
/// (0xb), at a "|" that opens a piece in the italic style, at a "}" whose
/// piece is its sound; an empty piece last.
fn pieces(buffer: &str) -> Vec<Vec<char>> {
    let chars: Vec<char> = buffer.chars().collect();
    let mut pieces = Vec::new();
    let mut piece = Vec::new();
    let mut i = 0;
    loop {
        let c = chars.get(i).copied().unwrap_or('\0');
        i += 1;
        match c {
            '\0' => break,
            '\u{1}' => {}
            c if LAMPS.contains(&c) => {
                pieces.push(std::mem::take(&mut piece));
                let mut lamp = vec![c];
                if chars.get(i) == Some(&PAUSE) {
                    lamp.push(PAUSE);
                    i += 1;
                }
                pieces.push(lamp);
            }
            PAUSE => {
                pieces.push(std::mem::take(&mut piece));
                pieces.push(vec![PAUSE]);
            }
            NEW_LINE => pieces.push(std::mem::take(&mut piece)),
            STYLE => {
                piece.push(c);
                piece.extend(chars.get(i).copied());
                i += 1;
            }
            '|' => {
                if chars.get(i).is_some_and(|&n| (1..0x80).contains(&(n as u32))) {
                    pieces.push(std::mem::take(&mut piece));
                    piece.extend([STYLE, char::from(ITALIC)]);
                    i += 1;
                }
            }
            '}' => {
                pieces.push(std::mem::take(&mut piece));
                pieces.push(vec![SOUNDS[usize::from(chars.get(i) != Some(&'\u{1}'))]]);
                i += 1;
            }
            c => piece.push(c),
        }
    }
    pieces.push(piece);
    pieces.push(Vec::new());
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(c: &Commentary) -> Vec<(usize, &str, [u8; 3], u8)> {
        c.runs.iter().filter(|r| !r.text.trim().is_empty()).map(|r| (r.row, r.text.trim_end(), r.ink, r.font)).collect()
    }

    fn write(c: &mut Commentary, buffer: &str) {
        for step in post_steps(buffer, 0, 5) {
            if let Piece::Text(piece) = step.piece {
                c.write(&piece);
            }
        }
    }

    /// The kick-off bold and green on the first row; the minute green in
    /// the caption font a row below the empty one, over itself while
    /// nothing comes; the goal's line under it, the next minute after an
    /// empty row.
    #[test]
    fn the_commentary_writes_the_minutes_and_lines_in_rows() {
        let mut c = Commentary::default();
        write(&mut c, "\u{7}\u{5}\u{8}Anpfiff 1. Halbzeit!\u{7}\u{1}");
        c.minute("1. Minute");
        c.minute("2. Minute");
        write(&mut c, "\u{7}\u{3}1:0 Foo Bar (2.,1. Tor)\nVorlage: Baz Qux\n");
        c.minute("3. Minute");
        assert_eq!(
            written(&c),
            vec![
                (0, "Anpfiff 1. Halbzeit!", GREEN, 5),
                (2, "2. Minute", GREEN, CAPTION),
                (3, "1:0 Foo Bar (2.,1. Tor)", BLACK, 3),
                (4, "Vorlage: Baz Qux", BLACK, PLAIN),
                (6, "3. Minute", GREEN, CAPTION),
            ]
        );
    }

    /// The pass's text: the lamp breaks the piece off, each man in his
    /// side's colour and black behind him on the line's row, each line on
    /// a row of its own; the goal's "}" breaks a piece off with its flag.
    #[test]
    fn the_commentary_writes_the_pass_in_colour() {
        let mut c = Commentary::default();
        write(&mut c, "\u{2}\u{4}Müller\u{6} flankt.\n\u{5}Kahn\u{6} fängt}\u{1}");
        assert_eq!(
            written(&c),
            vec![(0, "Müller", RED, PLAIN), (0, " flankt.", BLACK, PLAIN), (1, "Kahn", BLUE, PLAIN), (1, " fängt", BLACK, PLAIN)]
        );
    }

    /// Words wrap past 65 characters; past twelve rows the oldest scroll
    /// off.
    #[test]
    fn the_commentary_wraps_and_scrolls() {
        let mut c = Commentary::default();
        let long = "wort ".repeat(20);
        c.write(&long.trim_end().chars().collect::<Vec<_>>());
        assert_eq!(written(&c).len(), 2);
        assert!(c.runs[0].text.trim_end().chars().count() < ROW_CHARS);
        for n in 0..20 {
            c.minute(&format!("{n}. Minute"));
            c.write(&['x']);
        }
        assert_eq!(c.runs.iter().map(|r| r.row).max(), Some(ROWS - 1));
        assert_eq!(written(&c).last().map(|r| r.1), Some("x"));
    }

    /// The pieces' waits: a piece of text `strlen·(speed + 1)·8 + 30`
    /// milliseconds, its colour codes counted, 2 at the speed 100; a lamp
    /// with its pause 400, without none; a pause 400, a sound 10; the
    /// empty piece behind the post none.
    #[test]
    fn the_commentary_waits_behind_each_piece() {
        let waits = |buffer: &str, speed: u32| post_steps(buffer, 7, speed).map(|s| (s.ms, matches!(s.piece, Piece::Text(_)))).collect::<Vec<_>>();
        assert_eq!(
            waits("\u{2}\u{b}\u{4}Müller\u{6} flankt.\nTor!}\u{1}\u{3}", 5),
            vec![(0, false), (400, false), (16 * 6 * 8 + 30, true), (4 * 6 * 8 + 30, true), (10, false), (0, false), (0, false), (0, false), (0, false)]
        );
        assert_eq!(waits("Kahn\u{b}", 0), vec![(4 * 8 + 30, true), (400, false), (0, false), (0, false)]);
        assert_eq!(waits("\u{7}\u{5}\u{8}Anpfiff!\u{7}\u{1}", CALLED_SPEED), vec![(2, true), (0, false)]);
        assert!(post_steps("x", 7, 5).all(|s| s.at == 7));
    }
}
