//! A marked match's card in its box (dialog 136, `CKarteImSpiel`), which
//! the match screen opens with the goal boxes on (the message 0xba the
//! card posts, `FUN_0073e712`, `FUN_0073e963`, `FUN_0073ebb6`, into
//! `CMyStartDialog::FUN_004f6699`, a man named). Its statics
//! (`FUN_004f69aa`): the man's name (2431, `FUN_006feb4d`), his main
//! position's name (2436, `FUN_00731272` over the live man's +3), his
//! side's club (2432, `FUN_0063e52f`), the card's name (6486: 0x1405 to
//! 0x1407), the count under the static's own "(%s Karte in dieser
//! Saison)" with the ordinal of which card it is (2433, `FUN_00730af1`;
//! empty where the competition counts none) and the foul's reason
//! (2434, `DAT_008aa040`). A thread closes it after four seconds
//! (`FUN_004f6f4e` waiting +0x9b8 = 4000 ms, then the message 0xc000,
//! `OnUserC000_004f6fd1`).

use a3_core::live::{Card, CardBox};

use super::announcement::ordinal;
use super::finances::printf;
use super::{Args, Cx, Outcome, Reply, Screen, set};
use crate::pointer::Target;
use crate::view::View;

pub(crate) const CARD_BOX: u16 = 136;
/// The statics (`FUN_004f68d7`).
const NAME: u16 = 0x97f;
const CLUB: u16 = 0x980;
const COUNT: u16 = 0x981;
const REASON: u16 = 0x982;
const POSITION: u16 = 0x984;
const CARD: u16 = 0x1956;
/// "Gelbe Karte", "Gelb-Rote Karte", "Rote Karte".
const CARD_NAMES: [u16; 3] = [0x1405, 0x1406, 0x1407];
/// How long it stands (+0x9b8).
const STANDS: f32 = 4.0;

#[derive(Default)]
pub struct CardBoxScreen {
    timer: f32,
}

impl Screen for CardBoxScreen {
    fn ids(&self) -> &[u16] {
        &[CARD_BOX]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        self.timer = 0.0;
        let Args::CardBox(b) = args else { return };
        for (id, text) in texts(cx, &b) {
            set(view, dialog, id, text);
        }
    }

    fn input(&mut self, _: &mut Cx, _: &mut View, _: Target, _: bool) -> Outcome {
        Outcome::Stay
    }

    fn tick(&mut self, _: &mut Cx, _: &mut View, seconds: f32) -> Outcome {
        self.timer += seconds;
        if self.timer >= STANDS { Outcome::Close(Reply::Ok) } else { Outcome::Stay }
    }
}

/// The statics' texts; the count's line formats the static's own text
/// (its +0xd8 reads it back).
pub(crate) fn texts(cx: &Cx, b: &CardBox) -> [(u16, String); 6] {
    let records = cx.state.records.as_ref();
    let game = cx.game;
    let player = records.and_then(|r| r.player(b.man));
    let name = records.and_then(|r| r.known_as(b.man)).unwrap_or_default();
    let pitch = &game.rules.pitch;
    let main = player.map_or(0, |p| p.positions()[0]);
    let position = pitch.position_names.get(usize::from(main)).map_or("", |&id| game.text(id as u16));
    let card = CARD_NAMES[match b.card {
        Card::Yellow => 0,
        Card::YellowRed => 1,
        Card::Red => 2,
    }];
    let template = cx.dialog.controls.iter().find(|c| c.id == Some(COUNT)).map_or("", |c| c.text.as_str());
    let count = b.count.map(|n| printf(template, &[&ordinal(n)])).unwrap_or_default();
    [
        (NAME, name),
        (POSITION, position.to_owned()),
        (CLUB, game.club_name(records, b.club.0, b.club.1)),
        (CARD, game.text(card).to_owned()),
        (COUNT, count),
        (REASON, game.text(b.reason).to_owned()),
    ]
}
