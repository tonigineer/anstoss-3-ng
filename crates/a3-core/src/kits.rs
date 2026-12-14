//! The kit editor behind the season preparation's "Trikots" (dialog 495,
//! `CTrikotsatzEditorDlg`, opened by `CVorbereitung::
//! OnClicked_IDC_SAISONS_EINST_TRIKOTS`): the club's two kits side by
//! side, each a shirt, shorts and socks in one of thirteen colours, the
//! shirt in one of ten patterns with a second colour, the socks ringed in
//! the shorts' colour or not. A click on a part steps its colour on, a
//! right click back; OK writes both kits into the club (+0xe4, +0xe8 of
//! the club object, team +0x114), and only OK.

use crate::records::Team;
use crate::settlement::KITS_AT;

/// The colours run from white (0) to wine red (12) and round again.
pub const LAST_COLOUR: u8 = 12;
/// The patterns of the editor's two option groups (`IDC_SATZ1_A`,
/// `IDC_SATZ2_A`): plain, vertical stripes, hoops, halves, shoulders,
/// a chest ring, sleeves, a centre stripe, checks and a sash.
pub const PATTERNS: u8 = 10;
pub const PLAIN: u8 = 0;
pub const SASH: u8 = 9;

/// The parts a click hits (`DAT_00834d48`, the editor's +0xd60): each
/// kit's shirt, shorts and two socks, left, top, right and bottom in the
/// dialog's client area.
const PARTS: [(i32, i32, i32, i32); 8] = [
    (26, 62, 142, 141),
    (66, 154, 140, 194),
    (88, 252, 110, 280),
    (119, 242, 137, 263),
    (248, 57, 364, 138),
    (290, 149, 358, 200),
    (310, 250, 330, 281),
    (342, 244, 359, 259),
];

/// One kit as the editor holds it (+0x520 … +0x52b, a byte for each kit).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Kit {
    pub shirt: u8,
    pub shorts: u8,
    pub socks: u8,
    pub pattern: u8,
    /// The pattern's colour.
    pub trim: u8,
    /// The socks ringed in the shorts' colour.
    pub ringed: bool,
}

impl Kit {
    /// A kit's four bytes (`FUN_0075c1ea`): shirt and pattern in the first,
    /// the shorts, socks and rings, the pattern's colour.
    pub fn from_bytes(b: [u8; 4]) -> Self {
        Self { shirt: b[0] & 0xf, shorts: b[1], socks: b[2] & 0xf, pattern: b[0] >> 4, trim: b[3], ringed: b[2] >> 4 != 0 }
    }

    /// The bytes OK writes back (`OnClicked_IDC_SAISONS_EINST_TRIKOTS`).
    pub fn bytes(self) -> [u8; 4] {
        [self.shirt | self.pattern << 4, self.shorts, self.socks | u8::from(self.ringed) << 4, self.trim]
    }
}

/// The club's kits as the editor shows them.
pub fn kits(team: &Team) -> [Kit; 2] {
    crate::settlement::kits(team).map(Kit::from_bytes)
}

/// Both kits written into the club.
pub fn write(team: &mut Team, kits: [Kit; 2]) {
    for (k, kit) in kits.iter().enumerate() {
        for (b, byte) in kit.bytes().into_iter().enumerate() {
            team.put::<u8>(KITS_AT + k * 4 + b, byte);
        }
    }
}

/// How a click on a shirt splits between its colour and its pattern's
/// (+0xde8, +0xdec): one colour, left and right, or bands.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Split {
    #[default]
    None,
    Across,
    Bands,
}

fn up(c: u8) -> u8 {
    let c = c.wrapping_add(1);
    if c > LAST_COLOUR { 0 } else { c }
}

fn down(c: u8) -> u8 {
    let c = c.wrapping_sub(1);
    if c > LAST_COLOUR { LAST_COLOUR } else { c }
}

/// The editor: both kits and how their shirts split.
#[derive(Clone, Debug, Default)]
pub struct Editor {
    pub kits: [Kit; 2],
    splits: [Split; 2],
}

impl Editor {
    /// The kits as the club has them, each run once through its pattern
    /// and rings as they stand (`FUN_0075c1ea` calls both groups'
    /// handlers).
    pub fn open(kits: [Kit; 2]) -> Self {
        let mut editor = Self { kits, splits: [Split::None; 2] };
        for k in 0..2 {
            // A pattern past the groups' ten leaves none chosen.
            let pattern = Some(kits[k].pattern).filter(|&p| p < PATTERNS);
            editor.choose(k, pattern, kits[k].ringed);
        }
        editor
    }

    /// A pattern or the rings chosen for kit `k`, the group's choice and
    /// the box's tick as they stand (`OnClicked_IDC_SATZ1_A`,
    /// `OnClicked_IDC_SATZ2_A`, which the boxes' clicks run too); a group
    /// with nothing chosen changes nothing. A patterned shirt's two
    /// colours differ, the plain one's are one; ringed socks differ from
    /// the shorts.
    pub fn choose(&mut self, k: usize, pattern: Option<u8>, ringed: bool) {
        let Some(pattern) = pattern else { return };
        let kit = &mut self.kits[k];
        kit.pattern = pattern;
        self.splits[k] = match pattern {
            2 | 4 | 5 => Split::Bands,
            1 | 3 | 6..=9 => Split::Across,
            _ => Split::None,
        };
        if self.splits[k] == Split::None {
            kit.trim = kit.shirt;
        } else if kit.trim == kit.shirt {
            kit.trim = up(kit.trim);
        }
        kit.ringed = ringed;
        if ringed && kit.socks == kit.shorts {
            kit.socks = up(kit.socks);
        }
    }

    /// A click at a point of the dialog's client area, `back` for the
    /// right button (`OnLButtonDown`, `OnRButtonDown`); whether it hit a
    /// part.
    pub fn click(&mut self, x: i32, y: i32, back: bool) -> bool {
        let Some(part) = PARTS.iter().position(|&(l, t, r, b)| (l..r).contains(&x) && (t..b).contains(&y)) else {
            return false;
        };
        let step = if back { down } else { up };
        match part {
            0 | 4 => self.shirt(part / 4, x, y, back),
            1 | 5 => {
                let k = part / 4;
                let kit = &mut self.kits[k];
                kit.shorts = step(kit.shorts);
                // The right button's second kit asks the first's rings.
                let ringed = if back { self.kits[0].ringed } else { self.kits[k].ringed };
                let kit = &mut self.kits[k];
                if ringed && kit.socks == kit.shorts {
                    kit.shorts = step(kit.shorts);
                }
            }
            _ => {
                let kit = &mut self.kits[part / 4];
                kit.socks = step(kit.socks);
                if kit.ringed && kit.socks == kit.shorts {
                    kit.socks = step(kit.socks);
                }
            }
        }
        true
    }

    /// A shirt's click: its own colour or its pattern's, by where it fell
    /// as its split has it; the shirt's colour skips the other kit's
    /// shirt and its pattern's colour, which skips the shirt's.
    fn shirt(&mut self, k: usize, x: i32, y: i32, back: bool) {
        let step = if back { down } else { up };
        let other = self.kits[1 - k].shirt;
        let kit = &mut self.kits[k];
        let on_trim = match self.splits[k] {
            Split::None => {
                kit.shirt = step(kit.shirt);
                // The right button's second kit holds it against itself,
                // so always steps twice.
                if kit.shirt == other || (back && k == 1) {
                    kit.shirt = step(kit.shirt);
                }
                kit.trim = kit.shirt;
                return;
            }
            // Left of the middle the pattern, for the sash right of it.
            Split::Across => {
                let (middle, sash) = [(0x5a, 0x58), (0x13c, 0x13a)][k];
                if kit.pattern == SASH { x > sash } else { x < middle }
            }
            // The pattern's bands; the right button parts above and below.
            Split::Bands if back => y < [0x6b, 0x66][k],
            Split::Bands => {
                let bands = [[(0x45, 0x57), (0x60, 0x64), (0x79, 0x7b)], [(0x44, 0x4d), (0x5f, 0x65), (0x77, 0x7c)]][k];
                bands.iter().any(|&(top, bottom)| (top..=bottom).contains(&y))
            }
        };
        if on_trim {
            kit.trim = step(kit.trim);
            if kit.trim == kit.shirt {
                kit.trim = step(kit.trim);
            }
            return;
        }
        kit.shirt = step(kit.shirt);
        if self.splits[k] == Split::Across {
            while kit.shirt == other || kit.shirt == kit.trim {
                kit.shirt = step(kit.shirt);
            }
        } else {
            while kit.shirt == other {
                kit.shirt = step(kit.shirt);
            }
            while kit.shirt == kit.trim {
                kit.shirt = step(kit.shirt);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_round_trip() {
        let kit = Kit { shirt: 3, shorts: 0, socks: 11, pattern: 5, trim: 1, ringed: true };
        assert_eq!(kit.bytes(), [0x53, 0, 0x1b, 1]);
        assert_eq!(Kit::from_bytes(kit.bytes()), kit);
    }

    #[test]
    fn clicks_step_the_colours_as_the_original() {
        let plain = |shirt| Kit { shirt, shorts: 0, socks: 0, pattern: PLAIN, trim: shirt, ringed: false };
        let mut e = Editor::open([plain(0), plain(1)]);
        // The first shirt skips the second's colour and takes its trim along.
        assert!(e.click(80, 100, false));
        assert_eq!((e.kits[0].shirt, e.kits[0].trim), (2, 2));
        // Back from white wraps to wine red.
        e.kits[0].shirt = 0;
        e.click(80, 100, true);
        assert_eq!(e.kits[0].shirt, 12);
        // The second shirt's right click steps twice.
        e.click(300, 100, true);
        assert_eq!(e.kits[1].shirt, 12);
        // Outside every part nothing happens.
        assert!(!e.click(200, 20, false));
        // Ringed socks skip the shorts' colour; vertical stripes split
        // the shirt left and right, the trim apart from the shirt.
        e.choose(0, Some(1), true);
        assert_eq!(e.kits[0].socks, 1);
        assert_ne!(e.kits[0].trim, e.kits[0].shirt);
        let trim = e.kits[0].trim;
        e.click(60, 100, false);
        assert_eq!(e.kits[0].trim, up(trim));
        e.click(120, 100, false);
        assert_ne!(e.kits[0].shirt, e.kits[0].trim);
    }
}
