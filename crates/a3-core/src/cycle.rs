//! The game cycle: the game as a sequential program, on a thread of its
//! own, that asks for a screen whenever it needs the player and waits for
//! the reply — as the game's logic thread asks its main thread for dialogs.
//! What comes next is plain control flow here: the start menu, a new game,
//! the job offers, and the weeks of the season up to its first match.
//!
//! The screens share the [`GameState`] with the cycle; while it waits for a
//! reply, the open screen may read and change the state.

use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use a3_files::an3::Save;
use tracing::{info, warn};

use crate::data::Data;
use crate::load;
use crate::medical;
use crate::national;
use crate::newgame::{self, Mode, Setup};
use crate::random::Random;
use crate::records::Records;
use crate::season::Season;
use crate::state::GameState;
use crate::youth;

/// The dialogs the cycle asks for, by their ids in the dialog file; the
/// week screen under ids of its own for none to four club panels.
pub mod dialogs {
    pub const START: u16 = 9;
    pub const LOAD: u16 = 424;
    pub const HIGH_SCORES: u16 = 95;
    pub const NET_NAME: u16 = 474;
    pub const NET_DETAILS: u16 = 473;
    pub const NET_GAMES: u16 = 416;
    /// The game slots of a network game and the player to take one over
    /// (`CDiLoadSelect`, step 0x27 of `CMyStartDialog::FUN_006aad98`, sent
    /// by the network engine's `FUN_006c112f`).
    pub const LOAD_SELECT: u16 = 425;
    /// The teammates to look for in a network game
    /// (`CMitspielerAussuchen`, step 0x24): the start dialog's switch has
    /// the step, but nothing in the program ever sends it.
    pub const TEAMMATES: u16 = 382;
    /// The quick start with its own name, birthday, league and club
    /// (`CDiQuickstart`, step 0x2f): its constructor is called only from
    /// the start dialog's switch `FUN_006aad98`, and nothing ever posts
    /// that step, so no road leads here.
    pub const QUICKSTART: u16 = 515;
    pub const COUNTRIES: u16 = 140;
    pub const PLAYERS: u16 = 209;
    pub const NAMES: u16 = 212;
    pub const CLUB: u16 = 304;
    pub const NATIONAL_TEAM: u16 = 352;
    pub const NATIONAL_MENU: u16 = 355;
    /// The coach putting together his national squad
    /// (`CNationalkaderZusammenstellen`).
    pub const NATIONAL_SQUAD: u16 = 357;
    /// The coach looking for a foreign player to talk into changing his
    /// nation (`CNationalSpielerSuchen`).
    pub const NATIONAL_SEARCH: u16 = 351;
    /// The overview of his naturalization talks (`CEinbuergerungsgespraeche`).
    pub const NATIONAL_TALKS: u16 = 471;
    /// The coach arranging his team's friendlies in the international
    /// windows (`CNationalFreundschaftsspiel`).
    pub const NATIONAL_FRIENDLY: u16 = 354;
    /// The successes of every nation's teams at the big tournaments
    /// (`CInfoNationalteam`).
    pub const NATIONAL_INFO: u16 = 472;
    pub const ABILITIES: u16 = 374;
    pub const BIRTHDAY: u16 = 491;
    pub const SETTINGS: u16 = 256;
    pub const OFFERS: u16 = 99;
    pub const TALKS: u16 = 103;
    pub const FAILED: u16 = 102;
    pub const SIGNED: u16 = 104;
    /// The manager's face to choose, opened by a click on his portrait in
    /// the offers (`CJobsucheAngebot::OnClicked_IDC_TRAINER_004d38ab`).
    pub const MANAGER_PORTRAIT: u16 = 507;
    pub const NOTICE: u16 = 380;
    /// A Turnier's draw and its results, for a human taking part.
    pub const TOURNAMENT_DRAW: u16 = 298;
    pub const TOURNAMENT_RESULT: u16 = 299;
    /// A hall's results, for a human taking part.
    pub const HALL_RESULT: u16 = 94;
    /// The betting shop's report of the matchday just paid
    /// (`CWettauswertung`); it comes up for every human the settlement
    /// left a section marked for (`FUN_0077f1b8` kind 1).
    pub const BET_REPORT: u16 = 409;
    /// The year's election at a club's board (`CDiVorstandswahl`).  The
    /// week's election (`FUN_00779571`, `FUN_00779a35`) ends with this
    /// dialog, which animates the counts (`FUN_007793ee`'s curves, the
    /// event 0x123 the election posts).
    pub const BOARD_ELECTION: u16 = 438;
    /// The talk with the club's president over his board's crisis
    /// (`CDiPraesidentenGespraech`); a turn opens it while the crisis
    /// still waits to be talked out (`CMyStartDialog::FUN_006d36bd`).
    pub const PRESIDENT_TALK: u16 = 440;
    pub const QUESTION: u16 = 384;
    pub const WAIT: u16 = 381;
    pub const OFFICE: u16 = 483;
    /// The national manager's office.  Its objects keep the club office's
    /// ids at other places and drop squad, money, trainings, nation and
    /// honours.  SEASON.md: it is the national coach's office under the
    /// same start-view bits as 483 and 504, as 502 is its text menu; the
    /// club office's nation object 6315 (code 1600) answers only for
    /// national coaches.
    pub const NATIONAL_OFFICE: u16 = 484;
    /// The grand office of the grandest clubs.
    pub const GRAND_OFFICE: u16 = 504;
    /// The manager's page of notes (`CDiNotizen`); a turn opens it over
    /// its screen when the manager left a note on his page.
    pub const NOTEPAD: u16 = 397;
    /// The marketing man's offer of a new kind of fan article
    /// (`CFanartikelMarketing`); a turn opens it while the week's
    /// proposal stands in the club's merchandise range.
    pub const MERCH_OFFER: u16 = 371;
    /// The scarves the club may have produced (`CFanartikelSchalsKaufen`);
    /// a turn opens it on the season's 84th half week, at the week's
    /// first turn.
    pub const SCARVES: u16 = 373;
    /// The doctor ending a grown-old human's game (`CArztBeendetSpiel`);
    /// the season's end opens it for every career manager grown past his
    /// age (`FUN_006fceff`'s event 0xb2), before the new season begins.
    pub const DOCTOR: u16 = 20;
    /// The ask what becomes of a game whose fixed length has run out
    /// (`CUnendlicherSpielmodus`); the season's end opens it for every
    /// human whose seasons are through (`FUN_006fd099`'s event 0xb1).
    pub const GAME_OVER: u16 = 303;
    /// The same ask of a career, opened over the doctor's OK
    /// (`CSpielendeKarriere`).
    pub const CAREER_OVER: u16 = 342;
    /// A new signing's shirt number (`CRueckennummerNeuerSpieler`); a
    /// club manager's turn opens it for each man of his squad without
    /// one.
    pub const NEW_SHIRT: u16 = 168;
    /// The shirt numbers given out by hand (`CRueckennummernZuweisen`),
    /// from the season's preparation.
    pub const SHIRT_NUMBERS: u16 = 170;
    /// The kit editor (`CTrikotsatzEditorDlg`), from the season's
    /// preparation.
    pub const KIT_EDITOR: u16 = 495;
    /// The next match's announcements, a league match's
    /// (`CSpielankuendigungLiga`) and any other's (`CSpielAnkuendigung`),
    /// which a turn opens first when the match is within a week and the
    /// game's options ask for it.
    pub const LEAGUE_ANNOUNCEMENT: u16 = 358;
    pub const MATCH_ANNOUNCEMENT: u16 = 201;
    /// The text menu of a manager who chose it.  Dialog 502, the national
    /// team's smaller variant, is not built yet.
    pub const TEXT_MENU: u16 = 501;
    pub const LINEUP: u16 = 147;
    /// The line-up as a list, for a manager who switched to it.
    pub const LINEUP_LIST: u16 = 429;
    pub const DRESSING_ROOM: u16 = 302;
    /// "Spielstand speichern" of the dressing room's game options
    /// (`CDiSave`), asking over its own question (`CAlertOkAbbruch`)
    /// before it takes a name that is saved already.
    pub const SAVE: u16 = 489;
    /// The comparison with the next opponent, man for man, the bar's
    /// second symbol.
    pub const COMPARISON: u16 = 78;
    /// The club's tactics, the bar's third symbol.
    pub const TACTICS: u16 = 271;
    /// The week's training, the bar's fifth symbol: as text, or as
    /// pictures for a manager who switched to them; the popup of its
    /// units.
    pub const SHORT_TRAINING: u16 = 346;
    /// The season's training weeks and the camp, the bar's fourth symbol;
    /// each player's own training, its sixth.
    pub const LONG_TRAINING: u16 = 345;
    pub const INDIVIDUAL_TRAINING: u16 = 347;
    /// The abilities gained and lost over the week (`CFaehigkeitenWoche`),
    /// which the turns show for a human club whose book of the week has
    /// entries.
    pub const WEEK_ABILITIES: u16 = 364;
    /// The ability a player is to work on, chosen from those he lacks.
    pub const ABILITY_CHOICE: u16 = 365;
    /// The year calendar, the bar's seventh symbol; the week planner, its
    /// eighth.
    pub const YEAR_CALENDAR: u16 = 348;
    pub const WEEK_PLANNER: u16 = 413;
    /// The balance sheet, the bar's ninth symbol; the finances, its tenth.
    pub const BALANCE: u16 = 349;
    pub const FINANCES: u16 = 417;
    /// The stadium, the bar's twelfth symbol.
    pub const STADIUM: u16 = 464;
    pub const EXPANSION: u16 = 463;
    pub const GROUNDS: u16 = 466;
    /// The squad and the transfer market, the bar's eleventh symbol, and
    /// its current squad.
    pub const SQUAD_MENU: u16 = 218;
    /// The telephone ("Kontakte", bar symbol 12).
    pub const CONTACTS: u16 = 404;
    /// The board ("Vereinsführung", bar symbol 13).
    pub const BOARD: u16 = 439;
    /// The club's trophy hall, from the board.
    pub const TROPHY_HALL: u16 = 370;
    /// The statistics archive ("Statistiken", bar symbol 14).
    pub const STATISTICS: u16 = 18;
    /// The manager's own page ("Persönliche Erfolge", bar symbol 16).
    pub const HONOURS: u16 = 175;
    pub const CURRENT_SQUAD: u16 = 216;
    pub const MARKET_VALUES: u16 = 217;
    pub const NEXT_SQUAD: u16 = 219;
    pub const LOANED_OUT: u16 = 300;
    /// The squad's friendships and enmities, from the current squad.
    pub const RELATIONS: u16 = 500;
    /// The semi-automatic contract extension, and its question whether
    /// to draw an option.
    pub const EXTENSIONS: u16 = 92;
    pub const DRAW_OPTION: u16 = 305;
    /// "Kein Termin mehr frei": a player with no free appointment this week.
    pub const NO_DATE: u16 = 262;
    /// A player under contract asked onto the transfer list: what he
    /// wants for it.
    pub const LISTING_DEMAND: u16 = 205;
    /// A player's loan conditions, to put him on the list for a loan.
    pub const LOAN_CONDITIONS: u16 = 292;
    /// Other clubs' youths to poach, and the pre-contract offered.
    pub const YOUTH_POACHING: u16 = 107;
    pub const PRE_CONTRACT: u16 = 325;
    /// The club's youth and its amateurs, and a trial with the
    /// professionals offered to one of them.
    pub const YOUTH_TEAM: u16 = 428;
    /// Any club's squad to look through.
    pub const CLUB_SEARCH: u16 = 306;
    /// NORACSA's search, and what it found.
    pub const NORACSA_SEARCH: u16 = 154;
    pub const NORACSA_FOUND: u16 = 155;
    /// NORACSA's request for a player, kept for a week.
    pub const NORACSA_REQUEST: u16 = 156;
    /// What the request found, shown at the next week's turn.
    pub const NORACSA_SUCCESS: u16 = 157;
    pub const AMATEUR_PLAYERS: u16 = 427;
    pub const TRIAL: u16 = 11;
    /// The transfer market's list, the world's best players.
    pub const TRANSFER_LIST: u16 = 287;
    pub const WORLDS_BEST: u16 = 462;
    /// The week's appointments, the watch list and a watched player's
    /// choices.
    pub const APPOINTMENTS: u16 = 25;
    pub const WATCH_LIST: u16 = 27;
    pub const WATCHED_PLAYER: u16 = 28;
    /// Which human clubs join a talk from the week-start form of 25
    /// (`CAnVerhandlungenTeilnehmen`).
    pub const JOIN_TALKS: u16 = 376;
    /// The balance sheet's deposits, its loans, a loan paid back, the
    /// bank's refusal.
    pub const INVESTMENTS: u16 = 16;
    pub const LOANS: u16 = 335;
    pub const REPAYMENT: u16 = 138;
    pub const NO_CREDIT: u16 = 24;
    /// The alert of a human club out of a talk on its day: "ANSTOSS 3 -
    /// Achtung %s!" over the bank's refusal or the full squad.
    pub const ALERT_FOR: u16 = 2917;
    pub const BANK_NO_CREDIT: u16 = 2918;
    pub const SQUAD_FULL: u16 = 2919;
    pub const TRAINING_PICTURES: u16 = 513;
    pub const UNIT_CHOICE: u16 = 362;
    /// "Sind Sie sicher?" before the training strip writes, reads or
    /// restores its weeks and its plan; and the file select it opens.
    pub const SAFE_SAVE: u16 = 241;
    pub const SAFE_LOAD: u16 = 242;
    pub const SAFE_ORIGINAL: u16 = 243;
    pub const PLAN_FILES: u16 = 506;
    pub const WEEKS: [u16; 5] = [1000, 1001, 1002, 1003, 1004];
    /// A talk with a player, on the day it was booked for.
    pub const TALK: u16 = 461;
    pub const VISIT: u16 = 210;
    /// A poaching talk with another club's player on its day,
    /// `CVerhandlungAbwerbeversuch` (`IDD_VERTRAGSVERLAENGERUNG_SPIELER_STANDARD`).
    pub const POACHING_TALK: u16 = 319;
    /// A transfer's fee talked over with its human seller,
    /// `CVerhandlungUeberAbloese` (`IDD_VERHANDLUNG_UEBER_ABLOESE`).
    pub const FEE_TALK: u16 = 308;
    /// A human bidder's turn in a loan talk, `CSpielerVertragLeihe`
    /// ("Vertragsverhandlung", resource 0xce).
    pub const LOAN_CONTRACT: u16 = 206;
    /// The clubs still interested in a talk's player, splashed over its
    /// dialog as it opens (`CVerhandlungListeTeilnehmer`,
    /// `IDD_VERHANDLUNG_LISTE_TEILNEHMER`).
    pub const TALK_BIDDERS: u16 = 307;
    /// A club that bid past its own limit and left a talk, splashed over
    /// its dialog (`CVerhandlungVereinSteigtAus`,
    /// `IDD_VERHANDLUNG_VEREIN_STEIGT_AUS`).
    pub const TALK_DROPPED: u16 = 309;
    /// A club's improved offer in a talk, splashed over its dialog
    /// (`CVerhandlungVereinVerbessertesAngebot`,
    /// `IDD_VERHANDLUNG_VEREIN_VERBESSERTES_ANGEBOT`).
    pub const TALK_IMPROVED: u16 = 310;
    /// The year calendar's open day, `IDD_TAG_DER_OFFENEN_TUER`.
    pub const OPEN_DAY: u16 = 270;
    /// The tables after the matchday, `CTabelleNachDemSpiel`
    /// (`IDD_TABELLE_NACH_DEM_SPIEL`).
    pub const TABLES_AFTER: u16 = 269;
    /// The interview after the match, `CInterviewDialog`
    /// (`IDD_INTERVIEW`).
    pub const INTERVIEW: u16 = 383;
    /// The trainer's interview on his club's league match, the
    /// original's `SUKINTERVIEW` ("ANSTOSS3 - Trainerinterview"); the
    /// message pump's 0x125 carries it as `CMyStartDialog`
    /// (`FUN_0058373f`), posted at the settlement (`FUN_0072853d`).
    pub const SUKINTERVIEW: u16 = 444;
    /// The trainer's and manager's further training, the day-210 exam,
    /// `CFortbildungTrainerManager` (`IDD_FORTBILDUNG_TRAINER_UND_MANAGER`).
    pub const EXAM: u16 = 65;
    /// The match report after the match, `CSpielberichtStandard`
    /// (`IDD_SPIELBERICHT_STANDARD`).
    pub const MATCH_REPORT: u16 = 332;
    /// The line-ups behind the match report's button,
    /// `CSpielberichtAufstellung` (`IDD_SPIELBERICHT_AUFSTELLUNGEN`).
    pub const MATCH_LINEUPS: u16 = 202;
    /// The last information before the match, `CInfoseiteHaupt`
    /// (`IDD_INFOSEITE_HAUPT`), with a page `CInfoseiteSpiel` a match.
    pub const PREMATCH: u16 = 96;
    /// The match screen, `CSpielBildschirm` ([`crate::live`]).
    pub const MATCH_SCREEN: u16 = 203;
    /// Half time of a human club's match, `CHalbzeitpause`
    /// (`IDD_HALBZEIT`), and the talk behind it, `CHalbzeitAnsprache`
    /// (`IDD_HALBZEIT_ANSPRACHE`).
    pub const HALFTIME: u16 = 93;
    pub const HALFTIME_TALK: u16 = 499;
    /// The break's tactics, `CHalbzeitTaktik` (`IDD_HALBZEIT_TAKTIK`).
    pub const HALFTIME_TACTICS: u16 = 498;
    /// The team meeting before a human club's match,
    /// `CMannschaftsbesprechung` (`IDD_MANNSCHAFTSBESPRECHUNG`, event
    /// 0xc5).
    pub const TEAM_MEETING: u16 = 390;
    /// The doping control after the match, `CDopingAusgabe`
    /// (`IDD_DOPING_AUSGABE`).
    pub const DOPING_CONTROL: u16 = 41;
    /// The careers the season's end closes, `CMitTraenen`
    /// (`IDD_MIT_TRAENEN`, event 0xcd).
    pub const FAREWELLS: u16 = 152;
    /// The players' development, a page each human club, `CAufwertung`
    /// (`IDD_AUFWERTUNG`, event 0xca).
    pub const DEVELOPMENT: u16 = 22;
    /// The European ranking the season's end rolled on,
    /// `CUefa5Jahreswertung` (`IDD_UEFA`, event 0xcf).
    pub const EUROPEAN_RANKING: u16 = 301;
    /// The cup results after the matchday, `CPokalNachSpieltag`
    /// (`IDD_POKAL_NACH_DEM_SPIEL`).
    pub const CUP_RESULTS: u16 = 161;
    /// The draw's window the cup results' draw page opens over a national
    /// cup's round, `CDiAuslosung` (`IDD_RENDERMODAL`).
    pub const CUP_DRAW: u16 = 338;
    /// The next round's prize money a human's club sets for its cup,
    /// `CKalkPokalpreiseFestlegen`
    /// (`IDD_KALKULATION_POKALPREISE_FESTLEGEN`), opened behind the cup
    /// results while the club's set prizes are still empty.
    pub const CUP_PRIZES: u16 = 120;
    /// The prize won for a cup whose later rounds the club no longer
    /// plays, `CKalkSiegpraemie`
    /// (`IDD_KALKULATION_POKALPREISE_FESTLEGEN1`), opened behind the cup
    /// results where its set prizes stand.
    pub const CUP_BONUS: u16 = 341;
    /// How the national cup's two finalists reached its final, opened by
    /// the final's day over the laid row, `CWegInsFinale`
    /// (`IDD_WEG_INS_FINALE`, `FUN_006e37b4`).
    pub const ROAD_TO_FINAL: u16 = 408;
    /// The association's court on its planner day, `CGerichtDialog`
    /// (`IDD_GERICHT`).
    pub const COURT: u16 = 89;
    /// The question over a fine the day's news asks its manager,
    /// `CEreignisFrage` (event 0xfd posted and waited for,
    /// `FUN_00650669`); the camp group's choice shares this window
    /// (dialog 50).
    pub const EVENT_QUESTION: u16 = 50;
    /// A loan's end at the options' half week (messages 0x101 to 0x104,
    /// [`crate::deals::LoanEnd`]): the option taken up
    /// (`IDD_LEIHE_KAUF`), let go (`IDD_LEIHE_KEIN_KAUF`), put to a human
    /// borrower (`IDD_LEIHVERTRAG_AUSGELAUFEN`), a loan without one run
    /// out (`IDD_LEIHVERTRAG_OHNE_OPTION_AUSGELAUFEN`).
    pub const LOAN_BOUGHT: u16 = 141;
    pub const LOAN_NOT_BOUGHT: u16 = 142;
    pub const LOAN_ASKED: u16 = 145;
    pub const LOAN_OVER: u16 = 146;
    /// A human club's man taken off the list as it closes for loans
    /// (`IDD_TRANSFERLISTE_KEIN_INTERESSENT_FUER_LEIHE`, event 0xa4,
    /// [`crate::transfer_week::LoanWithdrawn`]).
    pub const LOAN_WITHDRAWN: u16 = 288;
    /// The men struck from the transfer list since the day's start
    /// (`IDD_VON_TRANSFERLISTE_GESTRICHEN`, event 0x84,
    /// [`crate::transfer_week::Struck`]).
    pub const STRUCK: u16 = 321;
    /// The jobs at risk the week's look and sackings found, and the
    /// ticker of jobs beside them (`IDD_GEFAEHRDETE_JOBS`, event 0xaf,
    /// [`crate::jobs_at_risk`]).
    pub const JOBS_AT_RISK: u16 = 77;
    /// The day's paper (`CZeitung`), posted by the day's headline dump
    /// (`FUN_0078a0f5`'s `FUN_006505fb(0x100, 1, 1)`) and opened by the
    /// start dialog's `0x100` (`FUN_005d83ef`).
    pub const NEWSPAPER: u16 = 331;
    /// A player-manager past 43 hanging up his boots (`CSpielertrainer45Jahre`,
    /// `IDD_SPIELERTRAINER_45_JAHRE`, event 0xb3,
    /// [`crate::player_coach::retire`]).
    pub const PLAYER_COACH_45: u16 = 221;
    /// The points the week's judging left a man on his abilities
    /// (`CEigenschaftenSteig`, `IDD_EIGENSCHAFTEN_STEIG`, event 0x106,
    /// [`crate::skills_raised`]).
    pub const SKILLS_RAISED: u16 = 375;
    /// A moved human club's main sponsor contract the new season's clubs'
    /// walk dissolved ([`crate::settlement::SponsorEnded`], message 0x10c,
    /// `IDD_AUFLOESUNG_SPONSORENVERTRAG`).
    pub const SPONSOR_CONTRACT_END: u16 = 21;
    /// A man's dismissal its departure notice told him (`CEntlassung`,
    /// `IDD_ENTLASSUNG`, message 0x108, [`crate::goodbye`]): his club's
    /// press conference over letting him go, in
    /// the tone his notice and its standing pick.
    pub const DISMISSAL: u16 = 49;
    /// The severance a dismissed human's club offers him instead of his
    /// running salary (`CAbfindungDialog`, `IDD_ABFINDUNG`, asked right
    /// after [`DISMISSAL`] when his notice carries a severance): the row
    /// chosen pays it or leaves him on his pay
    /// ([`crate::staff_sackings::take_severance`],
    /// [`crate::staff_sackings::keep_salary`]).
    pub const SEVERANCE: u16 = 1;
    /// A fee talk broken off, put to its human seller as a raise of the
    /// man's salary to keep him (`CAbloeseverhandlungGescheitert`,
    /// `IDD_ABLOESEVERHANDLUNG_GESCHEITERT`, message 0xa7): the bidder's
    /// terms beside his club's own, which he edits and sends back
    /// ([`crate::transfers::accept_raise`]; a computer seller is raised
    /// without a word, [`crate::fee_talk::computer_raise`]).
    pub const SALARY_RAISE: u16 = 4;
    /// A purchase talk's end told (messages 0x11c, 0x11b, 0x112,
    /// [`crate::transfers::MoveNotice`]): the man goes for his release fee
    /// at the season's end (`IDD_SPIELERWECHSEL_FIXE_ABLOESE_SAISONENDE`)
    /// or at once (`IDD_SPIELERWECHSEL_FIXE_ABLOESE_SOFORT`), or stays on
    /// his club's new terms (`IDD_SPIELERWECHSEL_VERBESSERTE_BEZUEGE`).
    pub const FIXED_FEE_SEASON_END: u16 = 230;
    pub const FIXED_FEE_AT_ONCE: u16 = 231;
    pub const STAYS: u16 = 237;
    /// The season's new goal at the turn
    /// (`IDD_VERTRAGSKONDITIONEN_SAISONWECHSEL`, `FUN_005bebe0`'s 0x17b).
    pub const SEASON_GOAL: u16 = 379;
    /// A nation's offer of its team at an even year's turn
    /// (`IDD_NATIONALTRAINER_WERDEN`, `CNationaltrainerWerden`, event
    /// 0xc2).
    pub const NATIONAL_OFFER: u16 = 356;
    /// The new contract terms after a promotion or relegation
    /// (`IDD_VERTRAGSKONDITIONEN_LIGAWECHSEL`, `FUN_005be00a`'s 0x13a).
    pub const NEW_TERMS: u16 = 314;
    /// The season start's negotiations the manager leads himself
    /// (`IDD_SAISONSTART_VERHANDLUNGEN`, `CSaisonstartVerhandlungen`).
    pub const SEASON_START_TALKS: u16 = 422;
    /// The European television's talks a manager leads himself
    /// (`IDD_VERHANDLUNGEN_UEFA_CUP`, `CDiVerhandlungenUefa`).
    pub const EURO_TV_TALKS: u16 = 475;
    /// The season's preparation (`CVorbereitung`).
    pub const SEASON_PREPARATION: u16 = 419;
    /// The season plan's summary behind the preparation's OK
    /// (`CSaisonvorbereitungAuswirkungen`).
    pub const SEASON_SUMMARY: u16 = 421;
    /// The overviews of the season's start (`CSaisonstartAuslosungen`).
    pub const SEASON_OVERVIEWS: u16 = 420;
    /// The European cups' entrants and the promoted and relegated clubs
    /// (`IDD_EUROPAPOKALTEILNEHMER`, `CEuropapokalteilnehmer`).
    pub const EURO_PARTICIPANTS: u16 = 55;
}

/// The option at `DAT_00b5d19a` that leaves the first season's
/// preparation and overviews to the computer.
const QUICK_START_OPTION: usize = 0xb5d19a;

use self::dialogs::*;

/// The start menu's entries, in order.
/// The season tickets sell and the boards are let while the half weeks
/// since the season's start stand below this (`DAT_00b5cbd2 < 0xc`).
const PRESEASON_HALF_WEEKS: u16 = 12;
/// The half week the season ends at (`FUN_006da3a9`'s state 4: from
/// `DAT_00b5cbd2 == 0x62` on, day 343, state 5 follows the tick), unless a
/// tournament closes the year.
const SEASON_END_HALF_WEEK: i32 = 0x62;
/// The half week the season ends at in a year a tournament closes
/// (`FUN_0067bbc7`: the start year odd): its weeks run in states 10 to
/// 0xe, the last's tick to `0x68` (day 364) giving way to state 5.
const TOURNAMENT_END_HALF_WEEK: i32 = 0x68;

/// Whether the season's end is due as the season's day begins: the half
/// weeks since its start (`DAT_00b5cbd2`) as the original ticks them on
/// every day the week turns whole or half, here reckoned from the day — a
/// game saved in the tournament's last half week holds the count before
/// that day's tick (SeasonEnd364: 103 on day 364).
fn season_end_due(season: &Season) -> bool {
    !season.statement && season_ends_on(season.day, season.year)
}

/// Whether a season started in `year` has reached its end by `day`.
fn season_ends_on(day: usize, year: i32) -> bool {
    let day = day as i32;
    let half_weeks = day / WEEK_DAYS as i32 * 2 + i32::from(day % WEEK_DAYS as i32 >= 4);
    let end = if year % 2 == 1 { TOURNAMENT_END_HALF_WEEK } else { SEASON_END_HALF_WEEK };
    half_weeks >= end
}
/// Whether the week beginning now is one of a closing tournament's
/// (`FUN_006da3a9`'s states 10 to 0xe): in a year a tournament closes
/// (`FUN_0067bbc7`, the start year odd) the tick to 0x62 leads there
/// instead of to state 1, so the week start's block (`FUN_00751194`,
/// `FUN_00751d76`, `FUN_00751180`, `FUN_007553a0`, the squads called by
/// `FUN_006bd31f`) and the clubs' market week of state 2 (`FUN_0062a325`
/// on the sixth day, `FUN_0042958d`, `FUN_0064e25b`, the betting shop's
/// offer `FUN_0078046d`, `FUN_00405c5e`, `FUN_0077d47c`) do not run; state
/// 0xb takes the week's block without them.
fn tournament_week(records: &crate::records::Records) -> bool {
    records.globals.start_year() % 2 == 1 && i32::from(records.globals.half_weeks()) >= SEASON_END_HALF_WEEK
}
const NEW_GAME: usize = 0;
const LOAD_GAME: usize = 1;
const HOST_NEW: usize = 2;
const HOST_SAVED: usize = 3;
const JOIN: usize = 4;
const SCORES: usize = 5;
/// "Niemand hat Sie mehr im Angebot": every offer is gone.
const NO_ONE_LEFT: u16 = 5053;
/// "Sie haben für das anstehende Länderspiel nicht genügend Spieler in
/// ihrem Nationalkader!": the week hub's alert when its coach's squad is
/// too small for his team's match this week.
const NOT_ENOUGH_PLAYERS: u16 = 4966;
/// Clubs from this class on have the grand office.
const GRAND_CLASS: i64 = 5;
/// The manager's choice of the office over the menu bar.
const OFFICE_MENU: u8 = 1;
/// The manager's choice of the text menu over the menu bar.
const TEXT_MENU_CHOICE: u8 = 2;
const WEEK_DAYS: usize = 7;
/// Whether the game shows the tournaments' screens (`DAT_00b5d14f`).
const TOURNAMENT_SCREENS: usize = 0xb5d14f;
/// The game's switch for the Spielbericht after the match (byte 0x07 of
/// the switches at `0xb5d13c`, `DAT_00b5d143`), on at 1.
const REPORT_SWITCH: usize = 0x07;
/// From this day of the season the report follows every match; before it
/// only with the preparation normal (5) or "nur Pflichtspiele" (12)
/// (`FUN_006ef262`, `DAT_00b5d152`).
const REPORTS_FROM: usize = 42;
const FULL_PREPARATIONS: [u8; 2] = [5, 12];

/// Whether the day's match reports open their dialog (`FUN_006ef262`
/// posting event 0xce, `FUN_00551818` opening it).
fn reports_shown(records: &Records, day: usize) -> bool {
    (day >= REPORTS_FROM || FULL_PREPARATIONS.contains(&records.globals.preparation()))
        && records.globals.game_options()[REPORT_SWITCH] == 1
}
/// The game option "Spielankündigung vor jedem Spiel" (its byte among the
/// switches at `0xb5d13c`), on; how many days ahead it announces a match.
const ANNOUNCE_OPTION: usize = 2;
const ON: u8 = 1;
const ANNOUNCE_AHEAD: i16 = 7;
/// The game options' switch to keep the rolling autosaves and the weeks
/// between them — bytes 0x0f and 0x1f of the switches at `0xb5d13c`, on
/// and every week since `FUN_006c6290`. The dressing room's spinner 6348
/// sets the weeks; zero saves every week.
const AUTOSAVE: usize = 0x0f;
const AUTOSAVE_WEEKS: usize = 0x1f;
/// The kind of a league match (club +0xb4c).
const LEAGUE_MATCH: u8 = 2;
/// A talk booked in the week planner, and the talk itself.
const TALK: u8 = 0x19;
const TALK_DIALOG: u16 = dialogs::TALK;
/// An event entry of the year calendars, and the open day's number in it.
const CALENDAR_EVENT: u8 = 8;
const OPEN_DAY_EVENT: u16 = 6;
/// A sick visit booked in the week planner; what the week calls each.
const VISIT: u8 = 0x0b;
const TALK_TEXT: u16 = 4230;
const VISIT_TEXT: u16 = 2221;
/// The professional-contract talks "Profivertrag geben" books, for the
/// youth and the amateurs; on their day the week calls them a negotiation
/// (`FUN_0076cb3e`, text 5048 via `FUN_0064f456`).
const CONTRACT_TALKS: [u8; 2] = [youth::YOUTH_CONTRACT_TALK, youth::AMATEUR_CONTRACT_TALK];
const CONTRACT_TALK_TEXT: u16 = 5048;
/// The visit tells how he took it with the preparation at "normal", or
/// from this day of the season on.
const NORMAL_PREPARATION: u8 = 5;
/// Past this day the struck men are shown whatever the preparation
/// (`FUN_006da3a9`'s state 1, `0x29 < DAT_00b5cbd4`).
const STRUCK_FROM: u16 = 0x29;
/// The option byte "Von Transferliste gestrichen" (`DAT_00b5d140`).
const STRUCK_SWITCH: usize = 4;
/// The option byte for the day's paper (`DAT_00b5d148`, the default 1
/// `FUN_006c6290` gives it).
const NEWSPAPER_SWITCH: usize = 12;
const TOLD_FROM: usize = 42;

/// A screen to open, with what it is to show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Request {
    pub screen: u16,
    pub args: Args,
}

impl Request {
    pub fn new(screen: u16) -> Self {
        Self { screen, args: Args::None }
    }

    pub fn with(screen: u16, args: Args) -> Self {
        Self { screen, args }
    }
}

/// A negotiation the week planner books (VERHANDLUNG-BUCHUNG.md): the
/// player; the appointment's kind (2 poaching, 3 a purchase, 4 a loan) and
/// the planner's (0x0d, 0x0e); whether the contract's terms go along;
/// whether the prompt asks for "den gewünschten Termin" (287's purchase,
/// 462) rather than the file's; the day of the player's appointment when
/// the club joins it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Negotiation {
    pub player: u16,
    pub kind: i16,
    pub planner: u8,
    pub terms: bool,
    pub chosen: bool,
    pub join: Option<i16>,
}

/// What a `%` of a text stands for: nothing, a number, a count with
/// points between the thousands (`FUN_004dacb9`), an amount of money as
/// the game writes a 64-bit one (`FUN_004db27e`) or a 32-bit one
/// (`FUN_004daf8f`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fill {
    None,
    Number(i32),
    Count(i32),
    Money64(i64),
    Money(i64),
}

/// What a screen is asked to show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Args {
    None,
    /// The finances' yearly statement at the season's end: dialog 417
    /// opened without the bar and with its OK, as the event 0x12d the
    /// season end posts to every human club opens it (`FUN_006742e0`,
    /// `FUN_004a141c`).
    Statement,
    /// The season's plan: dialog 417 as the season preparation's
    /// calculation (`CKalkulationGuV`, KALKULATION.md §1.2), and the
    /// calculations it opens in plan mode (`DAT_0089f034` set), their
    /// sliders writing the plan.
    Plan,
    /// A main screen opened from the office or the text menu: without the
    /// bar and with its OK, which leads back to that menu — every hub
    /// clears the request's bar byte before it opens either menu
    /// (`FUN_00650b84`, the turn before a match `FUN_00652a86` 0x652dc6,
    /// `FUN_0065337e`, `FUN_00653bab`, `FUN_0065427a`), and its loop head
    /// opens the menu again on any code the screen answers. Built for the
    /// tactics (dialog 271, `FUN_0058a915`).
    FromMenu,
    /// The world map of the training camps' places, for a camp from a day.
    CampDay(usize),
    /// The choice of a friendly's opponent, for a day.
    FriendlyDay(usize),
    /// The choice of a tournament of a kind (0 Turnier, 1 hall, 2 beach)
    /// for a day: one's own or another's to join.
    TournamentDay { day: usize, kind: u8 },
    /// One's own tournament to invite clubs to, by its id.
    OwnTournament { id: u32, day: usize, kind: u8 },
    /// A tournament to show, by its id.
    Tournament(u32),
    /// A friendly offered to another human's club: the club, whether the
    /// asking club plays away, the day.
    FriendlyAsk { country: u8, number: i16, away: bool, day: usize },
    /// A human's club invited to a tournament of one's own.
    TournamentInvite { id: u32, country: u8, number: i16 },
    /// A camp's place to confirm, from 0, and its first day.
    Camp { place: usize, day: usize },
    /// The choice among a group's other places, from 0: up to three.
    CampGroup { places: [u8; 3], count: u8 },
    /// The text of a question or notice, by its id.
    Text(u16),
    /// The manager whose game ends, by the slot of his record.
    GameEnd(usize),
    /// An offer by its place: a job offer by its tab, a fan article
    /// agency's of the season start by its row.
    Offer(usize),
    /// A player of the current club, by his place in its squad.
    Player(usize),
    /// A player of the game, by his record's id.
    Record(u16),
    /// A contract-extension talk booked with his own player, on its day:
    /// dialog 319 filled by `FUN_0076b2ba` (the talk listed at
    /// `0x1c53ee8`, planner kind `contract::EXTENSION_KIND`), by his
    /// record's id.
    Extension(u16),
    /// An extension talk agreed: the man and the years he signed on for,
    /// for dialog 317's line.
    ExtensionAgreed { player: u16, years: i8 },
    /// A player of the game, and the club (country, number) a popup about
    /// him is for: its caption ends in the club's name.
    RecordAt(u16, u8, i16),
    /// A notice's text for a club, its caption "ANSTOSS 3 - Achtung! -
    /// <club>" (`FUN_0043e49f`).
    TextAtClub(u16, u8, i16),
    /// The talk's news frame a splash over its dialog names: a loan's
    /// k-th bidder, a purchase's frame 0 the seller's and its k-th
    /// bidder's else (the talk itself the state keeps).
    TalkFrame(usize),
    /// The week's appointments as the week start shows them, for all
    /// humans at once (25 with +0xd94 set).
    WeekStart,
    /// The human clubs that may join a talk (376): up to four, by country
    /// and number.
    JoinClubs { clubs: [(u8, i16); 4], count: u8 },
    /// The leagues the table after the matchday steps through, by country
    /// and level (the list at 0x1c2efd0 the dialog copies, `FUN_007291e4`).
    Tables { leagues: [(u16, u8); crate::matches::TABLES_MOST], count: u8 },
    /// The human clubs whose match reports the Spielbericht after the
    /// match shows, the first opened, the others by their crests
    /// (`FUN_00551818`'s list, the dialog's +0x3328).
    Reports { clubs: [(u8, i16); 4], count: u8 },
    /// The line-ups of one report the Spielbericht shows: the club whose
    /// report the button was pressed on, by country and number
    /// (`CSpielberichtStandard::OnClicked_IDC_SPB_STD_AUFSTELLUNGEN`).
    ReportLineups(u8, i16),
    /// The doping control of a human's club after the match
    /// (`DAT_00a2e0b8`).
    Doping(crate::doping_control::Control),
    /// The human clubs' men whose careers the season's end closes
    /// (`DAT_00a321f4`).
    Farewells(crate::rollover::Farewells),
    /// A case the association's court heard (`DAT_00a3b44c`).
    Court(crate::court::Case),
    /// The question over a fine the day's news left standing: the man
    /// seen at it and his club (`FUN_005f29bc` kind 1, `CEreignisFrage`);
    /// the reply names the row chosen, the dialog's OK the first.
    EventQuestion(crate::fine_question::Question),
    /// A loan's end its dialog shows (`DAT_00a321f4` …); dialog 145's OK
    /// takes the option up.
    LoanEnd(crate::deals::LoanEnd),
    /// A man's loan listing withdrawn its dialog tells (`DAT_00a321f4` …).
    LoanWithdrawn(crate::transfer_week::LoanWithdrawn),
    /// A purchase talk's end its dialog tells (`DAT_00a321f4` …).
    MoveNotice(crate::transfers::MoveNotice),
    /// A sponsor contract's dissolution its dialog tells
    /// (`DAT_00a321f4` …).
    SponsorEnded(crate::settlement::SponsorEnded),
    /// A departure notice its dismissal dialog tells (`CEntlassung`):
    /// the notice and the tone its init picked from it and the club when
    /// the dialog opened (`FUN_00494624`'s chain; the speech is game
    /// text 3083 + the tone).
    Dismissal { notice: crate::goodbye::Notice, tone: i16 },
    /// The severance his departure notice counted for a dismissed human
    /// (`CAbfindungDialog`): the reply is the row chosen, nought leaving
    /// him on his running salary, one taking the severance
    /// ([`crate::staff_sackings::KEEP`], [`crate::staff_sackings::TAKE`]).
    Severance(crate::goodbye::Notice),
    /// A man's salary dispute put to his club's manager in the same
    /// window (`FUN_0060aa05`'s `FUN_005f2813`, question 0x11); the reply
    /// is [`crate::salary_dispute::Answer::reply`].
    SalaryQuestion(crate::salary_dispute::Dispute),
    /// The new contract terms of the season's turn
    /// (`CVertragskonditionenNeu`): its flag, set on a promotion and
    /// clear on a relegation.
    NewTerms { promoted: bool },
    /// What the season's preparation did, for the summary behind it
    /// (dialog 421's +0xa80, +0xa84, +0xa8c).
    Summary(crate::preparation::Done),
    /// The nations offering a human their team at an even year's turn,
    /// each with its first terms (dialog 356's rows).
    NationalOffers { terms: [crate::national::Terms; crate::national::OFFERS_MOST], count: u8 },
    /// The day's national or European cups for the cup results (the
    /// block at `0xa3b488`).
    CupResults(crate::cup_results::CupDay),
    /// A national cup's round drawn, by the cup's slot, for the draw's
    /// window (dialog 338's +0xf3e and the round behind +0xf34/+0xf36).
    CupDraw { slot: u8, round: i16 },
    /// A human's club's cup, by its slot, whose next round's prize money
    /// it sets (dialog 120) — or, where the club's set prizes already
    /// stand, the prize it won for the rounds behind it (dialog 341).
    /// The block entry's two shorts at `0xa3b4f8` decide (`FUN_0052b2bf`).
    CupPrizes { slot: u8, country: u8, number: i16, round: i16, bonus: bool },
    /// The national cup whose final's day comes: its country, whose two
    /// finalists dialog 408 shows their way there (`DAT_00a321f8`).
    RoadToFinal(u8),
    /// A day's event for its window (the block at `0xa2f6d8`).
    Event(crate::event_text::Posted),
    /// A record the current manager broke, for its window over the 3D
    /// picture (`DAT_00a321fc`, kind 5).
    Render(crate::render::Broken),
    /// Which player to watch a week: dialog 281 asking for one of the
    /// club's own, none excluded, "keiner" among them.
    WeekPlayer,
    /// An alert the game writes itself, by where it is in the program.
    Message(u32),
    /// Two texts, the first and a space before the second, both as they
    /// are; a first of 0 is none.
    Texts(u16, u16),
    /// The president's call to his talk: the alert's three parts — an
    /// opening, the club's president full in between, and the close
    /// (`FUN_006d36bd`'s CAlert with "%s %s %s", the name from the
    /// club's team).
    PresidentWords { intro: u16, club: (u16, u16) },
    /// The president's talk: the club it is at and the three seeds by
    /// round that pick its lines (`DAT_01ba9ecc`'s words, dialog 440's
    /// `texte\Praesid.txt` blocks).
    PresidentTalk { club: (u16, u16), seeds: [u16; 3] },
    /// A text by its id, with a player's name for its `%s`.
    TextFor(u16, u16),
    /// A marked match's goal in its box (dialog 279).
    GoalBox(crate::live::GoalBox),
    /// A marked match's chance in its box (dialog 368) and the no-goal
    /// box behind it (369).
    ChanceBox(crate::live::ChanceBox),
    /// A marked match's shootout kick in its box (dialog 340).
    PenaltyBox(crate::live::PenaltyBox),
    /// A human club's shootout takers, its men on the pitch in the
    /// order listed, nought past the last (dialog 48, opened before the
    /// round's first kick), with the club they are for.
    ShootoutTakers { club: (u8, i16), takers: [u16; 11] },
    /// A marked match's card in its box (dialog 136).
    CardBox(crate::live::CardBox),
    /// A match screen entry's last scorer and top scorers (dialog 505).
    LastScorer(crate::live::LastScorer),
    /// A notice with its own title, its text with a player's name for its
    /// `%s` and his club's phrases (`v1` … `V20`), by ids.
    PlayerMove {
        title: u16,
        text: u16,
        player: u16,
    },
    /// A notice whose title (by id) takes a club's name for its `%s`, over
    /// a text by its id (`FUN_0043ddb9`).
    ClubAlert {
        title: u16,
        text: u16,
        country: u8,
        number: i16,
    },
    /// A text by its id, with the date of a day of the season for its
    /// `%s`.
    TextForDate(u16, usize),
    /// A text by its id, with an amount of money for its `%s`.
    TextForMoney(u16, i64),
    /// A text with a number for its "%d".
    TextForNumber(u16, i32),
    /// A text by its id, with a club's name for its `%s`: the club by its
    /// country and number.
    TextForClub(u16, u8, i16),
    /// A text by its id with a club's phrases (`v1` … `V20`) and a number
    /// for its "%d": the club by its country and number.
    ForClub {
        text: u16,
        country: u16,
        number: u16,
        value: i32,
    },
    /// The trainers' market: the goalkeepers' coaches, or the others'.
    Trainers {
        keepers: bool,
    },
    /// The market's offer dialog, opening talks with one candidate: the
    /// goalkeepers' coach or not, and his record's id.
    TrainerOffer {
        keepers: bool,
        id: i16,
    },
    /// What came of such talks (dialogs 31, 34, 37 and 39): which of them,
    /// the trainer by kind and record id, and the money and years the
    /// dialog names — the old coach's severance, or the compromise.
    TrainerNews {
        dialog: u16,
        keepers: bool,
        id: i16,
        amount: i64,
        years: i32,
    },
    /// The answer to "Vertrag verlängern" (dialogs 36 and 38): which of
    /// them, the coach by kind and record id, and — of the one that agrees
    /// — the year his longer contract now runs to.
    TrainerExtend {
        dialog: u16,
        keepers: bool,
        id: i16,
        until: i32,
    },
    /// A cooperation contract still running (text 4456): the partner's
    /// number in the main country, the year it ends.
    Cooperation {
        partner: u16,
        year: i32,
    },
    /// A text by its id with what its `%d`s and `%s`s stand for, in order.
    Printf(u16, [Fill; 2]),
    /// A loan's terms (dialogs 290, 289): the player, the fee asked and
    /// its fair value, the option's price asked and its fair value.
    LoanTerms {
        player: u16,
        fee: i32,
        fair_fee: i32,
        option: i32,
        fair_option: i32,
        /// The club the terms are shown for from the week-start form,
        /// whose name the caption ends in.
        club: Option<(u8, i16)>,
    },
    /// The builder's offer (text 4812): its price, the weeks and the weeks
    /// it comes to, and the cost in all.
    BuilderOffer {
        price: i32,
        weeks: i16,
        total: i32,
    },
    /// A text by its id, with another text for its `%s`.
    TextForText(u16, u16),
    /// A loan of the current club, by its slot.
    Loan(usize),
    /// How a player took a sick visit (`medical::Reaction`).
    Visit {
        player: u16,
        kind: u8,
        draw: u8,
    },
    /// An appointment of a kind to book with a player, by his record's id.
    Book(u8, u16),
    /// A negotiation to book in the week planner, or to join.
    Negotiation(Negotiation),
    /// A contract talk with one's own board to book in the week planner
    /// (the board screen's first item): the club by country and number.
    WithClub(u8, i16),
    /// A club, by its country's slot and its place there.
    Club(usize, usize),
    /// A youth or an amateur to try with the professionals, by his record's
    /// id.
    Trial {
        player: u16,
        youth: bool,
    },
    /// A text by its id, with the name of one of the current manager's
    /// formations for its `%s`.
    TextForFormation(u16, usize),
    /// The list view's question whether one of the current manager's
    /// formations is to keep the eleven's spots, in its own words.
    KeepFormation(usize),
    /// The training strip's "Sind Sie sicher?": whether it speaks of the
    /// season's plan, which changes dialog 242's words, or of the
    /// manager's own training weeks.
    PlanSafe {
        plan: bool,
    },
    /// The training strip's file select, saving or reading a file — of the
    /// manager's own training weeks (`plan\*.Woc`) or of the season's plan
    /// (`plan\*.pla`), which changes its extension; the select writes and
    /// reads the file itself, as the game's `CFileSelect` does.
    PlanFiles {
        save: bool,
        plan: bool,
    },
    /// What changed of a player's contentment with the trainer, told with a
    /// text with his name.
    Change {
        text: u16,
        player: u16,
        before: i16,
        after: i16,
    },
    /// A youth age group: 0 the A, 1 the B, 2 the C youth.
    AgeGroup(usize),
    /// One of the manager's week templates, by its place.
    Template(usize),
    /// A text by its id with a player's name for its `%s`, and the alert's
    /// style, which picks its ball (`FUN_0043e4c2`: 3 and 4 the doping's).
    StyledFor(u16, u16, u8),
    /// A share of the market by its place, and the manager's holding of it
    /// by its place, whose price paid the chart marks.
    Share(usize, Option<usize>),
}

/// How a screen was left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reply {
    /// OK, yes, or done.
    Ok,
    /// Cancel or no.
    Cancel,
    /// An entry chosen: the start menu's, or the job offer to talk about.
    Choice(usize),
    /// On to another of the main screens, by its dialog id.
    Goto(u16),
    /// The game is to end: the program closes.
    Quit,
    /// The game is given up for a new one: back to the start menu.
    NewGame,
}

/// The screens' end of the line to the cycle: its requests, and where the
/// replies go. Dropping it ends the cycle at its next request.
pub struct Link {
    pub requests: Receiver<Request>,
    pub replies: Sender<Reply>,
}

/// Starts the game cycle on its thread. `seed` gives each new game's random
/// numbers their start; the app takes them from the clock, as the game
/// seeds its generator from the time.
pub fn spawn(
    data: Arc<Data>,
    state: Arc<Mutex<GameState>>,
    seed: Box<dyn FnMut() -> u64 + Send>,
) -> Link {
    let (requests, from_cycle) = channel();
    let (to_cycle, replies) = channel();
    let mut cycle = Cycle { data, state, seed, requests, replies };
    // Its draws are recorded with those of the thread that started it.
    let group = crate::random::group();
    thread::Builder::new()
        .name("game cycle".into())
        .spawn(move || {
            crate::random::join(group);
            cycle.run()
        })
        .expect("a thread for the game cycle");
    Link { requests: from_cycle, replies: to_cycle }
}

/// The game is over: quit, or nobody is there to answer the cycle's
/// requests any more.
struct Gone;

struct Cycle {
    data: Arc<Data>,
    state: Arc<Mutex<GameState>>,
    seed: Box<dyn FnMut() -> u64 + Send>,
    requests: Sender<Request>,
    replies: Receiver<Reply>,
}

impl Cycle {
    fn run(&mut self) {
        // Ends when the game is quit or nobody answers any more.
        let _ = self.start_menu();
    }

    /// Asks for a screen and waits for its reply.
    fn ask(&self, request: Request) -> Result<Reply, Gone> {
        self.requests.send(request).map_err(|_| Gone)?;
        self.replies.recv().map_err(|_| Gone)
    }

    /// A loan's end before the manager of the club it goes to
    /// (club +0x8b).
    fn loan_end(&self, end: crate::deals::LoanEnd) -> Result<Reply, Gone> {
        {
            let mut guard = self.state();
            let state = &mut *guard;
            let (country, number) = end.told();
            if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_ref())
                && let Some(slot) = u16::try_from(number)
                    .ok()
                    .and_then(|n| records.team(country.into(), n))
                    .and_then(|t| usize::from(t.human()).checked_sub(1))
                && let Some(n) = (0..season.managers.len()).find(|&n| records.human_slot(n) == Some(slot))
            {
                season.current = n;
            }
        }
        let screen = match end.kind {
            crate::deals::LoanEndKind::Bought => LOAN_BOUGHT,
            crate::deals::LoanEndKind::NotBought => LOAN_NOT_BOUGHT,
            crate::deals::LoanEndKind::Asked => LOAN_ASKED,
            crate::deals::LoanEndKind::Over => LOAN_OVER,
        };
        self.ask(Request::with(screen, Args::LoanEnd(end)))
    }

    /// Asks for a screen that only needs OK; whether it got it.
    fn ok(&self, screen: u16) -> Result<bool, Gone> {
        Ok(self.ask(Request::new(screen))? == Reply::Ok)
    }

    fn state(&self) -> MutexGuard<'_, GameState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Works on the season, if there is one.
    fn season<T>(&self, work: impl FnOnce(&mut Season) -> T) -> Option<T> {
        self.state().season.as_mut().map(work)
    }

    /// The start menu, again and again, until the game is quit.
    fn start_menu(&mut self) -> Result<(), Gone> {
        loop {
            let Reply::Choice(entry) = self.ask(Request::new(START))? else { continue };
            let mode = match entry {
                NEW_GAME => Mode::Single,
                LOAD_GAME => Mode::Load,
                HOST_NEW => Mode::ServerNew,
                HOST_SAVED => Mode::ServerLoad,
                JOIN => Mode::Client,
                SCORES => {
                    self.ask(Request::new(HIGH_SCORES))?;
                    continue;
                }
                _ => return Ok(()),
            };
            self.state().mode = mode;
            match mode {
                Mode::Single => {
                    self.state().setup = Setup::default();
                    self.new_game()?;
                }
                Mode::Load | Mode::ServerLoad => self.load()?,
                Mode::ServerNew | Mode::Client => self.network()?,
            }
        }
    }

    /// A new game, through the game's own sequence of screens: countries,
    /// number of players, a name per player, then for every player a club
    /// and national team, abilities and birthday, and the start settings.
    /// Cancel on any of them goes back to the start menu.
    fn new_game(&mut self) -> Result<(), Gone> {
        if !self.ok(COUNTRIES)? || !self.ok(PLAYERS)? {
            return Ok(());
        }
        let players = self.state().setup.trainers.len();
        for player in 0..players {
            self.state().setup.current = player;
            if !self.ok(NAMES)? {
                return Ok(());
            }
        }
        if self.state().setup.chooses_club() {
            for player in 0..players {
                self.state().setup.current = player;
                if !self.ok(CLUB)? {
                    return Ok(());
                }
                // Without a club, no national team either.
                let club = self.state().setup.trainer().is_some_and(|t| t.club.is_some());
                if club && !self.ok(NATIONAL_TEAM)? {
                    return Ok(());
                }
            }
        }
        for player in 0..players {
            self.state().setup.current = player;
            if !self.ok(ABILITIES)? || !self.ok(BIRTHDAY)? {
                return Ok(());
            }
        }
        if !self.ok(SETTINGS)? {
            return Ok(());
        }
        let seed = (self.seed)();
        let started = {
            let state = self.state();
            newgame::log(&self.data.world, &state.setup);
            newgame::start(&self.data, &state.setup, seed)
        };
        let (records, random) = match started {
            Ok((records, random)) => (records, random),
            Err(err) => {
                warn!("new game: {err}");
                return Ok(());
            }
        };
        let mut season = load::season(&records, &self.data, random);
        // The hold on the market's roll is the load's (`DAT_00b5cc04`,
        // `CDiLoad`); a game calculated from its files has none.
        season.week_hold = false;
        // The first season's offers, which the original's calculation
        // makes along with the season (`FUN_00754c95`); the signing below
        // takes the club as it does (`FUN_00751141`).
        crate::jobs::offer_jobs(&mut season, &self.data.world, &self.data.rules);
        {
            let mut state = self.state();
            state.season = Some(season);
            state.play.game_loaded(0);
            state.records = Some(records);
        }
        self.job_offers()?;
        self.weeks(true)
    }

    /// Every manager without a club looks at the offers and talks, until a
    /// contract is signed or every offer is gone.
    fn job_offers(&mut self) -> Result<(), Gone> {
        while self.next_with_offers() {
            let mut tab = 0;
            loop {
                let Reply::Choice(talk) = self.ask(Request::with(OFFERS, Args::Offer(tab)))? else {
                    // Going without a club.
                    self.decline();
                    break;
                };
                tab = talk;
                if self.ask(Request::with(TALKS, Args::Offer(tab)))? == Reply::Ok {
                    self.sign(tab);
                    self.ask(Request::new(SIGNED))?;
                    break;
                }
                if self.offer(tab, |o| o.open) {
                    continue;
                }
                // The club broke the talks off: on to the first offer still
                // open, if there is one.
                self.ask(Request::new(FAILED))?;
                match self.first_open_offer() {
                    Some(first) => tab = first,
                    None => {
                        self.ask(Request::with(NOTICE, Args::Text(NO_ONE_LEFT)))?;
                        self.decline();
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    /// The humans queued to join take their slots at the week's start
    /// (`FUN_006c5005`), each with the offers of the clubs in want of a
    /// manager — the original lets him wait for the offers of a running
    /// season, which are not built; the first season's stand in for them.
    fn newcomers(&mut self) -> Result<(), Gone> {
        let joined = {
            let mut guard = self.state();
            let state = &mut *guard;
            let queue = std::mem::take(&mut state.joining);
            let Some(season) = state.season.as_mut() else { return Ok(()) };
            let mut joined = Vec::new();
            for trainer in &queue {
                let Some(at) =
                    crate::joining::join(season, state.records.as_mut(), &self.data.rules, trainer)
                else {
                    continue;
                };
                for j in &mut joined {
                    if *j >= at {
                        *j += 1;
                    }
                }
                joined.push(at);
            }
            if !joined.is_empty() {
                crate::jobs::offer_jobs_to(season, &self.data.world, &self.data.rules, &joined);
            }
            joined
        };
        if joined.is_empty() {
            return Ok(());
        }
        let current = self.season(|s| s.current).unwrap_or(0);
        self.job_offers()?;
        self.season(|s| s.current = current.min(s.managers.len().saturating_sub(1)));
        Ok(())
    }

    /// A post put to a clubless manager this week (`post_offer`) as an
    /// offer on his table. The post names its club by the record's nation,
    /// the table by the world's slot, which the signing and every screen
    /// of his club read; a club of a country not in play makes no offer.
    /// The league its dialog names is the club's own country's one the
    /// game plays.
    fn week_offer(
        world: &crate::world::World,
        main: usize,
        post: &crate::career::PostOffer,
    ) -> Option<crate::jobs::Offer> {
        let (country, number) = (world.slot_of(u16::from(post.club.0))?, usize::from(post.club.1));
        let league = world
            .leagues_in_play(country, main)
            .iter()
            .position(|l| l.clubs.contains(&number))
            .unwrap_or(0);
        Some(crate::jobs::Offer {
            club: (country, number),
            league,
            offer: post.offer,
            demand: post.demand,
            limit: None,
            anger: 0,
            rounds: 0,
            remembered: [0; crate::jobs::MONEY],
            remembered_goal: 0,
            open: true,
        })
    }

    /// Makes the next manager with offers the current one; whether there is
    /// one.
    fn next_with_offers(&self) -> bool {
        self.season(|season| {
            let manager = season.managers.iter().position(|m| !m.offers.is_empty());
            if let Some(manager) = manager {
                season.current = manager;
            }
            manager.is_some()
        })
        .unwrap_or(false)
    }

    /// Something about the current manager's offer on `tab`.
    fn offer(&self, tab: usize, look: impl FnOnce(&crate::jobs::Offer) -> bool) -> bool {
        self.season(|s| s.managers[s.current].offers.get(tab).is_some_and(look)).unwrap_or(false)
    }

    fn first_open_offer(&self) -> Option<usize> {
        self.season(|s| s.managers[s.current].offers.iter().position(|o| o.open)).flatten()
    }

    /// The current manager goes without a club, for now.
    fn decline(&self) {
        self.season(|s| {
            let current = s.current;
            s.managers[current].offers.clear();
        });
    }

    /// The current manager signs the offer on `tab` as it stands. A game
    /// held in records takes the club as the original's does
    /// ([`crate::accept::sign`]); the map's `srand(time(0))` takes a seed
    /// as a new game's generator does.
    fn sign(&mut self, tab: usize) {
        let club = self.season(|s| s.managers[s.current].offers.get(tab).map(|o| o.club));
        let Some(club) = club.flatten() else { return };
        let seed = (self.seed)() as u32;
        let data = &self.data;
        let mut guard = self.state();
        let state = &mut *guard;
        let Some(s) = state.season.as_mut() else { return };
        let current = s.current;
        let held = state.records.as_mut().is_some_and(|records| crate::accept::sign(s, records, data, current, club, seed));
        if !held {
            s.take_club(&data.world, &data.rules, current, club);
        }
    }

    /// The turns the week start posts, in their order (`FUN_0064e40f`):
    /// first each human club's (event 100), then by manager one with a
    /// national team only (0x65) and the national week turn of a coach
    /// whose team plays this week (0xc1); without a club or a nation a
    /// manager plays no turn in a game at one computer, but over the net
    /// he does (0x65). A turn whose word says it was played — a game
    /// saved in its week's later turns — is not posted again
    /// ([`national::turn_word`]). When that leaves nobody, the first
    /// manager is posted 0x65 even with a club of his own: a game saved
    /// in the middle of its week's days, every word set, loads into the
    /// dressing room rather than the club's line-up, and its week walks
    /// on to the next turn. A closing tournament's week (`FUN_0064eba4`,
    /// state 0xc) posts only the national week turns, and nobody's when
    /// none is due.
    fn turns(&self) -> Vec<Turn> {
        let network = matches!(self.state().mode, Mode::ServerNew | Mode::ServerLoad | Mode::Client);
        let guard = self.state();
        let (Some(s), records) = (guard.season.as_ref(), guard.records.as_ref()) else { return Vec::new() };
        let number = |m: usize| records.and_then(|r| r.human_slot(m)).map(|slot| slot + 1);
        if records.is_some_and(tournament_week) {
            return (0..s.managers.len())
                .filter_map(|m| {
                    let (nation, n, r) = (s.managers[m].national_team?, number(m)?, records?);
                    national::week_turn_due(r, n, nation as i16).then_some(Turn::National(m, nation))
                })
                .collect();
        }
        let word = |m: usize| number(m).zip(records).map_or(0, |(n, r)| national::turn_word(r, n));
        let mut turns: Vec<Turn> =
            (0..s.managers.len()).filter(|&m| s.managers[m].club.is_some() && word(m) == 0).map(Turn::Club).collect();
        for (m, manager) in s.managers.iter().enumerate() {
            let mut posted = manager.club.is_some();
            if manager.club.is_none() && manager.national_team.is_some() && word(m) == 0 {
                turns.push(Turn::Manager(m));
                posted = true;
            }
            if let (Some(nation), Some(n), Some(r)) = (manager.national_team, number(m), records)
                && national::week_turn_due(r, n, nation as i16)
            {
                turns.push(Turn::National(m, nation));
                posted = true;
            }
            if network && !posted {
                turns.push(Turn::Manager(m));
            }
        }
        if turns.is_empty() && !s.managers.is_empty() {
            // A game saved in the turn before its matches never meets the
            // week start: its load goes on in the day's walk (state 3 for
            // 0x3e6), and the turn it finds there is the club's
            // (`FUN_00652a86`).
            return vec![if s.before_match { Turn::Club(0) } else { Turn::Manager(0) }];
        }
        turns
    }

    /// The week's turns, one after the other; false when one ended the
    /// cycle.
    fn play_turns(&mut self) -> Result<bool, Gone> {
        for turn in self.turns() {
            match turn {
                Turn::Club(manager) => {
                    self.season(|s| s.current = manager);
                    self.week_abilities()?;
                    if !self.turn(true)? {
                        return Ok(false);
                    }
                    self.turn_played(manager, national::CLUB_TURN_DONE);
                }
                // The manager's own hub (`FUN_0065270d`) opens none of the
                // club hub's dialogs before its screen, and its end sets
                // the word to 1 as the club's does.
                Turn::Manager(manager) => {
                    self.season(|s| s.current = manager);
                    if !self.turn(false)? {
                        return Ok(false);
                    }
                    self.turn_played(manager, national::CLUB_TURN_DONE);
                }
                Turn::National(manager, nation) => {
                    if !self.national_week_turn(manager, nation)? {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }

    /// A turn played: its word in the records (`DAT_00b5cba4`).
    fn turn_played(&self, manager: usize, word: u16) {
        let mut guard = self.state();
        if let Some(records) = guard.records.as_mut()
            && let Some(slot) = records.human_slot(manager)
        {
            national::set_turn_word(records, slot + 1, word);
        }
    }

    /// A national coach's turn of his own in his team's match week
    /// (`CMyStartDialog::FUN_00653bab`, event 0xc1), behind the club
    /// turns: the national club loaded ([`national::club_state`]), its
    /// line-up under the national bar (`CLeisteNat`), on until the whistle
    /// (code 1900, past every case of the hub) ends it; then the club
    /// written back (`FUN_0063df96`) and the turn's word set to 3. A
    /// manager whose career ends with the week has none (`FUN_006c5456`).
    /// The office and the text menu the original opens first for a
    /// manager who chose them (484 in mode 2, `CHauptmenue` in mode 1),
    /// the detective (`FUN_0074d8e3`), the opponent's line-up and its
    /// announcement (201), the bans and the marking are not built; the
    /// line-up opens at once, as for a manager on the bar.
    fn national_week_turn(&self, manager: usize, nation: u16) -> Result<bool, Gone> {
        let ended = self.national_turn(manager, nation, false)?;
        self.turn_played(manager, national::NATIONAL_TURN_DONE);
        Ok(ended)
    }

    /// A national coach's turn before his team's match
    /// (`CMyStartDialog::FUN_0065427a`, event 0xc0, which `FUN_006ef296`
    /// posts at 0x6efde8 while `FUN_006ef262` holds): the national club
    /// loaded with the bans for the match and the marking laid
    /// ([`national::match_club_state`]), its line-up under the national
    /// bar with the options' symbol off (the table at 0x8a373c; their code
    /// 1800 leads back to the line-up), on until the whistle, which asks
    /// nothing of the training; then the club written back. It leaves the
    /// turn's word as it is. The office and the text menu first, and the
    /// line-up's check on the whistle for a manager who asked for it
    /// (manager +0x22 bit 1, `FUN_00510b3b`, `FUN_00510c62`), are not built.
    fn national_match_turn(&self, manager: usize, nation: u16) -> Result<bool, Gone> {
        let before = self.season(|s| std::mem::replace(&mut s.before_match, true)).unwrap_or(false);
        let ended = self.national_turn(manager, nation, true);
        self.season(|s| s.before_match = before);
        ended
    }

    /// The national coaches' turns before today's matches, by manager
    /// (`FUN_006ef296`'s first loop, event 0xc0 for each human national
    /// side), when the day's reports and turns are live (`FUN_006ef262`).
    fn national_match_turns(&self) -> Result<bool, Gone> {
        let due: Vec<(usize, u16)> = {
            let guard = self.state();
            let (Some(season), Some(records)) = (guard.season.as_ref(), guard.records.as_ref()) else {
                return Ok(true);
            };
            if !crate::prematch::live(records, season.day) {
                return Ok(true);
            }
            season
                .managers
                .iter()
                .enumerate()
                .filter_map(|(m, manager)| Some((m, manager.national_team?)))
                .filter(|&(_, nation)| national::match_turn_due(records, nation as i16))
                .collect()
        };
        for (manager, nation) in due {
            if !self.national_match_turn(manager, nation)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The day's team meetings before the human clubs' matches (event
    /// 0xc5, `CMyStartDialog::FUN_00654845`): each clears the club's
    /// chosen speech and, with a meeting planned, opens dialog 390 for its
    /// manager, whose OK keeps the speech chosen.
    fn team_meetings(&self) -> Result<bool, Gone> {
        let due = {
            let guard = self.state();
            let (Some(season), Some(records)) = (guard.season.as_ref(), guard.records.as_ref()) else {
                return Ok(true);
            };
            let fixtures = crate::matches::human_fixtures(records, &self.data.world, &self.data.calendar, season.day);
            crate::team_meeting::due(records, &self.data.world, &season.managers, season.day, &fixtures)
        };
        for meeting in due {
            let club = meeting.club;
            let before = {
                let mut guard = self.state();
                let state = &mut *guard;
                let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) else {
                    return Ok(true);
                };
                crate::team_meeting::keep(records, club, 0);
                let before = season.current;
                season.current = meeting.manager;
                season.meeting = Some(meeting);
                before
            };
            let reply = self.ask(Request::new(TEAM_MEETING));
            {
                let mut guard = self.state();
                let state = &mut *guard;
                if let Some(season) = state.season.as_mut() {
                    season.current = before;
                    season.meeting = None;
                }
                if let (Ok(Reply::Choice(speech)), Some(records)) = (&reply, state.records.as_mut()) {
                    crate::team_meeting::keep(records, club, i16::try_from(*speech).unwrap_or(0));
                }
            }
            if matches!(reply?, Reply::NewGame) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The national club's turn of either kind: loaded, its line-up until
    /// the turn ends, written back.
    fn national_turn(&self, manager: usize, nation: u16, before_match: bool) -> Result<bool, Gone> {
        if self.state().leaving.iter().any(|&(n, _)| n == manager) {
            return Ok(true);
        }
        let key = (crate::season::NATIONAL_SLOT, usize::from(nation));
        let loaded = {
            let mut guard = self.state();
            let state = &mut *guard;
            let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_ref()) else {
                return Ok(true);
            };
            season.current = manager;
            let club = if before_match {
                national::match_club_state(records, &self.data, nation as i16)
            } else {
                national::club_state(records, &self.data, nation as i16)
            };
            let loaded = club.is_some();
            if let Some(club) = club {
                season.clubs.insert(key, club);
                season.national_turn = Some(nation);
            }
            loaded
        };
        if !loaded {
            return Ok(true);
        }
        let mut screen = self.season(|s| line_up_view(s, LINEUP)).unwrap_or(LINEUP);
        let ended = loop {
            match self.ask(Request::new(screen)) {
                Ok(Reply::Goto(next)) => screen = self.season(|s| line_up_view(s, next)).unwrap_or(next),
                Ok(Reply::NewGame) => break Ok(false),
                Ok(_) => break Ok(true),
                Err(gone) => break Err(gone),
            }
        };
        {
            let mut guard = self.state();
            let state = &mut *guard;
            if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) {
                season.national_turn = None;
                if let Some(club) = season.clubs.remove(&key) {
                    national::store_line_up(records, &self.data, nation as i16, &club);
                }
            }
        }
        ended
    }

    /// The abilities gained and lost over the week: before a turn, a
    /// human club whose book has entries shows its dialog
    /// (`CFaehigkeitenWoche`, built and run by `CMyStartDialog`'s
    /// `FUN_00499e7f` in the week's open block).  An empty book shows
    /// nothing and waits for nothing: the dialog's `OnInit` ends it
    /// itself at once when the first entry reads 0 (`FUN_007a0d38(1)`).
    fn week_abilities(&mut self) -> Result<(), Gone> {
        let club = self.season(|s| {
            let (country, number) = s.manager()?.club?;
            let nation = self.data.world.country(country)?.nation;
            Some((nation, u16::try_from(number).ok()?))
        });
        let Some((nation, number)) = club.flatten() else { return Ok(()) };
        let guard = self.state();
        let book = guard
            .records
            .as_ref()
            .and_then(|records| {
                let slot = records.team(nation, number).map_or(0, |t| t.human());
                (!records.abilities_week(slot).is_empty()).then_some(slot)
            });
        drop(guard);
        if book.is_some() {
            self.ok(WEEK_ABILITIES)?;
        }
        Ok(())
    }

    /// The season week by week: the autosave's wait screen, every human
    /// manager's turn, and the week running day by day — until the week of
    /// the first match, which is not played yet. A loaded game starts with
    /// the turns, as the original's does (its cycle's case 2).
    fn weeks(&mut self, mut wait: bool) -> Result<(), Gone> {
        loop {
            // The turns begin on the week's first day, which the planner,
            // the market and the contract talks count from
            // (`FUN_006da3a9`'s state 1: `DAT_00b5cbd6 = DAT_00b5cbd4`).
            // A loaded game first shows its turn again on the saved day
            // itself (the load opens 147); that short week then ends at
            // the day boundary below, where the turns here keep counting
            // from — the saved week's own start stands until then.
            let mut stood_by = Vec::new();
            // The tick that ends the season leads to its end straight
            // away, without the week's turn (state 5 behind state 4 or
            // 0xe, not state 1).
            let closing = self.season(|s| season_end_due(s)).unwrap_or(false);
            let mut struck_shown = false;
            let mut jobs_shown = false;
            let mut offers_pending = false;
            // The departure notices due in this week, which the start
            // dialog answers with the dismissal dialog.
            let mut dismissed: Vec<crate::goodbye::Notice> = Vec::new();
            if wait && !closing {
                let mut guard = self.state();
                let guard = &mut *guard;
                if let Some(records) = guard.records.as_mut() {
                    let today = records.globals.day();
                    records.globals.set_week_start(today as i16);
                    // Past the season's first half week the co-trainers'
                    // markets take the free men and the clubs look at
                    // their staff (`DAT_00b5cbd2 != 0` → `FUN_00751194`),
                    // then the shareholders vote (`FUN_00751d76` →
                    // `FUN_00406baf`).
                    let tournament = tournament_week(records);
                    if records.globals.half_weeks() != 0 && !tournament {
                        if let Some(season) = guard.season.as_mut() {
                            crate::staff_hires::week_start(records, &mut season.random);
                            crate::staff_look::week_start(records, &self.data, &mut season.endangered_jobs, &mut season.random);
                        }
                        crate::stock::vote(records);
                        // and the clubs let their endangered staff go
                        // (`FUN_00751d76`'s walk of the clubs); a human let
                        // go, or gone at his word, stands without a club.
                        if let Some(season) = guard.season.as_mut() {
                            let mut f = crate::career::Farewell {
                                clubs: &mut season.clubs,
                                world: &self.data.world,
                                notices: &mut season.notices,
                                notes: &mut season.job_notes,
                            };
                            let left = crate::staff_sackings::week_start(records, &mut f, &mut stood_by, &mut season.dismissed_jobs, &mut season.random);
                            for slot in left {
                                let Some(n) = (0..season.managers.len()).find(|&n| records.human_slot(n) == Some(slot)) else { continue };
                                if let Some(club) = season.managers[n].club.take() {
                                    season.clubs.remove(&club);
                                }
                            }
                        }
                        // The notices the walk left stand are then pumped
                        // out (`FUN_005dfe23`, running right behind
                        // `FUN_00751d76`): the shown ones whose day has
                        // come are copied for the start dialog, which
                        // answers each with the dismissal dialog as the
                        // message 0x108 the post put for its man — only
                        // where the notice's day is set, as the handler's
                        // guard reads it; the list stands empty either
                        // way.
                        if let Some(season) = guard.season.as_mut() {
                            dismissed = season
                                .notices
                                .due(today as i16)
                                .into_iter()
                                .filter(|n| n.day != 0)
                                .collect();
                        }
                    }
                    // What the pump found is answered at once: state 1
                    // sends each notice as message 0x108 and runs its
                    // queue right there (`FUN_00650669` behind the
                    // flush of the walk's notes, `FUN_005f330f`), and
                    // only then does the block close with the ticker's
                    // told jobs dropped and the humans weighed for
                    // posts (`FUN_00751180`).
                }
            }
            // The board's word for a trainer it stands by, shown as the
            // walk posts it (`FUN_005f1dfa`).
            self.day_events(stood_by)?;
            // Each notice the pump found, before the block closes and
            // before the week's own dialogs: the man it named, if a
            // human plays him, sees his dismissal dialog
            // (`CMyStartDialog::FUN_00494339`'s answer to message
            // 0x108); its init picks the tone from the notice and the
            // club ([`crate::goodbye::dismissal_tone`], drawing on the
            // game's random as the original does when the dialog
            // opens), and the answer is only the OK that closes it.
            for notice in dismissed {
                let Ok(slot) = usize::try_from(notice.manager - 1) else { continue };
                let man = self
                    .state()
                    .records
                    .as_ref()
                    .and_then(|records| (0..records.managers.len()).find(|&n| records.human_slot(n) == Some(slot)));
                if let Some(man) = man {
                    let tone = {
                        let guard = &mut *self.state();
                        match (guard.records.as_ref(), guard.season.as_mut()) {
                            (Some(records), Some(season)) => {
                                crate::goodbye::dismissal_tone(records, &notice, &mut season.random)
                            }
                            _ => 0,
                        }
                    };
                    self.season(|s| s.current = man);
                    self.ask(Request::with(dialogs::DISMISSAL, Args::Dismissal { notice, tone }))?;
                    // The severance his notice counted, offered right
                    // after the press conference (`FUN_00494339`'s answer
                    // opens `CAbfindungDialog` when the notice's dword is
                    // set, `OnClicked_IDC_ABFINDUNG_GEHALT` on the row he
                    // picks): the second pays it, the first leaves him on
                    // his running salary.
                    if notice.extra != 0 {
                        let reply = self.ask(Request::with(dialogs::SEVERANCE, Args::Severance(notice)))?;
                        if let Reply::Choice(row) = reply {
                            let mut guard = self.state();
                            if let Some(records) = guard.records.as_mut() {
                                if row == crate::staff_sackings::TAKE {
                                    crate::staff_sackings::take_severance(
                                        records,
                                        slot,
                                        (notice.country, notice.number),
                                        notice.extra as i32,
                                    );
                                } else {
                                    crate::staff_sackings::keep_salary(records, slot, (notice.country, notice.number));
                                }
                            }
                        }
                    }
                }
            }
            if wait && !closing {
                let mut guard = self.state();
                let guard = &mut *guard;
                if let Some(records) = guard.records.as_mut() {
                    let tournament = tournament_week(records);
                    if records.globals.half_weeks() != 0 && !tournament {
                        // Where one of the three lists stands full and a
                        // human manager stands without a club, or the
                        // options' "Übersicht" is on, the start dialog is
                        // posted the jobs' overview (`FUN_004aa8df`, event
                        // 0xaf) — only past the day the struck men are
                        // shown as well. Its lists go into the season for
                        // the dialog to read.
                        let risk_day = records.globals.preparation() == NORMAL_PREPARATION || records.globals.day() > STRUCK_FROM;
                        if let Some(season) = guard.season.as_mut() {
                            if risk_day
                                && crate::jobs_at_risk::worth_telling(records)
                                && !(season.endangered_jobs.is_empty()
                                    && season.dismissed_jobs.is_empty()
                                    && season.job_notes.is_empty())
                            {
                                season.jobs_report = Some(crate::jobs_at_risk::JobsReport {
                                    endangered: std::mem::take(&mut season.endangered_jobs),
                                    dismissed: std::mem::take(&mut season.dismissed_jobs),
                                    ticker: season.job_notes.clone(),
                                });
                                jobs_shown = true;
                            }
                        }
                        // The block closes with the ticker's told jobs
                        // dropped, the week's two job lists zeroed
                        // (`FUN_00751180`'s `FUN_007580f0`) and the humans
                        // weighed for posts.
                        if let Some(season) = guard.season.as_mut() {
                            crate::career::drop_told(&mut season.job_notes);
                            season.endangered_jobs.clear();
                            season.dismissed_jobs.clear();
                            let sought = crate::career::weigh_humans(records, &self.data, &mut season.random);
                            let offers = crate::career::offers(records, &sought, &mut season.random);
                            // and for next season into their own list,
                            // which its dialog (`FUN_00750528`) would
                            // read; not built.
                            let _ = crate::career::next_season_offers(records, &sought, &mut season.random);
                            // and the offers go out to the humans
                            // (`FUN_007553a0`): a manager standing without a
                            // club takes the week's posts onto his own table,
                            // for the job dialog the week shows after the
                            // ticker to look at.
                            let put =
                                crate::career::put_offers(records, &self.data.rules, &offers, &mut season.random);
                            let main = season.main;
                            for (slot, posts) in put {
                                let Some(m) = season.managers.get_mut(slot).filter(|m| m.club.is_none()) else {
                                    continue;
                                };
                                m.offers = posts
                                    .iter()
                                    .filter_map(|post| Self::week_offer(&self.data.world, main, post))
                                    .collect();
                                offers_pending |= !m.offers.is_empty();
                            }
                        }
                    }
                    // The men struck from the transfer list since the last
                    // start are copied for their dialog (`FUN_007cfb84`,
                    // event 0x84) with the preparation 5 or from day 42 —
                    // in the tournament's weeks always (state 0xb) —, and
                    // the list is emptied either way (`FUN_007cff4b`). The
                    // start dialog opens 321 with "Von Transferliste
                    // gestrichen" on (byte 4 of the options,
                    // `DAT_00b5d140`) and anyone on it (`FUN_005c71bf`).
                    let struck = std::mem::take(&mut records.struck);
                    let told = tournament
                        || records.globals.preparation() == NORMAL_PREPARATION
                        || records.globals.day() > STRUCK_FROM;
                    if told && records.globals.game_options()[STRUCK_SWITCH] == 1 && !struck.is_empty() {
                        if let Some(season) = guard.season.as_mut() {
                            season.struck = struck;
                            struck_shown = true;
                        }
                    }
                    // Last in the block the nations call their squads
                    // (`FUN_006bd31f`).
                    if let Some(season) = guard.season.as_mut().filter(|_| !tournament) {
                        let _ = crate::internationals::week_calls(records, &self.data, &mut season.random);
                    }
                }
            }
            if jobs_shown {
                self.ask(Request::new(dialogs::JOBS_AT_RISK))?;
            }
            if offers_pending {
                // The jobless manager goes through the week's posts right
                // behind the ticker: the same offers-and-talks loop as at a
                // new game's job dialog, so he can take a club mid-season.
                let current = self.season(|s| s.current).unwrap_or(0);
                self.job_offers()?;
                self.season(|s| s.current = current.min(s.managers.len().saturating_sub(1)));
            }
            if struck_shown {
                self.ask(Request::new(dialogs::STRUCK))?;
            }
            if wait {
                self.newcomers()?;
            }
            self.statement()?;
            if wait {
                self.ask(Request::new(WAIT))?;
                // The week's appointments for all humans, before the
                // turns: the week block queues code 0x88 behind the
                // autosave's when the appointments hold any, with the
                // preparation 5 or from day 42 (`FUN_006da3a9` at
                // 0x6da86a, `FUN_00762149`); the start dialog opens 25
                // with +0xd94 set (`FUN_0047c449`). Its option byte
                // `DAT_00b5d142` is taken at its default, 1.
                let due = self.state().records.as_ref().is_some_and(|r| {
                    (r.globals.preparation() == NORMAL_PREPARATION || r.globals.day() >= 42)
                        && !crate::transfers::appointments(r).is_empty()
                });
                if due {
                    self.ask(Request::with(APPOINTMENTS, Args::WeekStart))?;
                }
            }
            // The week start clears the turns' words, but not right after a
            // load (`FUN_0064e40f`'s `memset(&DAT_00b5cba4, 0, 10)` under
            // `DAT_00b5cc04 == 0`).
            if wait && let Some(records) = self.state().records.as_mut() {
                national::clear_turn_words(records);
            }
            // A week walked to its boundary plays its turns inside the
            // week's end, below; a game just loaded plays them first, as
            // the original's cycle does (its case 2 under the load's hold
            // skips the market's block and goes straight to them).
            let walked_week = wait && self.season(|s| s.day % WEEK_DAYS == 0).unwrap_or(true);
            wait = true;
            if !walked_week && !self.play_turns()? {
                return Ok(());
            }
            // The week's end stands at the week's boundary, not behind
            // the turn: the original's cycle gates the blocks on
            // `DAT_00b5cbd4 % 7 == 0` (`FUN_006da3a9`'s states 1, 2 and
            // the 4 below them). A game loaded in the middle of its week
            // — save "Toni", day 62 of the week from 56 — therefore runs
            // none of them on its saved day; its first week end, and its
            // next turn with the week's dialog 147 back at 63, came in
            // the trace of 7 Nov.
            let at_week_start = self.season(|s| s.day % WEEK_DAYS == 0).unwrap_or(true);
            let mut trials = Vec::new();
            // The week's end first rolls the market (`FUN_00405c5e`):
            // every entry takes its price for the new week and the mean
            // of them moves the market's index. A freshly loaded game
            // holds that roll back (`DAT_00b5cc04`, `CDiLoad`) until its
            // advance sales below clear the hold — the traced original
            // week end, running just after a load, rolled no market.
            if at_week_start {
                let mut guard = self.state();
                let state = &mut *guard;
                if let (Some(season), Some(records)) =
                    (state.season.as_mut(), state.records.as_mut())
                {
                    if !season.week_hold && !tournament_week(records) {
                        // The week's end looks first at its last day's
                        // matches (`FUN_006da3a9`'s case 2 polling
                        // `FUN_0062a325` on the day six on): each league
                        // playing then draws its pair for the doping
                        // control, the row going on to the betting
                        // shop's offer below. After a load the poll runs
                        // before the turn's screen, its draws from the
                        // seed the loader takes from `rand()`, so the
                        // replica's fresh seed stands for them.
                        let listed = crate::matches::list_day(
                            records,
                            &self.data.calendar,
                            season.day + 6,
                            &mut season.random,
                        );
                        let ahead = crate::matches::listed_row(records, &self.data.calendar, season.day + 6, &listed);
                        crate::matches::store_list(records, &ahead);
                        crate::matches::clear_first_scorers(records, &self.data.calendar, season.day + 6);
                        // In the 64th half week the clubs renew their
                        // staff's contracts and a human trainer's runs on
                        // or out (`FUN_00751c5c`), its news before the
                        // trials' ends.
                        if records.globals.half_weeks() == crate::staff_renewals::HALF_WEEK {
                            trials = crate::staff_renewals::renew(records, &self.data, &mut season.random);
                        }
                        // The clubs' week on the transfer market comes
                        // first (`FUN_0042958d`): last years weighed,
                        // retirements announced.
                        // Its youths poached from a human club are told
                        // (`FUN_006c41b1`'s `FUN_005f0556`), with the
                        // trials' ends below.
                        trials.extend(crate::transfer_week::week(records, &self.data.rules, &mut season.random));
                        // The human clubs' trials go on a week, or end
                        // (`FUN_0064e25b`), each man gone back told to
                        // his club below.
                        trials.extend(crate::youth::end_trials(records, &mut season.clubs, &self.data.world, false));
                        // It forgets the last friendlies more than six
                        // weeks gone (`FUN_0043539b`).
                        crate::friendly::forget_last_friendlies(records, season.day as i16);
                        // The week's negotiations and the court's day go
                        // into the human clubs' planners (`FUN_0072d850`).
                        crate::court::book_week(records);
                        // Each human club in turn (`FUN_0064e25b`'s loop):
                        // its men's intensities by the four buttons
                        // (`FUN_0074bd20`), its manager's image weighed
                        // (`FUN_00757da9`), its merchandise's week
                        // (`FUN_00614208`).
                        for (country, number) in crate::statistics::human_clubs(records) {
                            crate::training_day::reckon_intensities(records, (country, number));
                            crate::image::weigh(records, (country, number), &mut season.random);
                            crate::merchandise::week(
                                records,
                                &self.data.rules.merchandise,
                                (u16::from(country), number as u16),
                                &mut season.random,
                            );
                        }
                        crate::training_day::refresh_individual(records, &mut season.clubs, &self.data.world);
                        // The betting shop's offer on that day's league
                        // matches (`FUN_0078046d`), before the market.
                        crate::betting::make_offer(records, &ahead, &mut season.random);
                        // Its entries pushed to the floor of five euros
                        // tell their holders, behind the trials above.
                        trials.extend(crate::stock::roll_week(records, &mut season.random));
                        // The week's sales of the records standing
                        // (`FUN_0077d47c` → `FUN_0077c7f6`).
                        let today = i32::from(records.globals.day());
                        crate::presale::week(records, today, &mut season.random, &self.data.presale);
                    }
                }
            }
            // The trials' ends come up as the week's block posts them
            // (`FUN_0074d2b5`'s `FUN_005f1eaf`, the window waiting).
            self.day_events(trials)?;
            // The week's end opens the advance sales of each human club's
            // league matches of the next four weeks (`FUN_0064e40f` ->
            // `FUN_0077d4ea`), and a record just opened sells at once
            // (`FUN_0077c1d5`'s `FUN_0077bfbd`). The load's hold
            // (`DAT_00b5cc04`, `CDiLoad`) covers the market block above
            // and nothing after its clear: `FUN_0064e40f` clears the hold
            // right before the club loop that keeps forms and opens these
            // sales, so the traced original's first draw after `now
            // random` was here — one far match's percent, `FUN_0078ab55`
            // drawing below(2) and giving 1, one percent of a demand of
            // 18.8 thousand sold right away.
            let mut held = false;
            if at_week_start {
                let mut guard = self.state();
                let state = &mut *guard;
                if let (Some(season), Some(records)) =
                    (state.season.as_mut(), state.records.as_mut())
                {
                    held = season.week_hold;
                    // Every manager's turn flag (record +0x2128, the
                    // original's `FUN_006a5b81(0)`) goes back to nought
                    // for the new week (`FUN_0064e40f`'s loop over the
                    // managers, skipped under the load's hold like all
                    // before it); the day's news reads the nought before
                    // the scarves window, and the turn sets it again.
                    // The rolling autosaves: the week's end writes them
                    // right before it clears the load's hold, so the week
                    // a game was loaded in keeps none (`FUN_0064e40f` →
                    // `FUN_006ecfeb`).
                    if !held {
                        // The leagues' best men at every position, before
                        // the managers' loop (`FUN_0064e40f`'s
                        // `FUN_0072582e`).
                        crate::league_best::week_start(records);
                        for manager in records.managers.iter_mut() {
                            manager.put::<u32>(Self::TURN_FLAG, 0);
                        }
                        // The autosave and every save of the turns load
                        // into the week's turns again.
                        crate::load::mark_resume(records, false);
                        crate::career::write_notes(records, &season.job_notes);
                        self.autosave(records, season.day / WEEK_DAYS);
                    }
                    season.week_hold = false;
                }
            }
            // Then it posts the humans' turns (`FUN_006c0102` with 100,
            // 0x65 and 0xc1) and waits for each to end (`FUN_006c0b0a`,
            // the turn setting its request's +0x14): behind the market's
            // roll and the week's sales, so a turn sees the new week's
            // prices, and before the forms are kept. The dressing room a
            // manager without a club opens his turn in draws as it opens
            // (`CUmkleide::FUN_005b0c12`), between the week's sales and
            // the clubs' staff hires below.
            if walked_week && !self.play_turns()? {
                return Ok(());
            }
            if at_week_start {
                let mut guard = self.state();
                let state = &mut *guard;
                if let (Some(season), Some(records)) =
                    (state.season.as_mut(), state.records.as_mut())
                {
                    let today = season.day as i32;
                    // The human clubs' players keep their forms for the
                    // trend (`FUN_007863d0`), and each human manager a
                    // copy of his club's money (`FUN_0078605e`), as the
                    // week ends (`FUN_0064e40f`).
                    crate::season::keep_forms(records, &mut season.clubs, &self.data.world);
                    crate::settlement::keep_club_money(records);
                    // A closing tournament's week turns in `FUN_0064eba4`,
                    // which moves no article's sales on.
                    let tournament = tournament_week(records);
                    for club in crate::statistics::human_clubs(records) {
                        // The week's book of gained and lost abilities
                        // ends with the week (`FUN_0064e40f`'s
                        // `FUN_006436b3`, right before the advance
                        // sales); what the days below record shows at the
                        // next boundary, before this clears it again.
                        let slot = records
                            .team(u16::from(club.0), club.1 as u16)
                            .map_or(0, |t| t.human());
                        records.clear_abilities_week(slot);
                        // Its articles' sales move a week on
                        // (`FUN_006141c0`), after the turns.
                        if !tournament {
                            crate::merchandise::week_end(records, (u16::from(club.0), club.1 as u16));
                        }
                        crate::presale::week_end(
                            records,
                            &self.data.calendar,
                            club,
                            today,
                            &mut season.random,
                            &self.data.presale,
                        );
                        // The week's big sale is forgotten
                        // (`FUN_0064e40f`'s `FUN_0069fd5a(0, 0)`).
                        if let Some(extra) = usize::from(slot).checked_sub(1).and_then(|s| records.extras.get_mut(s)) {
                            extra.set_big_sale([0, 0]);
                        }
                    }
                    // No club lines up here: `FUN_0064e40f`'s own
                    // `FUN_0042a76e` serves only a national coach's
                    // opponent. A computer club lines up after each of its
                    // matches (`FUN_00710893`) and again before the next
                    // kick-off ([`crate::sim::line_up_row`]), so one without
                    // a match keeps its eleven all week.
                    // The friendlies' offers are drawn anew for the next
                    // turns, but not after a load (`FUN_0064e40f`).
                    if !held {
                        season.opponents.clear();
                    }
                }
            }
            // The careers ended in the turns end before the week does
            // (`FUN_006c5190`), and the highscores show them (its event
            // 0xb0) — unless no human is left: then the game ends as "Spiel
            // beenden" ends it, by its flag 4, before the event shows.
            let (ended, left) = if at_week_start {
                self.careers_end()
            } else {
                (false, true)
            };
            if !left {
                return Err(Gone);
            }
            if ended {
                self.ask(Request::new(HIGH_SCORES))?;
            }
            // The week's end books what the managers gave to other
            // humans' clubs with the recipients' other income, and
            // empties the week's store so its givers may give again
            // (`FUN_006eeda7`).
            if at_week_start {
                let mut guard = self.state();
                let state = &mut *guard;
                if let (Some(season), Some(records)) =
                    (state.season.as_mut(), state.records.as_mut())
                {
                    crate::finances::book_donations(records, &mut season.donations);
                    // The clubs fill their empty posts, a club its human
                    // left among them (`FUN_006c26e5`).
                    crate::staff_hires::week(records, &mut season.job_notes, &mut season.random);
                }
            }
            self.season(|s| s.before_match = false);
            let Some(week) = self.season(|s| self.start_week(s)) else {
                return Ok(());
            };
            self.ask(Request::new(week))?;
            // Days until the week's boundary: seven for a week that
            // opened at one, and the rest of its own week for a loaded
            // game standing mid-week — the `start` flag below fires on
            // `day % 7 == 0`, where the turns begin again.
            loop {
                // The day walked; its booked open day's dialog comes up in
                // the walk's middle, once the day's training is done and
                // before the friendlies and the news (`open_events_on`
                // below): the traced original showed it right after the
                // training's last draw.
                let walked = self.season(|s| s.day).unwrap_or(0);
                let mut slots = None;
                let mut posted = Vec::new();
                let mut paper = None;
                {
                    let mut guard = self.state();
                    let state = &mut *guard;
                    if let Some(season) = state.season.as_mut() {
                        // The day's match list is drawn before the human
                        // clubs' day (`FUN_006da3a9`'s case 3,
                        // `FUN_0062a325(day)` into `0x1baf714`), each
                        // league playing drawing its doping pair; once the
                        // day's routine is done it is drawn again, and the
                        // matches take that second list.
                        if let Some(records) = state.records.as_mut() {
                            let (listed, mut row) =
                                crate::matches::list_day_row(records, &self.data.calendar, season.day, &mut season.random);
                            row.splice(0..0, crate::matches::listed_row(records, &self.data.calendar, season.day, &listed));
                            crate::matches::store_list(records, &row);
                            crate::matches::clear_first_scorers(records, &self.data.calendar, season.day);
                        }
                        // The human clubs' day starts it (`FUN_0064f981`):
                        // on the second weekday the computer clubs'
                        // own week first, then the event gates, then
                        // the day's ticket sales.
                        let today = season.day as i32;
                        if today % 7 == 1 {
                            // The bulk draws from the shared dice, so
                            // its draws come in the original's order
                            // (`FUN_0074ca91`).
                            if let Some(records) = state.records.as_mut() {
                                crate::computer_training::week(
                                    records,
                                    &self.data.rules.computer_training,
                                    &self.data.rules.training,
                                    season.date(),
                                    &mut season.random,
                                );
                            }
                        }
                        let month_first = chrono::Datelike::day(&season.date()) == 1;
                        let gates = crate::human_day::event_slots(
                            &mut season.random,
                            (today % 7) as i16,
                            month_first,
                            state.records.as_mut(),
                            &mut posted,
                        );
                        slots = Some(gates);
                        // Over the first six weeks the season tickets sell
                        // and the perimeter boards are let: the original's
                        // day takes both straight after the weekday rolls
                        // (`FUN_006da3a9` hands `FUN_0064f981` the half
                        // weeks below 12; its `FUN_0071ba15` per played
                        // country follows the four event slots at 0x64fa8f,
                        // the clubs' board letting at 0x64ffc8 with it),
                        // ahead of the day's news and training.
                        if let Some(records) = state.records.as_mut() {
                            if records.globals.half_weeks() < PRESEASON_HALF_WEEKS {
                                crate::tickets::season_ticket_day(records, &self.data.calendar, &mut season.random);
                                crate::human_day::let_boards(records, today, &mut season.random);
                            }
                        }
                        if let Some(records) = state.records.as_mut() {
                            // The dated private lives run their day just
                            // before the headline (`FUN_005f0428` in
                            // `FUN_0064f981`): a page whose newest
                            // booking lies wholly in the past is spent,
                            // today's booked weddings marry the man and
                            // go out, and today's booked births are born,
                            // posted and taken out of the list again.
                            let booked = crate::bookings::today(records);
                            crate::bookings::drop_past(records, booked);
                            for id in crate::bookings::todays(records, booked, crate::bookings::WEDDING) {
                                crate::news::wedding(records, id);
                                crate::bookings::unbook(records, id, booked, crate::bookings::WEDDING);
                            }
                            for id in crate::bookings::todays(records, booked, crate::bookings::BIRTH) {
                                crate::news::born(records, id, &mut posted, &mut season.random);
                                crate::bookings::unbook(records, id, booked, crate::bookings::BIRTH);
                            }
                            // The day's headline goes to the paper
                            // before its events (`FUN_0078a0f5`); it
                            // draws nothing. What it published stands
                            // for the day's paper: the post of the page
                            // (`FUN_006505fb(0x100, 1, 1)`) comes
                            // between the list append and the clear.
                            paper = season.headlines.publish(records);
                            crate::presale::day(records, today, &mut season.random, &self.data.presale);
                            // The week's first day starts with the men's
                            // extra shifts and youth rounds and the
                            // week's slips settled, before the day's loop
                            // (`FUN_00747144`, `FUN_00786285`).
                            if today % 7 == 0 {
                                // The humans are judged on their standing
                                // just before (`FUN_00752812` on the even
                                // half weeks); it draws nothing.
                                if records.globals.half_weeks() % 2 == 0 {
                                    season.skills_raised = crate::judging::week(records, &self.data);
                                }
                                // The week's units counted so far become
                                // last week's (`FUN_0074e870` in the half
                                // week's tick, after the day's dump).
                                crate::training_day::roll_week_units(records);
                                crate::training_day::week_start(
                                    records,
                                    &self.data.rules.discipline.mood,
                                    &mut season.random,
                                );
                            }
                            // The day's training at the human clubs
                            // follows the sales (`FUN_00749508`).
                            let date = season.date();
                            crate::training_day::day(
                                records,
                                &mut season.clubs,
                                &self.data.world,
                                today,
                                date,
                                (
                                    &self.data.rules.discipline.mood,
                                    &self.data.rules.medical,
                                    &self.data.rules.league,
                                    &self.data.rules.individual,
                                    &self.data.rules.year,
                                ),
                                &mut season.recent_events,
                                &mut posted,
                                &mut season.random,
                            );
                        }
                    }
                }
                // The day's paper: the start dialog opens `CZeitung`
                // when it takes the post (case 0x100, `FUN_005d83ef`),
                // only while the options' paper byte stands on; the
                // queue's clear would follow its close, so the
                // published item stands on the page till then.
                if let Some(item) = paper.take().filter(|_| {
                    self.state().records.as_ref().is_some_and(|r| {
                        r.globals.game_options().get(NEWSPAPER_SWITCH).copied() == Some(1)
                    })
                }) {
                    self.season(|s| s.newspaper = Some(item));
                    self.ask(Request::new(dialogs::NEWSPAPER))?;
                }
                // The winter break's development comes up first, posted
                // at the half week's tick (`FUN_0040f99c(1)`, event 0xca).
                if self.season(|s| std::mem::take(&mut s.winter_due)).unwrap_or(false) {
                    self.ask(Request::new(DEVELOPMENT))?;
                }
                // The training's events come up as they happen, before
                // the booked ones (`FUN_005ef5cb`, event 0xfc).
                self.day_events(posted)?;
                self.open_events_on(walked)?;
                // The day's talks and the planners' appointments follow
                // the human clubs' training and the day's events
                // (`FUN_0064f981` 0x650285 `FUN_0076cb3e`, 0x650295
                // `FUN_0072fd53`), before the friendlies.
                self.appointments()?;
                // What the week's board elections put in the news
                // stands before the day's news.
                let mut election_news: Vec<crate::event_text::Posted> = Vec::new();
                // The betting shop's report of the matchday just paid
                // opens for every human the settlement marked a section
                // for (`FUN_0077f1b8` kind 1), on the half week the
                // settlement ran.
                if walked % 7 == 0 {
                    let report = {
                        let mut guard = self.state();
                        let state = &mut *guard;
                        match (state.records.as_ref(), state.season.as_ref()) {
                            (Some(records), Some(season)) => (0..season.managers.len())
                                .filter(|&m| season.managers[m].club.is_some())
                                .filter_map(|m| {
                                    records
                                        .human_slot(m)
                                        .filter(|&h| crate::betting::report_open(records, h))
                                        .map(|_| m)
                                })
                                .collect::<Vec<usize>>(),
                            _ => Vec::new(),
                        }
                    };
                    for manager in report {
                        self.season(|s| s.current = manager);
                        self.ask(Request::with(BET_REPORT, Args::None))?;
                    }
                    if let Some(records) = self.state().records.as_mut() {
                        crate::betting::clear_report(records);
                    }
                    // Then the week's board elections, the state
                    // machine's week case 2 in its own order: the
                    // humans' own clubs first, the run ending with the
                    // first election that comes (`FUN_00779571`), and
                    // the listed clubs' all together on the half week
                    // 31 (`FUN_00779a35`).  Each election ends with its
                    // dialog (the event 0x123 it posts, 438): the
                    // counts it ran wait in the season.
                    let mut polls = Vec::new();
                    {
                        let mut guard = self.state();
                        let state = &mut *guard;
                        if let (Some(records), Some(season)) =
                            (state.records.as_mut(), state.season.as_mut())
                        {
                            let own = crate::board_election::own_club(records, &mut season.random);
                            let listed = crate::board_election::listed(records, &mut season.random);
                            for mut ballot in own.into_iter().chain(listed) {
                                election_news.append(&mut ballot.posted);
                                polls.push(ballot.poll);
                            }
                        }
                    }
                    for poll in polls {
                        self.season(|s| s.ballot = Some(poll));
                        self.ask(Request::with(BOARD_ELECTION, Args::None))?;
                    }
                    self.season(|s| s.ballot = None);
                }
                // The marketing man's offer of a new kind of fan article
                // opens with the day's news, before its sales: the
                // week's block puts the proposal in the club's range
                // (`FUN_0064e25b` in the state machine's week case 2) and
                // the day's news step opens the window over it
                // (`FUN_0064f981`'s club loop at 0x6503a3, `CMyStartDialog`
                // and its 371) — the same day, with the human club's sales
                // drawn right after the window closes. Its OK takes the
                // kind into the range (`FUN_00610ed0`), and either answer
                // ends the offer; the scarves window behind it waits.
                if let Some(offer) = self.merch_offer() {
                    let took = matches!(self.ask(Request::new(MERCH_OFFER))?, Reply::Ok);
                    self.merch_answer(offer, took);
                }
                // Behind the offer waits the scarves window
                // (`FUN_00650b84`, right after the offer's write-back):
                // on the season's 84th half week, with the manager's
                // turn flag (record +0x2128) still nought — the week's
                // end noughts it again, so his week's first news
                // brings the window — and his club running no fan
                // article agency (club +0x5a9) and still having a free
                // place in its range (`FUN_00610df3` below forty). Its
                // OK orders the scarves and writes the range back
                // (`FUN_0061412d`); its break discards the sliders'
                // orders, and it ends no offer.
                if self.scarves_wait() {
                    self.ask(Request::new(SCARVES))?;
                }
                self.scarves_turned();
                let mut tables = Vec::new();
                let mut reported = Vec::new();
                let mut controls = Vec::new();
                let mut notices = Vec::new();
                let mut cups = None;
                let mut european_cups = None;
                let mut news = Vec::new();
                let mut news_controls = Vec::new();
                let mut fine_questions = Vec::new();
                let mut walk = None;
                let mut day_after = false;
                let mut ranked = false;
                let mut listed_sides = Vec::new();
                {
                    let mut guard = self.state();
                    let state = &mut *guard;
                    if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) {
                        let today = walked as i32;
                        // The day's friendlies and tournaments
                        // (`FUN_007615bb`): a Turnier's draw and its
                        // results come up for the humans taking part
                        // where the option shows them (`DAT_00b5d14f`,
                        // events 0x9f and 0xa0).
                        let shown = crate::exhibition::play_day(&self.data, records, today as i16, &mut season.random);
                        if records.globals.get::<u8>(TOURNAMENT_SCREENS) == 1 {
                            let drawn = shown.drawn.into_iter().map(|id| (dialogs::TOURNAMENT_DRAW, id));
                            let results = shown.results.into_iter().map(|id| (dialogs::TOURNAMENT_RESULT, id));
                            let halls = shown.halls.iter().map(|h| (dialogs::HALL_RESULT, h.id));
                            season.tournament_screens.extend(drawn.chain(results).chain(halls));
                            season.halls.extend(shown.halls);
                        }
                        // The day's news: `FUN_0064f981`'s second club
                        // loop, after the friendlies.
                        // What it tells comes up before the day's
                        // matches (`FUN_005f1eaf`, the window waiting).
                        if let Some(gates) = &slots {
                            news = crate::training_day::news(
                                records,
                                today,
                                gates,
                                &mut season.recent_events,
                                &self.data.rules.first_season,
                                &self.data.rules.league,
                                &self.data.rules.discipline.mood,
                                &self.data.rules.medical,
                                &self.data.calendar,
                                &self.data.world.nation_kinds,
                                &|club| crate::training_day::units_today(&season.clubs, &self.data.world, club, today),
                                (&mut season.reported, &mut news_controls, &mut fine_questions),
                                &mut season.random,
                                // Each human club's sales day comes right
                                // after its own news, before the next
                                // club's (`FUN_0064f981` 0x6503a3).
                                &mut |records, club, random| {
                                    crate::merchandise::sales_day(
                                        records,
                                        &self.data.rules.merchandise,
                                        &self.data.rules.league,
                                        club,
                                        today.rem_euclid(7) as i16,
                                        random,
                                    )
                                },
                            );
                        }
                        // The day's league games, behind its routine and
                        // on its own day: where the original lets its
                        // clubs play them on the pitch, the replica scores
                        // them into the league blocks and their clubs'
                        // records — the human's game among them, its 3D
                        // match being out of the replica's scope. The
                        // routine done, the day's list is drawn again and
                        // played (`FUN_0062a325(day)`, `FUN_00710839` when
                        // it holds any): its marks are the doping pairs
                        // the matches take. Between the two lists the
                        // original marks its load to go on in the
                        // matches, so a dump or a save from here on
                        // carries 0x3e6.
                        crate::load::mark_resume(records, true);
                        let (listed, nations) =
                            crate::matches::list_day_row(records, &self.data.calendar, season.day, &mut season.random);
                        let mut row = crate::matches::listed_row(records, &self.data.calendar, season.day, &listed);
                        row.extend(nations.iter().cloned());
                        crate::matches::store_list(records, &row);
                        // The last information before the humans'
                        // matches is taken as they stand before the
                        // first is played (`FUN_006ef296`'s records,
                        // `FUN_006fa448`), the crowd once they are.
                        let fixtures = crate::matches::human_fixtures(
                            records,
                            &self.data.world,
                            &self.data.calendar,
                            season.day,
                        );
                        let pages = if crate::prematch::live(records, season.day) {
                            crate::prematch::pages(records, &self.data, season, &fixtures)
                        } else {
                            Vec::new()
                        };
                        // The breaks at half time likewise, one for
                        // each human side (`FUN_0064987a`).
                        let breaks = crate::halftime::breaks(records, season.day, &fixtures);
                        // The match screen's matches likewise, where the
                        // display shows them (`FUN_006f3b7a`).
                        let live = if crate::prematch::live(records, season.day) && crate::live::shown(records) {
                            crate::live::before(records, &fixtures)
                        } else {
                            Vec::new()
                        };
                        // Its sidebar's tables as the day finds them.
                        let walked = if live.is_empty() {
                            Vec::new()
                        } else {
                            crate::matches::walked_leagues(records, &self.data.calendar, season.day, &listed)
                        };
                        let live = (crate::live::LiveDay::before(records, &live, &walked), live);
                        // A camp booked before the match works on
                        // each side as the day's matches begin, home
                        // first (`FUN_006ef296`'s `FUN_0059a2ea`).
                        for (sides, _) in &fixtures {
                            for &side in sides {
                                crate::training_day::camp_before_match(
                                    records,
                                    &mut season.clubs,
                                    &self.data.world,
                                    side,
                                    &self.data.rules.discipline.mood,
                                    &mut season.random,
                                );
                            }
                        }
                        walk = Some((listed, nations, pages, breaks, live));
                    }
                }
                // The national cup's final day tells how its two finalists
                // got there: the laid row's first final-round pairing at a
                // human club's cup opens the dialog, for that cup's country
                // and once for the day, before the walk's kick-off events
                // follow (`FUN_006e37b4` in `FUN_00710839`, `FUN_006505fb`
                // waiting for it; the mode's final row start is read out of
                // the laid kind's six low bits, which modes starting it
                // beyond those bits never match).
                let finalist = {
                    let state = self.state();
                    match (state.records.as_ref(), state.season.as_ref()) {
                        (Some(records), Some(season)) => {
                            crate::cup_results::road_to_final(records, &self.data.calendar, season.day)
                        }
                        _ => None,
                    }
                };
                if let Some(country) = finalist {
                    self.ask(Request::with(ROAD_TO_FINAL, Args::RoadToFinal(country)))?;
                }
                // The elections' vote news stands first among the day's
                // news: the week case 2 posts it (`FUN_007305df` in
                // `FUN_00779571`, `FUN_00779a35`) before the day's news
                // step.
                news.splice(0..0, election_news);
                // The national coaches' turns before their matches come
                // in the matches' walk, before any is played (`FUN_006ef296`
                // posting event 0xc0).
                if !self.national_match_turns()? {
                    return Ok(());
                }
                // The human clubs' team meetings come in the walk's
                // kick-off loop (event 0xc5), behind the national turns.
                if !self.team_meetings()? {
                    return Ok(());
                }
                {
                    let mut guard = self.state();
                    let state = &mut *guard;
                    if let (Some(season), Some(records), Some((listed, nations, mut pages, mut breaks, (mut live_day, mut live)))) =
                        (state.season.as_mut(), state.records.as_mut(), walk.take())
                    {
                        let mut played = crate::matches::play_day(records, &self.data, season, &listed, nations);
                        news.append(&mut played.posted);
                        notices = std::mem::take(&mut played.notices);
                        crate::prematch::crowds(&mut pages, &played.faced);
                        season.prematch = pages;
                        crate::halftime::scores(&mut breaks, &played.faced);
                        crate::halftime::halves(&mut breaks, &played.logs);
                        season.halftime = breaks;
                        season.halftime_at = 0;
                        crate::live::after(&mut live, &played.logs, &played.faced);
                        if !live.is_empty() {
                            live_day.row = std::mem::take(&mut played.logs);
                        }
                        season.live = live;
                        season.live_minute = 0;
                        season.live_day = live_day;
                        // The matchday's end lists the leagues for
                        // the table after it (`FUN_007108d3`'s
                        // `FUN_00729216`), once the results stand.
                        tables = crate::matches::tables_after(records, &played.leagues);
                        // The reports of the humans' matches stand
                        // written (`FUN_00550f29`); the Spielbericht
                        // follows from the season's 42nd day, before
                        // it only with a full preparation
                        // (`FUN_006ef262`, event 0xce), and only with
                        // the game's switch for it on (`FUN_00551818`).
                        if reports_shown(records, season.day) {
                            reported = played.reported.clone();
                        }
                        // The doping controls of the humans' clubs
                        // (event 0xcb each, `FUN_005dae5f`).
                        controls = played.controls.clone();
                        // The day's European rounds and those drawn
                        // behind them on a page of their own
                        // (`FUN_0062dfa3`, its own event 0xc9), then the
                        // national cups' (`FUN_0062eac3`).
                        european_cups = crate::cup_results::europe(records, &self.data.calendar, season.day);
                        // Both only on a day whose list held a match:
                        // the matchday's end runs then alone
                        // (`FUN_006da3a9` calls `FUN_00710839` when
                        // `FUN_0062a325` counts any), so a cup's replay
                        // day with no replay due draws no round anew.
                        if played.listed {
                            cups = crate::cup_results::day(records, &self.data.calendar, season.day, &mut season.random);
                            // The play-offs of the relegation stand up
                            // on a league's last matchday (the same
                            // `FUN_0062eac3`'s `FUN_0062e8fb`), before
                            // the clubs note those days as their next
                            // matches.
                            crate::promotion::set_up(records, &self.data.calendar, season.day, &mut season.random);
                        }
                        // The lots of the countries of eight clubs and
                        // the clubs' next matches wait behind the cup
                        // pages: each page's event (`FUN_006505fb(0xc9)`
                        // at the end of `FUN_0062dfa3` and of
                        // `FUN_0062eac3`) is dispatched and waited on
                        // there (`FUN_006c03ba` → `FUN_006c0b0a`), so
                        // its draw window rolls its order before
                        // `FUN_0062ea8b` and `FUN_0062c74b` draw.
                        day_after = true;
                        ranked = played.ranked;
                        listed_sides = std::mem::take(&mut played.sides);
                        // The interview after a human's match
                        // (`FUN_007108d3`'s tail): its fixtures stand
                        // here, but whether one of them is due is only
                        // asked behind the day's windows and the clubs'
                        // next matches (`FUN_00660a72` last).
                        let mut fixtures = crate::interview::fixtures(records, &played.leagues);
                        for f in &mut fixtures {
                            f.engine = played.walked.contains(&f.sides);
                        }
                        fixtures.extend(played.cups.iter().copied());
                        season.interview_fixtures = fixtures;
                    }
                }
                // The club's report of its team meeting (the alert 380,
                // `FUN_005141c9`'s tail): the kick-off loop drew one
                // line per meeting; it comes up behind the day's walk,
                // before the match's own windows.
                for notice in notices {
                    self.ask(Request::with(NOTICE, Args::Text(notice)))?;
                }
                self.day_events(news)?;
                // A reported club's positive control (event 0xcb from
                // `FUN_005db227`), posted in the day's news.
                for control in news_controls {
                    self.ask(Request::with(DOPING_CONTROL, Args::Doping(control)))?;
                }
                // A man seen eating too much (the food news' case 4,
                // `FUN_005f29bc` kind 1): the window of `CEreignisFrage`
                // waits for the club's manager and his row; its OK leaves
                // the answer at nought, the first row.
                // A man's salary dispute (`FUN_0060aa05`) comes up in the
                // same window, "Ereignis" and his manager's name put in the
                // week's message; the window sends back the answer and the
                // reaction it drew.
                for asked in fine_questions {
                    match asked {
                        crate::fine_question::Asked::Fine(q) => {
                            let row = match self.ask(Request::with(EVENT_QUESTION, Args::EventQuestion(q)))? {
                                Reply::Choice(row) => row,
                                _ => 0,
                            };
                            if let Some(records) = self.state().records.as_mut() {
                                crate::fine_question::answer(records, &q, row);
                            }
                        }
                        crate::fine_question::Asked::Salary(d) => {
                            {
                                let mut guard = self.state();
                                let state = &mut *guard;
                                if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_ref())
                                    && let Some(n) = (0..season.managers.len()).find(|&n| records.human_slot(n) == Some(d.manager))
                                {
                                    season.current = n;
                                    season.planner_message =
                                        Some((crate::salary_dispute::MESSAGE, season.managers[n].last_name.clone()));
                                }
                            }
                            let reply = match self.ask(Request::with(EVENT_QUESTION, Args::SalaryQuestion(d)))? {
                                Reply::Choice(reply) => reply,
                                _ => 0,
                            };
                            let answer = crate::salary_dispute::Answer::from_reply(reply);
                            if let Some(records) = self.state().records.as_mut() {
                                d.answer(records, &self.data.rules.discipline.mood, answer);
                            }
                        }
                    }
                }
                // The matches' dialogs come up as `FUN_00710839` posts
                // them, on the day they are played, before the youth
                // leagues and the world's day move it on.
                // The last information before the match (event 0x74,
                // `FUN_004cb878`): a page for each human club's match.
                if self.state().season.as_ref().is_some_and(|s| !s.prematch.is_empty()) {
                    self.ask(Request::new(PREMATCH))?;
                    if let Some(season) = self.state().season.as_mut() {
                        season.prematch.clear();
                    }
                }
                // The match screen's first half (dialog 203), where the
                // display shows the day's matches: it stands at the
                // 45th minute for the breaks and plays on behind them.
                let live = self.state().season.as_ref().is_some_and(|s| !s.live.is_empty());
                if live {
                    self.ask(Request::new(MATCH_SCREEN))?;
                }
                // Half time of each human side's match (event 0xb6,
                // `FUN_0064a816`): the break and its tactics, each
                // answering which comes next, until one is done; then
                // the talk, whose line OK keeps.
                let breaks = self.state().season.as_ref().map_or(0, |s| s.halftime.len());
                for at in 0..breaks {
                    self.season(|s| s.halftime_at = at);
                    let mut next = HALFTIME;
                    loop {
                        next = match self.ask(Request::new(next))? {
                            Reply::Choice(crate::halftime::TO_BREAK) => HALFTIME,
                            Reply::Choice(crate::halftime::TO_TACTICS) => HALFTIME_TACTICS,
                            _ => break,
                        };
                    }
                    if let Reply::Choice(talk) = self.ask(Request::new(HALFTIME_TALK))? {
                        self.season(|s| {
                            if let Some(b) = s.halftime.get_mut(at) {
                                b.talk = u8::try_from(talk).unwrap_or(0);
                            }
                        });
                    }
                }
                if live {
                    self.ask(Request::new(MATCH_SCREEN))?;
                    self.season(|s| {
                        s.live.clear();
                        s.live_day = Default::default();
                    });
                }
                // The doping control's results (event 0xcb, dialog 41),
                // one for each human club tested.
                for control in controls {
                    self.ask(Request::with(DOPING_CONTROL, Args::Doping(control)))?;
                }
                // The trainer's interview on the day's league match
                // (dialog 444, `FUN_0072853d` posting it at the
                // settlement with the wait flag): the settlement rolled
                // its four sections; the dialog asks the human's two.
                if self.state().season.as_ref().is_some_and(|s| s.sukint.is_some()) {
                    self.ask(Request::new(SUKINTERVIEW))?;
                    if let Some(season) = self.state().season.as_mut() {
                        season.sukint = None;
                    }
                }
                // The match report first (event 0xce), its clubs' crests
                // to step between them.
                if !reported.is_empty() {
                    let mut clubs = [(0, 0); 4];
                    for (slot, &club) in clubs.iter_mut().zip(&reported) {
                        *slot = club;
                    }
                    let count = reported.len().min(clubs.len()) as u8;
                    self.ask(Request::with(MATCH_REPORT, Args::Reports { clubs, count }))?;
                }
                // The table after the matchday, its leagues one by one
                // (event 200, `FUN_00729370`).
                if !tables.is_empty() {
                    let mut leagues = [(0, 0); crate::matches::TABLES_MOST];
                    for (slot, &league) in leagues.iter_mut().zip(&tables) {
                        *slot = league;
                    }
                    let count = tables.len() as u8;
                    self.ask(Request::with(TABLES_AFTER, Args::Tables { leagues, count }))?;
                }
                // The cup results behind it (event 0xc9, `FUN_0052b2bf`),
                // the European cups' first.
                if let Some(cups) = european_cups {
                    self.ask(Request::with(CUP_RESULTS, Args::CupResults(cups)))?;
                }
                if let Some(cups) = cups {
                    self.ask(Request::with(CUP_RESULTS, Args::CupResults(cups)))?;
                }
                // Behind the results (`FUN_0052b2bf`'s loop over the
                // prize block entries at `0xa3b4f8` after the 161 page):
                // a human's own club of a played cup's country opens its
                // money dialog — 120 while the entry's two shorts are
                // empty, else 341. The replica reads those shorts as the
                // club's set next-round prizes, its first two records.
                let mut prizes = Vec::new();
                if let Some(day) = cups {
                    let state = self.state();
                    if let Some(records) = state.records.as_ref() {
                        for slot in 0..crate::cup_results::SLOTS {
                            if day.results[slot] < 0 {
                                continue;
                            }
                            let country = u8::try_from(records.countries.slot_country(slot + 1))
                                .unwrap_or_default();
                            for (c, number) in crate::statistics::human_clubs(records) {
                                if c != country {
                                    continue;
                                }
                                let team = records.team(u16::from(country), u16::try_from(number).unwrap_or(0));
                                let at = |c: usize| c + crate::finances::CLUB_TO_TEAM;
                                let set = team.is_some_and(|t| {
                                    t.get::<i16>(at(0x49e)) != 0 || t.get::<i16>(at(0x4a0)) != 0
                                });
                                prizes.push((slot as u8, country, number, day.results[slot], set));
                            }
                        }
                    }
                }
                for (slot, country, number, round, bonus) in prizes {
                    let id = if bonus { CUP_BONUS } else { CUP_PRIZES };
                    self.ask(Request::with(
                        id,
                        Args::CupPrizes { slot, country, number, round, bonus },
                    ))?;
                }
                // Behind the pages (`FUN_007108d3` after `FUN_0062eac3`
                // and `FUN_0062f34f`): the countries of eight clubs not
                // played draw their matchday by lots (`FUN_0062ea8b`),
                // then the clubs note their next matches anew
                // (`FUN_0062c74b`'s `FUN_0062bfc9`), a cup tie among
                // them opening its sales record.
                if day_after {
                    let mut guard = self.state();
                    let state = &mut *guard;
                    if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) {
                        // The internationals' turn comes first
                        // (`FUN_0062f34f`): behind the qualifiers' last
                        // matchday the tournament is drawn.
                        crate::national::tournament_day(records, &self.data, season.day, &mut season.random);
                        crate::abroad_day::lots(records, &self.data.calendar, season.day, &mut season.random);
                        // The club ranking afresh (`FUN_007255ec`), on
                        // a day of a league, cup or European game.
                        if ranked {
                            crate::club_ranking::rebuild(records);
                        }
                        crate::year::note_next_matches(records, &self.data, season.day, &mut season.random);
                        crate::year::load_next_opponents(records, &listed_sides, &mut season.random);
                        crate::year::rebook_fixtures(records, &self.data.calendar);
                    }
                }
                // Only behind those windows — the cup draw window they
                // opened rolled its order there — is an interview due (`FUN_00660a72`):
                // the first match that draws one, its questions read anew
                // from the file.
                {
                    let mut guard = self.state();
                    let state = &mut *guard;
                    if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_ref())
                        && let Some(due) = crate::interview::due(
                            records,
                            std::mem::take(&mut season.interview_fixtures).as_slice(),
                            &mut season.random,
                        )
                    {
                        season.interview = crate::interview::Interview::begin(
                            records,
                            &self.data.rules,
                            a3_files::interview::load(&self.data.dir),
                            due,
                            &mut season.interview_recent,
                            &mut season.random,
                        );
                    }
                }
                // The interview behind it (event 0x126, dialog 383): the
                // dialog plays it through; the reporter keeps his mood.
                if self.state().season.as_ref().is_some_and(|s| s.interview.is_some()) {
                    self.ask(Request::new(INTERVIEW))?;
                    let mut guard = self.state();
                    let state = &mut *guard;
                    if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut())
                        && let Some(interview) = season.interview.take()
                    {
                        interview.finish(records);
                    }
                }
                let week_start = {
                    let mut guard = self.state();
                    let state = &mut *guard;
                    state.season.as_mut().map(|season| {
                        let today = walked as i32;
                        if let Some(records) = state.records.as_mut() {
                            // The youth leagues play behind the matches
                            // (`FUN_0062a959`), the nations their owed
                            // international dates on the weekdays 3 and
                            // 6 (`FUN_006bd980`).
                            crate::youth_league::play_day(
                                records,
                                &self.data.calendar,
                                season.day,
                                &mut season.random,
                            );
                            crate::internationals::play_day(
                                records,
                                today,
                                &mut season.random,
                            );
                            // The day of the world closes it
                            // (`FUN_006504b6` with the weekday); the
                            // original's job steps stand between,
                            // unported.
                            crate::world_day::day(
                                records,
                                today.rem_euclid(7),
                                &self.data.rules.discipline.mood,
                                &self.data.rules.league,
                                &mut season.random,
                            );
                        }
                        // The followed clubs stand as the day left their
                        // records; only a new game, which keeps none yet,
                        // passes its day on the replica's own model.
                        match state.records.as_ref() {
                            Some(records) => season.follow_records(records, &self.data),
                            None => season.pass_day(),
                        }
                        season.day += 1;
                        // The half week ticks as the new day begins
                        // (`FUN_006da3a9`'s state 4, right behind the
                        // world's day that moved the date on): before the
                        // week's start and the day's list, the betting
                        // shop redrawing on every second; the winter
                        // break develops the players at its 56th, whose
                        // report comes up in that day's morning.
                        if let Some(records) = state.records.as_mut() {
                            let before = records.globals.half_weeks();
                            if let Some(report) =
                                crate::development::half_week(records, season.day as i32, &mut season.random)
                            {
                                season.winter_due = !report.is_empty();
                                season.development = report;
                            }
                            // The exam's half week, behind the betting
                            // shop's redraw and the steps before it in
                            // `FUN_006da3a9` (none else on 0x3c draws):
                            // the file is read as it comes, like the
                            // original's `fopen` in `FUN_004a5fc7`.
                            if before < crate::exam::HALF_WEEK
                                && records.globals.half_weeks() == crate::exam::HALF_WEEK
                            {
                                let counts = a3_files::fort::load(&self.data.dir).map(|f| f.counts);
                                season.exam = crate::exam::half_week(records, counts, &mut season.random);
                            }
                            // The association's verdict on the licences
                            // and the season's articles taken off the
                            // ranges (0x54: `FUN_00693c19`, then
                            // `FUN_006144ad`), behind the shop's redraw.
                            if before < crate::licence::VERDICT_HALF_WEEK
                                && records.globals.half_weeks() == crate::licence::VERDICT_HALF_WEEK
                            {
                                crate::licence::verdict(records, &mut season.random);
                                crate::merchandise::licence_day(records, &self.data.rules.merchandise);
                            }
                            // The borrowers decide on their options to
                            // buy (0x5e: `FUN_00430ba5`), ahead of the
                            // tournament's squads.
                            if before < crate::deals::OPTIONS_HALF_WEEK
                                && records.globals.half_weeks() == crate::deals::OPTIONS_HALF_WEEK
                            {
                                season.loan_ends = crate::deals::decide_options(records, &self.data.rules.value);
                            }
                            // The list closes for loans (0x3e:
                            // `FUN_0075ac07`), last of the tick's steps
                            // in `FUN_006da3a9`'s state 4.
                            if before < crate::transfer_week::LOANS_CLOSE
                                && records.globals.half_weeks() == crate::transfer_week::LOANS_CLOSE
                            {
                                season.loans_withdrawn = crate::transfer_week::close_loans(records);
                            }
                            // The tournament's squads, last of the tick's
                            // steps (0x5e and an odd start year:
                            // `FUN_006ba863`).
                            if before < crate::national::SQUADS_HALF_WEEK
                                && records.globals.half_weeks() == crate::national::SQUADS_HALF_WEEK
                                && records.globals.start_year() % 2 == 1
                            {
                                crate::national::tournament_squads(records, &self.data, &mut season.random);
                            }
                            // The player-managers past 43 hang up their
                            // boots (0x61: `FUN_005697bf`, a step of both
                            // state 4 and state 0xe): each leaves his
                            // club's squad, plays no more, and is told.
                            if before < crate::player_coach::HALF_WEEK
                                && records.globals.half_weeks() == crate::player_coach::HALF_WEEK
                            {
                                season.coach_retired = crate::player_coach::retire(records);
                            }
                        }
                        // The day's match clears the load's hold
                        // (`DAT_00b5cc04 = 0` in `FUN_006da3a9`'s case
                        // 3): the boundary's block below then rolls the
                        // market even in the week a game was loaded in.
                        season.week_hold = false;
                        let start = season.day % WEEK_DAYS == 0;
                        if start {
                            season.begin_week();
                            // The week's plan stands in the club's
                            // records, which the day's training reads.
                            if let Some(records) = state.records.as_mut() {
                                for (&key, club) in &season.clubs {
                                    crate::load::store_plan(records, &self.data, key, club);
                                }
                            }
                        }
                        start.then_some(season.day / WEEK_DAYS)
                    })
                };
                // The loans' ends come up as the tick sends them, each
                // waited for (`FUN_00650669`, messages 0x101 to 0x104):
                // dialog 145's OK takes the option up, and a human lender
                // hears of the answer.
                // A human club's men taken off the list as it closed for
                // loans, each told at once (event 0xa4, `FUN_005a4a2f`).
                for told in self.season(|s| std::mem::take(&mut s.loans_withdrawn)).unwrap_or_default() {
                    self.ask(Request::with(dialogs::LOAN_WITHDRAWN, Args::LoanWithdrawn(told)))?;
                }
                for end in self.season(|s| std::mem::take(&mut s.loan_ends)).unwrap_or_default() {
                    let reply = self.loan_end(end)?;
                    let follow = self.state().records.as_mut().and_then(|r| crate::deals::answer(r, &end, reply == Reply::Ok));
                    if let Some(follow) = follow {
                        self.loan_end(follow)?;
                    }
                }
                // The exam the half week drew comes up as the start
                // dialog takes its message 0xd2 (`FUN_004a5fc7`): every
                // human in turn sits dialog 65, his verdict going into his
                // record as he clicks OK.
                let humans = self.season(|s| s.exam.as_ref().map(|e| e.questions.clone())).flatten();
                for (human, picks) in humans.unwrap_or_default() {
                    let begun = {
                        let mut guard = self.state();
                        let state = &mut *guard;
                        match (state.season.as_mut(), state.records.as_ref(), a3_files::fort::load(&self.data.dir)) {
                            (Some(season), Some(records), Some(file)) => {
                                let sitting = crate::exam::Sitting::begin(records, human, picks, file, &mut season.random);
                                season.exam.as_mut().map(|e| e.sitting = sitting).is_some()
                            }
                            _ => false,
                        }
                    };
                    if !begun {
                        continue;
                    }
                    let reply = self.ask(Request::new(EXAM))?;
                    let mut guard = self.state();
                    let state = &mut *guard;
                    if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut())
                        && let Some(sitting) = season.exam.as_mut().and_then(|e| e.sitting.take())
                        && reply == Reply::Ok
                        && sitting.passed.is_some()
                    {
                        sitting.finish(records);
                    }
                }
                self.season(|s| s.exam = None);
                // Every man the 0x61 half week retired sees the dialog for
                // himself (event 0xb3, `CMyStartDialog::FUN_00569892`, run
                // modally by `FUN_007a0bfd`); its answer is dropped.
                for slot in self.season(|s| std::mem::take(&mut s.coach_retired)).unwrap_or_default() {
                    let man = self
                        .state()
                        .records
                        .as_ref()
                        .and_then(|r| (0..r.managers.len()).find(|&n| r.human_slot(n) == Some(slot)));
                    if let Some(man) = man {
                        self.season(|s| s.current = man);
                    }
                    self.ask(Request::new(dialogs::PLAYER_COACH_45))?;
                }
                // And every man the week's judging raised his standing sees
                // his abilities dialog (event 0x106, `CMyStartDialog::
                // FUN_004f5ff9`) — but only where the new standing leaves
                // him points, as that handler's guard says; without them it
                // opens nothing.
                for slot in self.season(|s| std::mem::take(&mut s.skills_raised)).unwrap_or_default() {
                    let man = self.state().records.as_ref().and_then(|records| {
                        (0..records.managers.len()).find(|&n| {
                            records.human_slot(n) == Some(slot)
                                && crate::skills_raised::points_of(&records.managers[n]).0 > 0
                        })
                    });
                    if let Some(man) = man {
                        self.season(|s| s.current = man);
                        self.ask(Request::new(dialogs::SKILLS_RAISED))?;
                    }
                }
                if let Some(Some(_)) = week_start {
                    let mut guard = self.state();
                    let state = &mut *guard;
                    if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) {
                        let today = season.date();
                        crate::noracsa::age_requests(records, &self.data.rules.value, today, &mut season.random);
                        // The stadiums' week follows (`FUN_0071b650`).
                        crate::stadium::week(records);
                    }
                }
                self.ask(Request::new(week))?;
                // The week's boundary was reached: turns, week's end and
                // days come round again. (Without a season the loop ends
                // too — it cannot walk any more days.)
                if !matches!(week_start, Some(None)) {
                    break;
                }
            }
        }
    }

    /// The season's end: the yearly statement for every manager with a
    /// club, dialog 417 opened by the event 0x12d the season end posts
    /// (`FUN_006742e0` in `FUN_006da3a9`'s season-end block, `FUN_004a141c`
    /// for the dialog). It is due at the half week the season ends
    /// ([`season_end_due`]), whatever matchdays the leagues have left
    /// behind or the tournament ahead. Every club of the countries played
    /// settles its season before (`FUN_00621909`, [`crate::settlement`]),
    /// so that the statement tells the tax booked; behind the statements
    /// the new season opens ([`crate::settlement::open_season`]) and the
    /// game walks on from its day 0, the statement free to come again at
    /// the next season's end. The promotions the original draws beside
    /// the opening are not built here, and the statement shows once in a
    /// loaded game (`season.statement`).
    fn statement(&mut self) -> Result<(), Gone> {
        if !self.season(|s| season_end_due(s)).unwrap_or(false) {
            return Ok(());
        }
        self.season(|s| s.statement = true);
        let closing = {
            // The leagues draw next season's clubs (`FUN_006b24f2`), the
            // seasons go into their archive and the first leagues' into
            // the all-time tables, the clubs take their season's flags
            // (`FUN_006b2e88`, `FUN_006b3111`, `FUN_006b2543`), the kept
            // countries' players close their
            // season beside the settlement (`FUN_006b3ee0`, between the
            // humans' pay and the clubs' books in the original's
            // season-end block).
            let mut guard = self.state();
            let state = &mut *guard;
            match (state.season.as_mut(), state.records.as_mut()) {
                (Some(season), Some(records)) => {
                    let drawn = crate::promotion::draw(records, &mut season.random);
                    crate::promotion::count(records);
                    // Every trial at the human clubs ends with the season
                    // (`FUN_0074d52b`), told to no one.
                    let _ = crate::youth::end_trials(records, &mut season.clubs, &self.data.world, true);
                    crate::statistics::archive_strengths(records);
                    season.development = crate::development::develop_played(records, false, &mut season.random);
                    Some((drawn, crate::rollover::farewells(records), !season.development.is_empty()))
                }
                _ => None,
            }
        };
        // The players' development comes up first, a page each human
        // club (`FUN_0040f99c` posting event 0xca).
        if let Some((_, _, true)) = &closing {
            self.ask(Request::new(DEVELOPMENT))?;
        }
        // The careers about to end are told next, every human club's on
        // a page of one notice (`FUN_0066d435` posting event 0xcd ahead of
        // its retirements).
        if let Some((_, Some(farewells), _)) = &closing {
            self.ask(Request::with(FAREWELLS, Args::Farewells(*farewells)))?;
        }
        let rolled = closing.is_some();
        if let Some((drawn, _, _)) = closing {
            let mut guard = self.state();
            let state = &mut *guard;
            if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) {
                crate::rollover::retire_announced(records, &mut season.random);
                crate::statistics::archive_leagues(records);
                crate::statistics::fold_eternal(records);
                crate::europe_entry::give_places(records, &mut season.random);
                crate::promotion::flag(records, &self.data.rules.forecast.tickets);
                crate::europe_entry::qualify(records, &mut season.random);
                crate::rollover::count_first_seasons(records);
                let mut agents = crate::free_agents::release(records, &mut season.random);
                crate::deals::execute_with(records, &mut season.random, &mut agents);
                // Every club's verdict on its season against its goal
                // (`FUN_006b44cb`'s `FUN_00775fd7`).
                crate::season::close_goals(records, &self.data.rules);
                crate::rollover::close_played(records, &mut season.random);
                crate::rollover::close_kept(records, &mut season.random);
                let rules = &self.data.rules;
                crate::free_agents::place(records, &agents, (&rules.contract, &rules.value), &mut season.random);
                crate::settlement::settle_season(records, &self.data.rules.league);
                // The humans whose club the season's books put up count the
                // promotion in their own career records (`FUN_006b4e2f`
                // reading the promoted flag `FUN_006b2e88` set, between the
                // settlement and the managers' season end).
                crate::career::promotions(records);
                // The season's flags and places move the managers' standing
                // and season marks (`FUN_0041786a`) right before the
                // managers' season end, which folds those marks and counts
                // the season's points into the season records
                // (`FUN_00624e4f` → `FUN_00624ad4`).
                crate::standing::season_end(records);
                crate::evaluation::close_season(records, &self.data, clock_date());
                crate::settlement::close_managers(records, &mut season.random);
                crate::statistics::roll_ranking(records);
                // The transfer list closes the season (`FUN_00428fa2`).
                crate::transfer_week::close_season(records, &self.data.rules.pitch, &mut season.random);
                // The clubs kept without squads let their men go
                // (`FUN_00630a83`).
                crate::rollover::release_unkept(records, &self.data.rules.pitch, &mut season.random);
                // The staff age, grow and retire behind it (`FUN_006b5a01`).
                crate::staff_aging::close_season(records, &mut season.random);
                // And the computer clubs hire their trainers and managers
                // anew (its last walk, `FUN_0040925d`).
                crate::staff_hires::close_season(records, &mut season.job_notes, &mut season.random);
                // The original's leagues take their new clubs before its
                // settlement, which reads the places the archive kept;
                // the replica's settlement reckons the closed tables
                // itself, so they take them behind it.
                crate::promotion::take(records, &drawn);
                // The humans' contracts turn a year against the leagues
                // the new season plays in, as the original's leagues hold
                // them by its managers' season end (`FUN_00624ad4`).
                crate::career::turn_years(records);
            }
        }
        // The doctor and the game's length have their word at the season's
        // end, before the new season opens the statements (`FUN_006fceff`,
        // `FUN_006fd099`): each human grown past his age, or past his
        // game's seasons, goes into the highscore list at once and is
        // asked what becomes of him.
        if rolled {
            self.game_end()?;
        }
        let humans = self.season(|s| {
            (0..s.managers.len())
                .filter(|&m| s.managers[m].club.is_some())
                .collect::<Vec<usize>>()
        })
        .unwrap_or_default();
        for manager in humans {
            self.season(|s| s.current = manager);
            self.ask(Request::with(FINANCES, Args::Statement))?;
        }
        // The rolled ranking is told once, to all at the table, behind the
        // statements (`FUN_00423cad` posting event 0xcf after its sort,
        // dialog 301 by `FUN_005b0432`).
        if rolled {
            self.ask(Request::new(EUROPEAN_RANKING))?;
        }
        // The new season's first day follows the statements, where the
        // original's season-end block hands the game to its new-season
        // block (`FUN_006da3a9`): the counters roll, the July calendar
        // stands, the leagues open and the clubs' bookings clear
        // ([`crate::settlement::open_season`]) — the game walks on from
        // the new season's day 0.
        let mut told = Vec::new();
        let mut offers = Vec::new();
        {
            let mut guard = self.state();
            let state = &mut *guard;
            if let (Some(season), Some(records)) =
                (state.season.as_mut(), state.records.as_mut())
            {
                let rules = &self.data.rules;
                crate::settlement::open_season_head(records, &mut season.random, Some(rules));
                // An even year's national coaches leave their teams and
                // hear the nations' offers (`FUN_006b9c81`), right behind
                // the lottery and before the managers' year.
                offers = crate::national::draw_offers(records, &mut season.random);
            }
        }
        // Each offered human's dialog 356 opens at once, in the list's
        // order, its first terms drawn as it opens; OK takes the chosen
        // nation (`FUN_006b9c81`'s last loop), before the qualifiers'
        // draw reads who coaches whom.
        for (slot, nations) in std::mem::take(&mut offers) {
            let asked = {
                let mut guard = self.state();
                let state = &mut *guard;
                match (state.season.as_mut(), state.records.as_ref()) {
                    (Some(season), Some(records)) => {
                        let slots = records.globals.slots();
                        let manager = slots[..slot.min(slots.len())].iter().filter(|&&s| s > 0).count();
                        let firsts = crate::national::first_terms(records, &nations, &mut season.random);
                        let mut terms = [crate::national::Terms::default(); crate::national::OFFERS_MOST];
                        for (t, f) in terms.iter_mut().zip(&firsts) {
                            *t = *f;
                        }
                        season.current = manager;
                        Some((terms, firsts.len().min(crate::national::OFFERS_MOST) as u8))
                    }
                    _ => None,
                }
            };
            let Some((terms, count)) = asked else { continue };
            let reply = self.ask(Request::with(NATIONAL_OFFER, Args::NationalOffers { terms, count }))?;
            if let Reply::Choice(k) = reply
                && let Some(&chosen) = terms[..usize::from(count)].get(k)
                && let Some(records) = self.state().records.as_mut()
            {
                crate::national::take(records, slot, chosen);
            }
        }
        {
            let mut guard = self.state();
            let state = &mut *guard;
            if let (Some(season), Some(records)) =
                (state.season.as_mut(), state.records.as_mut())
            {
                let rules = &self.data.rules;
                // An even year draws the qualifying groups of the
                // tournament two years on (`FUN_0067c02f`).
                crate::national::draw_qualifiers(records, &rules.pitch.european, &mut season.random);
                // The human coaches' friendlies are offered anew out of
                // the nations no human coaches (`FUN_006b9929`).
                crate::national::draw_friendlies(records, &mut season.random);
                // Then the managers' year (`FUN_00775219`, 0x6da57f),
                // right behind it the season's grounds: the supercups',
                // the Ligapokal's, the cup and European finals'
                // (`FUN_0078fc80`), and only then the European cups and
                // the cups' draw with the rest of the new season's block.
                season.sponsor_ends = crate::settlement::open_season_tail(records, Some(&rules.discipline.mood), &mut season.random);
                // Its computer clubs line up for the season
                // (`FUN_0077655c`'s `FUN_0042a76e`).
                crate::autolineup::computer_lineups(records, &self.data);
                // Every club keeps its squad's strength, and the first
                // leagues take the odds of the championship (`FUN_0077655c`).
                crate::season_odds::open_season(records, &self.data, &mut season.random);
                // The game's best players of each position and ability are
                // picked anew (`FUN_0077841a`).
                crate::stars::pick(records, &self.data);
                // The humans' calendars start empty and take their clubs'
                // fixtures of the season (`FUN_00775219`, `FUN_0072f6f3`).
                crate::year::open_season(records, &self.data.calendar);
                // `FUN_006fd8e7` builds each human's year calendar so once
                // more after the grounds' draw (`FUN_0072f568`, the same
                // `FUN_0072e5d0` fixtures, his week planner emptied), which
                // the one build here already stands for.
                // The humans due their contract's word (`FUN_0066a946`,
                // message 0x10b) have the sums moved with the league;
                // each one's dialog follows the turn, by his place among
                // the humans.
                let slots = records.globals.slots();
                told = crate::career::season_terms(records)
                    .into_iter()
                    .map(|(slot, terms)| (slots[..slot].iter().filter(|&&s| s > 0).count(), terms))
                    .collect();
                // Every club notes its first match of the season
                // (`FUN_0062dfa3(0)`'s `FUN_0062bfc9`).
                crate::year::note_next_matches(records, &self.data, 0, &mut season.random);
                // And every national team its own (`FUN_00630c9f`'s
                // `FUN_0062c90e`).
                crate::national::note_next_matches(records, &self.data.calendar, 0);
                // The human clubs' squads changed with the turn — players
                // gone, new ones come — so each club the season follows
                // stands anew as its records now have it, as a load would
                // set it up.
                let keys: Vec<(usize, usize)> = season.clubs.keys().copied().collect();
                for key in keys {
                    if let Some(club) = crate::load::club(records, &self.data, key) {
                        season.clubs.insert(key, club);
                    }
                }
                // The ticker of jobs drops its told entries, the week's
                // two job lists go empty and the humans are weighed for
                // posts (`FUN_00751180`, after `FUN_0062def0`).
                crate::career::drop_told(&mut season.job_notes);
                season.endangered_jobs.clear();
                season.dismissed_jobs.clear();
                let sought = crate::career::weigh_humans(records, &self.data, &mut season.random);
                let _ = crate::career::offers(records, &sought, &mut season.random);
                let _ = crate::career::next_season_offers(records, &sought, &mut season.random);
                // The humans' players' appointments of the year
                // (`FUN_006a8371`, last in the block).
                crate::rollover::appointments(records, &mut season.random);
                season.year = i32::from(records.globals.start_year());
                season.day = 0;
                season.statement = false;
            }
        }
        // The sponsor contracts the clubs' walk dissolved come up first
        // (message 0x10c, `CMyStartDialog::FUN_00717a8e`): the walk
        // posted them while counting the contracts down, before the
        // turn's contract word 0x10b. The club's trainer byte stands
        // nought when it only names a manager, and the post then comes
        // to nobody; the handler opens the dialog only where the man's
        // record names a club (+0x1e).
        for ended in self.season(|s| std::mem::take(&mut s.sponsor_ends)).unwrap_or_default() {
            let runs = self.state().records.as_ref().is_some_and(|r| {
                usize::from(ended.manager)
                    .checked_sub(1)
                    .and_then(|i| r.managers.get(i))
                    .is_some_and(|m| m.country() != 0)
            });
            if !runs {
                continue;
            }
            self.ask(Request::with(dialogs::SPONSOR_CONTRACT_END, Args::SponsorEnded(ended)))?;
        }
        // `CMyStartDialog::FUN_0066aa06` on message 0x10b runs each told
        // human's dialog modally (`FUN_007a0bfd`): the season's goal
        // (`CVertragskonditionenSaisonwechsel`, dialog 379) where his club
        // stayed, the new terms (`CVertragskonditionenNeu`, dialog 314,
        // flag 1 promoted, 0 relegated) where it moved.
        for (manager, terms) in told {
            self.season(|s| s.current = manager);
            let request = match terms {
                crate::career::SeasonTerms::Goal => Request::new(SEASON_GOAL),
                crate::career::SeasonTerms::Promoted => Request::with(NEW_TERMS, Args::NewTerms { promoted: true }),
                crate::career::SeasonTerms::Relegated => Request::with(NEW_TERMS, Args::NewTerms { promoted: false }),
            };
            self.ask(request)?;
        }
        // Each human club's manager then has the season start's event 0x82
        // (`FUN_00671c60`, one entry per club of `FUN_006355f4` for the
        // manager at club +0x8b, run in turn by `CMyStartDialog::
        // FUN_00671d57`): the negotiations he leads himself (dialog 422),
        // whose ticks come back one bit each, those he leaves signed by
        // the computer (`FUN_006741be`), the European TV talks behind
        // them where he keeps those and his club is in Europe
        // (`CDiVerhandlungenUefa`, dialog 475) — and the season's
        // preparation (dialog 419), behind whose OK the summary of the
        // calculation (dialog 421, `CSaisonvorbereitungAuswirkungen`),
        // unless it is the first season and the
        // option at `DAT_00b5d19a` leaves it to the computer
        // (`FUN_0042b589`, `FUN_00409d99`). Under the same condition the
        // overviews of the season's start follow once (event 0x130,
        // `FUN_0062def0` → `CMyStartDialog::FUN_0062de93`, dialog 420).
        let (humans, quick) = {
            let state = self.state();
            let quick = state
                .records
                .as_ref()
                .is_some_and(|r| r.globals.seasons() == 1 && r.globals.get::<i16>(QUICK_START_OPTION) != 0);
            let humans = state.season.as_ref().map_or_else(Vec::new, |s| {
                (0..s.managers.len()).filter(|&m| s.managers[m].club.is_some()).collect::<Vec<usize>>()
            });
            (humans, quick)
        };
        for manager in humans {
            self.season(|s| s.current = manager);
            // His club cleared and planned before the talks
            // (`FUN_006720d8`).
            self.plan_human_season(manager, false);
            // Its kits as they stand then (`FUN_00671d57`: club +0xe4,
            // +0xe8), for the fans' word at the end.
            let kits = self.on_club(manager, |records, i| crate::settlement::kits(&records.teams[i]));
            let ticks = match self.ask(Request::new(SEASON_START_TALKS))? {
                Reply::Choice(ticks) => ticks,
                _ => 0,
            };
            let ticked: [bool; 6] = std::array::from_fn(|k| ticks >> k & 1 != 0);
            if self.leave_talks(manager, ticked) {
                self.ask(Request::new(EURO_TV_TALKS))?;
                self.on_club(manager, crate::settlement::book_european_tv);
            }
            if quick {
                // The computer hires the proposed co-trainer, and only him
                // (`FUN_00409d99`).
                self.on_club(manager, |records, i| {
                    let team = &records.teams[i];
                    let side = (u16::from(team.country()), u16::from(team.number()));
                    let proposed = crate::staff_market::proposals(records, team)[0];
                    if team.co_trainer() == 0 && proposed != 0 {
                        crate::staff_market::hire(records, side, 0, proposed);
                    }
                });
            } else {
                // Its OK's last step opens the summary of the calculation
                // with what it did (`CVorbereitung::FUN_005c8c22`, dialog
                // 421).
                let done = match self.ask(Request::new(SEASON_PREPARATION))? {
                    Reply::Choice(bits) => crate::preparation::Done::from_bits(bits),
                    _ => crate::preparation::Done::default(),
                };
                self.ask(Request::with(SEASON_SUMMARY, Args::Summary(done)))?;
            }
            // The plan's rest over what they set (`FUN_00673566`).
            self.plan_human_season(manager, true);
            // And the fans' word on the kits held against those before
            // (`FUN_0075b6c0`, `FUN_00418394`).
            if let Some(kits) = kits {
                self.on_club(manager, |records, i| crate::settlement::cheer_new_kits(records, i, kits));
            }
        }
        if !quick {
            self.ask(Request::new(SEASON_OVERVIEWS))?;
        }
        Ok(())
    }

    /// The rolling autosaves of the game being played (`FUN_006ecfeb`):
    /// of the three kept under `saves` the oldest goes, its two fellows
    /// move up a place, and the game writes itself afresh into the
    /// newest. The week's end asks for them before its announcement
    /// (`FUN_0064e40f`); the original also holds them back while its load
    /// stands uncleared (`DAT_00b5cc04`, which `CDiLoad` sets and the
    /// sales clear), the same hold as `Season::week_hold`. The counter the
    /// original weighs, "half
    /// weeks since the start" at `0xb5cbd2`, ticks on the week's middle
    /// day and its end, so half of it is the whole weeks counted here.
    fn autosave(&self, records: &Records, weeks: usize) {
        if !autosave_due(&records.globals.game_options(), weeks) {
            return;
        }
        let fresh = self.data.saves.join("Autos.an3");
        match records.to_save().to_bytes_stored() {
            Ok(bytes) => {
                if let Err(err) = roll_autosaves(&self.data.saves, &bytes) {
                    warn!("{}: {err}", fresh.display());
                }
            }
            Err(err) => warn!("{}: {err}", fresh.display()),
        }
    }

    /// What becomes of the humans whose game ends at the season's end:
    /// the doctor's word for those grown past their age in the real
    /// career (`FUN_006fceff`), and the run-out of the game's fixed
    /// length for the rest (`FUN_006fd099` asking `FUN_006fd1ef`; a game
    /// played on without end hears neither). Each of them goes into the
    /// highscore list of the game's mode at once, before he is asked
    /// (both functions' `FUN_00656e9b`). Dialog 20 ends the doctor's
    /// game, and its OK asks the man over 342 what he makes of it: to
    /// play on without end, or not to play on any more, which the week's
    /// end carries out; afterwards every one of the doctor's men plays
    /// on without end (`FUN_006fceff` writing his mode to ten behind the
    /// dialogs). The others are asked over 303: without end, a new
    /// career in the old game, or not to play on any more — and a dialog
    /// closed without a choice plays on without end (`FUN_005b172f`).
    /// The highscores go to the table (both functions' `FUN_006505fb`
    /// with 0xb0): the doctor's men behind their dialogs, the others
    /// before theirs, as their messages queue them.
    fn game_end(&self) -> Result<(), Gone> {
        let mut doctor = Vec::new();
        let mut over = Vec::new();
        {
            let mut guard = self.state();
            let state = &mut *guard;
            let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) else {
                return Ok(());
            };
            let (today, date) = (season.date(), clock_date());
            let mode = records.globals.mode();
            let humans = records.globals.humans() as usize;
            let mut lists: Vec<(&'static str, Vec<u8>)> = Vec::new();
            for slot in 0..humans.min(records.managers.len()) {
                let ends = if mode == crate::highscore::CAREER {
                    doctor_ends(records, slot, today)
                } else if mode < crate::highscore::CAREER {
                    length_over(records, slot)
                } else {
                    false
                };
                if !ends {
                    continue;
                }
                if mode == crate::highscore::CAREER {
                    doctor.push(slot);
                } else {
                    over.push(slot);
                }
                let Some(file) = crate::highscore::file(mode) else { continue };
                let manager = &records.managers[slot];
                let born = chrono::NaiveDate::from_ymd_opt(
                    i32::from(manager.birth_year()),
                    u32::from(manager.birth_month()),
                    u32::from(manager.birth_day()),
                );
                let career = crate::highscore::Career {
                    manager,
                    // `FUN_006a426b(n)` takes the record of slot n − 1.
                    points: crate::evaluation::marks(records, manager, slot + 1).iter().sum(),
                    age: crate::autolineup::age(born, today),
                    date,
                };
                // A list entered before in this session stands in for its
                // file, which is written only at the end.
                let list = lists
                    .iter()
                    .rev()
                    .chain(state.settings_files.iter())
                    .find(|(f, _)| *f == file)
                    .map(|(_, bytes)| bytes.clone())
                    .or_else(|| std::fs::read(self.data.dir.join(file)).ok())
                    .unwrap_or_default();
                if let Some(bytes) = crate::highscore::enter(mode, &list, &career) {
                    lists.push((file, bytes));
                }
            }
            for (file, bytes) in lists {
                state.keep_settings(file, bytes);
            }
        }
        if !doctor.is_empty() {
            for slot in doctor {
                if self.ask(Request::with(dialogs::DOCTOR, Args::GameEnd(slot)))? == Reply::Ok
                    && let Reply::Choice(1) =
                        self.ask(Request::with(dialogs::CAREER_OVER, Args::GameEnd(slot)))?
                {
                    // Not playing on any more (`FUN_00557a73`'s
                    // `FUN_006c511b`).
                    self.mark_leaving(slot);
                }
                // Whatever he chose, the doctor's men play on without
                // end (`FUN_006fceff` behind the dialogs' flush).
                self.set_endless(slot);
            }
            self.ask(Request::new(HIGH_SCORES))?;
        }
        if over.is_empty() {
            return Ok(());
        }
        // Their event 0xb0 stands in the queue before the asks' 0xb1
        // (`FUN_006fd099`).
        self.ask(Request::new(HIGH_SCORES))?;
        for slot in over {
            match self.ask(Request::with(dialogs::GAME_OVER, Args::GameEnd(slot)))? {
                // A new career in the old game (`FUN_005b1a1f`).
                Reply::Choice(1) => self.restart_career(slot),
                // Not playing on any more (`FUN_005b1a1f`'s
                // `FUN_006c511b`), and without end behind it, which is
                // how his name enters the list no second time.
                Reply::Choice(2) => {
                    self.mark_leaving(slot);
                    self.set_endless(slot);
                }
                // Without end — chosen, or closed without a choice
                // (`FUN_005b172f`).
                _ => self.set_endless(slot),
            }
        }
        Ok(())
    }

    /// The manager at record `slot` ending his career at once, as
    /// `FUN_006c511b` marks him: his place among the managers goes on
    /// the leaving list with the clock's day, so that the week's end
    /// carries him out ([`Self::careers_end`]).
    fn mark_leaving(&self, slot: usize) {
        let mut guard = self.state();
        let state = &mut *guard;
        let (Some(records), Some(season)) = (state.records.as_ref(), state.season.as_ref()) else {
            return;
        };
        let Some(n) = (0..season.managers.len()).find(|&n| records.human_slot(n) == Some(slot))
        else {
            return;
        };
        if state.leaving.iter().any(|&(m, _)| m == n) {
            return;
        }
        state.leaving.push((n, clock_date()));
    }

    /// His game plays on without end: the record's mode to ten, what the
    /// dialogs write back from their `*(mgr + 0x40) = 10`.
    fn set_endless(&self, slot: usize) {
        let mut guard = self.state();
        if let Some(records) = guard.records.as_mut() {
            records.managers[slot].set_mode(crate::highscore::ENDLESS);
        }
    }

    /// A new career in the old game (dialog 303's second choice,
    /// `FUN_005b1a1f` writing the manager object's +0x42 back): his
    /// seasons count from the running season — or from the next one,
    /// where the day stands at 2548 and above and the run-out test
    /// counts a season back.
    fn restart_career(&self, slot: usize) {
        let mut guard = self.state();
        if let Some(records) = guard.records.as_mut() {
            let (seasons, day) = (records.globals.seasons(), records.globals.day());
            records.managers[slot].put(0x12c, if day < 0x9f4 { seasons } else { seasons + 1 });
        }
    }

    /// The careers ended (`FUN_006c5190`): each goes into the highscore
    /// list of the game's mode (`FUN_00656e9b`), kept as its file is to
    /// hold it at the end, and its manager leaves the game — his slot
    /// closed, the humans after him moving up in the order, the clubs that
    /// engaged him for next season and the other humans' +0x1b0 naming him
    /// let go of him (`FUN_006a40ce`), his club no longer followed as a
    /// human's. The national team lets him go first (`FUN_006b9872`,
    /// reason 0), then his club ([`crate::career::goodbye`]). Whether a
    /// career ended, and whether a human is left.
    fn careers_end(&self) -> (bool, bool) {
        let mut guard = self.state();
        let state = &mut *guard;
        let leaving = std::mem::take(&mut state.leaving);
        let Some(season) = state.season.as_mut() else { return (false, true) };
        if leaving.is_empty() {
            return (false, !season.managers.is_empty());
        }
        let today = season.date();
        let mut lists = Vec::new();
        if let Some(records) = state.records.as_mut() {
            let slots: Vec<_> = leaving.iter().map(|&(n, date)| (records.human_slot(n), date)).collect();
            for &(slot, date) in &slots {
                let Some(slot) = slot else { continue };
                let mode = records.globals.mode();
                let Some(file) = crate::highscore::file(mode) else { continue };
                let manager = &records.managers[slot];
                let born = chrono::NaiveDate::from_ymd_opt(
                    i32::from(manager.birth_year()),
                    u32::from(manager.birth_month()),
                    u32::from(manager.birth_day()),
                );
                let career = crate::highscore::Career {
                    manager,
                    // `FUN_006a426b(n)` takes the record of slot n − 1.
                    points: crate::evaluation::marks(records, manager, slot + 1).iter().sum(),
                    age: crate::autolineup::age(born, today),
                    date,
                };
                // A list entered before in this session stands in for its
                // file, which is written only at the end.
                let list = lists
                    .iter()
                    .rev()
                    .chain(state.settings_files.iter())
                    .find(|(f, _)| *f == file)
                    .map(|(_, bytes)| bytes.clone())
                    .or_else(|| std::fs::read(self.data.dir.join(file)).ok())
                    .unwrap_or_default();
                if let Some(bytes) = crate::highscore::enter(mode, &list, &career) {
                    lists.push((file, bytes));
                }
            }
            for &(slot, _) in &slots {
                let Some(slot) = slot else { continue };
                crate::national::leave(records, slot, 0);
                // His club's goodbye (`FUN_006da1ac(manager, club, 1, 4,
                // 0x80)`, only with a club, manager +0x1e).
                let manager = &records.managers[slot];
                if manager.country() != 0 {
                    let club = (manager.country() as u8, manager.team());
                    let mut f = crate::career::Farewell {
                        clubs: &mut season.clubs,
                        world: &self.data.world,
                        notices: &mut season.notices,
                        notes: &mut season.job_notes,
                    };
                    crate::career::goodbye(records, &mut f, slot, club, 0x80);
                }
                leave(records, slot);
            }
        }
        let mut gone: Vec<usize> = leaving.iter().map(|&(n, _)| n).collect();
        gone.sort_unstable();
        gone.dedup();
        for &n in gone.iter().rev() {
            if n < season.managers.len() {
                let manager = season.managers.remove(n);
                if let Some(club) = manager.club {
                    season.clubs.remove(&club);
                }
            }
        }
        season.current = season.current.min(season.managers.len().saturating_sub(1));
        let left = !season.managers.is_empty();
        for (file, bytes) in lists {
            state.keep_settings(file, bytes);
        }
        (true, left)
    }

    /// The day's poaching talks, before the planners' pump
    /// (`FUN_0076cb3e` from the day loop `FUN_0064f981`): its first step
    /// zeroes the day's messages and talks (`FUN_0076fac0`), then every
    /// poaching appointment of the day leaves the list, and a human
    /// buyer's talk puts "Verhandlung" and the manager's name in the
    /// week's message and the player in his talk of the day
    /// (`FUN_0076aca0`, text 5048 via `FUN_0064f456`). Its message 0xa6
    /// opens the talk itself in that manager's turn (`FUN_0076ad3b`,
    /// `CVerhandlungAbwerbeversuch`), whose OK writes the talk agreed
    /// (kind 3, `FUN_0076ac2e`); after the day's messages, managers 1 to 4
    /// in turn act on a talk agreed (`FUN_0076aeb8`).
    fn poaching_talks(&self) -> Result<(), Gone> {
        let mut guard = self.state();
        let state = &mut *guard;
        let Some(season) = state.season.as_mut() else { return Ok(()) };
        season.planner_message = None;
        season.day_talks = Default::default();
        let Some(records) = state.records.as_mut() else { return Ok(()) };
        let Ok(day) = i16::try_from(season.day) else { return Ok(()) };
        let mut talks = Vec::new();
        for (player, human) in crate::transfers::poaching_day(records, day) {
            let slot = usize::from(human) - 1;
            if let Some(talk) = season.day_talks.get_mut(slot) {
                talk.player = player;
            }
            let n = (0..season.managers.len()).find(|&n| records.human_slot(n) == Some(slot));
            if let Some(manager) = n.and_then(|n| season.managers.get(n)) {
                season.planner_message =
                    Some((CONTRACT_TALK_TEXT, manager.last_name.clone()));
            }
            if let Some(n) = n {
                talks.push((n, slot, player));
            }
        }
        drop(guard);
        for (n, slot, player) in talks {
            self.season(|s| s.current = n);
            let reply = self.ask(Request::with(POACHING_TALK, Args::Record(player)))?;
            if reply == Reply::Ok
                && let Some(talk) = self.season(|s| s.day_talks.get_mut(slot).cloned()).flatten()
            {
                // The dialog left its agreed offer in the talk's terms.
                let agreed = crate::transfers::DayTalk { kind: crate::transfers::AGREED, ..talk };
                self.season(|s| s.day_talks[slot] = agreed);
            }
        }
        self.season(|s| s.current = 0);
        let mut guard = self.state();
        let state = &mut *guard;
        let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) else {
            return Ok(());
        };
        for slot in 0..season.day_talks.len() {
            let buyer = records
                .teams
                .iter()
                .find(|t| usize::from(t.human()) == slot + 1)
                .map(|t| (t.country(), i16::from(t.number())));
            if let Some(buyer) = buyer {
                let talk = season.day_talks[slot].clone();
                crate::transfers::after_poaching(records, &self.data.rules.value, &mut season.random, &talk, buyer);
            }
        }
        // The day's last loop: the loan and purchase talks as they stand
        // in the planner, whatever their kind. A human club out of a talk
        // is told why at once (message 0x11f).
        let mut told = Vec::new();
        drop(guard);
        loop {
            let kind = {
                let guard = self.state();
                let day = guard.season.as_ref().and_then(|s| i16::try_from(s.day).ok());
                guard.records.as_ref().zip(day).and_then(|(r, day)| crate::transfers::next_talk_kind(r, day))
            };
            match kind {
                Some(crate::transfers::LOAN_TALK) => self.loan_talks(&mut told)?,
                Some(crate::transfers::PURCHASE) => self.purchase_talks(&mut told)?,
                _ => break,
            }
        }
        for d in told {
            let text = if d.squad_full { SQUAD_FULL } else { BANK_NO_CREDIT };
            let args = Args::ClubAlert { title: ALERT_FOR, text, country: d.club.0, number: d.club.1 };
            self.ask(Request::with(NOTICE, args))?;
        }
        Ok(())
    }

    /// The day's loan talks one by one while the first talk left is a
    /// loan's (`FUN_0076cb3e`'s last loop, kind 4 → `FUN_00681ae6`): they
    /// leave the list, a loan no human bids for
    /// goes to its computer club at once (`FUN_00682814`, `FUN_0070d5ef`),
    /// and against a human bidder the computer ones bid in rounds, his own
    /// turn his dialog 206 on the talk (`FUN_0068221a`: message 0x9b code
    /// 3 to his manager, the window writing the talk back by
    /// `FUN_0076fddd`).
    fn loan_talks(&self, told: &mut Vec<crate::transfers::Dropout>) -> Result<(), Gone> {
        let rules = &self.data.rules;
        let tables = (&rules.contract, &rules.value);
        loop {
            let next = {
                let mut guard = self.state();
                let state = &mut *guard;
                let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) else {
                    return Ok(());
                };
                let Ok(day) = i16::try_from(season.day) else { return Ok(()) };
                crate::transfers::next_loan_talk(records, &mut season.random, tables, day, told)
            };
            let Some(mut talk) = next else { return Ok(()) };
            loop {
                let turn = {
                    let mut guard = self.state();
                    let state = &mut *guard;
                    let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_ref()) else {
                        return Ok(());
                    };
                    let k = crate::transfers::loan_turn(records, &mut season.random, tables, &mut talk);
                    // The bidder's manager, by his club's human slot.
                    k.map(|k| {
                        let slot = usize::from(talk.offers[k].manager).checked_sub(1);
                        (0..season.managers.len()).find(|&n| slot.is_some() && records.human_slot(n) == slot)
                    })
                };
                let Some(manager) = turn else { break };
                let Some(n) = manager else { continue };
                self.season(|s| {
                    s.current = n;
                    s.loan_talk = Some(talk.clone());
                });
                self.ask(Request::with(LOAN_CONTRACT, Args::None))?;
                if let Some(back) = self.season(|s| s.loan_talk.take()).flatten() {
                    talk = back;
                }
                self.season(|s| s.current = 0);
            }
            let mut guard = self.state();
            let state = &mut *guard;
            if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) {
                crate::transfers::end_loan_talk(records, &mut season.random, &mut talk);
            }
        }
    }

    /// The day's purchase talks one by one while the first talk left is a
    /// purchase's (`FUN_0076cb3e`'s last loop), the rounds over his
    /// contract waiting on each human frame's turn in his dialog 319, then
    /// a fee talk a round at a time: the seller's — his dialog 308 with a
    /// human manager, `FUN_0076e018` for a computer one — then the
    /// bidder's, and on an agreed fee the move (`FUN_0070ca69`; the
    /// failed talk's dialog 0xa7 not built) (`FUN_00768638` asm
    /// 0x7698d1–0x769b0b).
    fn purchase_talks(&self, told: &mut Vec<crate::transfers::Dropout>) -> Result<(), Gone> {
        let rules = &self.data.rules;
        loop {
            let next = {
                let mut guard = self.state();
                let state = &mut *guard;
                let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) else {
                    return Ok(());
                };
                let Ok(day) = i16::try_from(season.day) else { return Ok(()) };
                crate::transfers::next_purchase_talk(
                    records,
                    &mut season.random,
                    (&rules.contract, &rules.value),
                    &rules.medical,
                    &self.data.world.nation_kinds,
                    day,
                    told,
                )
            };
            let Some((player, mut talk)) = next else { return Ok(()) };
            // A human frame's turns in the rounds: his dialog 319 on the
            // talk (`FUN_0076a19b`, message 0x9a code 3 to his manager,
            // `CVertragsverhandlungMitSpieler`), whose "Abbrechen" puts
            // his frame out and writes the talk back (`FUN_005c23a3`).
            while let Some(k) = talk.as_ref().and_then(|t| t.rounds.turn) {
                let Some(mut t) = talk.take() else { break };
                let slot = t.frame(k).map_or(0, |f| usize::from(f.manager)).checked_sub(1);
                let n = {
                    let guard = self.state();
                    let managers = guard.season.as_ref().map_or(0, |s| s.managers.len());
                    guard.records.as_ref().and_then(|r| (0..managers).find(|&n| slot.is_some() && r.human_slot(n) == slot))
                };
                if let Some(n) = n {
                    self.season(|s| {
                        s.current = n;
                        s.purchase_talk = Some(t.clone());
                    });
                    let reply = self.ask(Request::new(POACHING_TALK))?;
                    // The dialog's copy comes back with it, its splashed
                    // news already shown, as the loan's turn writes its
                    // talk back (`FUN_0076fddd`): what was shown is not
                    // shown again at the next turn.
                    let back = self.season(|s| {
                        let back = s.purchase_talk.take();
                        s.current = 0;
                        back
                    });
                    if let Some(back) = back.flatten() {
                        t = back;
                    }
                    if reply == Reply::Cancel
                        && let Some(frame) = t.frame_mut(k)
                    {
                        frame.out = true;
                    }
                }
                let mut guard = self.state();
                let state = &mut *guard;
                let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) else {
                    return Ok(());
                };
                let Ok(day) = i16::try_from(season.day) else { return Ok(()) };
                crate::transfers::purchase_rounds(
                    records,
                    &mut season.random,
                    (&rules.contract, &rules.value),
                    &rules.medical,
                    &mut t,
                    day,
                );
                talk = Some(t);
            }
            // The talk's end told, to no manager in particular, and
            // waited for (`FUN_006505fb`, messages 0x11b, 0x11c, 0x112).
            if let Some(notice) = talk.as_ref().and_then(|t| t.notice) {
                let screen = match notice.kind {
                    crate::transfers::MoveNoticeKind::FixedAtOnce => FIXED_FEE_AT_ONCE,
                    crate::transfers::MoveNoticeKind::FixedSeasonEnd => FIXED_FEE_SEASON_END,
                    crate::transfers::MoveNoticeKind::Stays => STAYS,
                };
                self.ask(Request::with(screen, Args::MoveNotice(notice)))?;
            }
            if let Some(talk) = talk.filter(|t| t.fee.is_some()) {
                let fee = talk.fee.clone().expect("fee talk");
                self.season(|s| s.fee_talk = Some(fee));
                let ended = loop {
                    // The seller's turn: his dialog with a human
                    // manager, `FUN_0076e018`'s turn for a computer one.
                    let human = self
                        .season(|s| s.fee_talk.as_ref().is_some_and(|f| f.managers[0] != 0))
                        .unwrap_or(false);
                    if human {
                        self.ask(Request::new(FEE_TALK))?;
                    }
                    let ended = self
                        .season(|s| {
                            let fee = s.fee_talk.as_mut()?;
                            if fee.managers[0] == 0 {
                                fee.computer_seller_turn(&mut s.random);
                            }
                            fee.after_seller().or_else(|| fee.bidder_turn(&mut s.random))
                        })
                        .flatten();
                    if ended.is_some() {
                        break ended;
                    }
                };
                let fee = self.season(|s| s.fee_talk.take()).flatten();
                match (fee, ended) {
                    (Some(fee), Some(crate::fee_talk::Ending::Agreed(money))) => {
                        // The human seller agreed: he moves on the winner's
                        // terms.
                        let terms = talk
                            .winner
                            .filter(|&k| k > 0)
                            .and_then(|k| talk.offers.get(k - 1))
                            .map(|o| o.terms);
                        if let Some(terms) = terms {
                            let mut guard = self.state();
                            let state = &mut *guard;
                            if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) {
                                crate::transfers::move_for_fee(records, &mut season.random, &fee, money as u32, &terms);
                            }
                        }
                    }
                    (Some(fee), Some(crate::fee_talk::Ending::Failed)) => {
                        // The talk's end weighs the bid's terms against
                        // the man's own and the bid against his market
                        // value (`FUN_0076e9c1`); only while the two
                        // together stay under seven does the game act:
                        // `FUN_00769e12` asks a human seller in his
                        // dialog 4 to top the bidder's terms, and raises
                        // a computer seller's man at his club in silence;
                        // afterwards the man takes his mood out on the
                        // trainer, on the record as the raise left it.
                        let broken = {
                            let guard = self.state();
                            guard.records.as_ref().map(|records| {
                                crate::fee_talk::broken_off(
                                    records,
                                    (&self.data.rules.contract, &self.data.rules.value),
                                    &talk,
                                    &fee,
                                )
                            })
                        };
                        if let Some(broken) = broken.filter(|b| b.reacts) {
                            if fee.managers[0] != 0 {
                                let mood = {
                                    let guard = self.state();
                                    guard.records.as_ref().and_then(|records| {
                                        crate::fee_talk::broken_off_mood(
                                            records,
                                            (&self.data.rules.contract, &self.data.rules.value),
                                            &broken.raise,
                                            broken.band,
                                        )
                                    })
                                };
                                {
                                    // The original reckons the mood while
                                    // its dialog 4 is still only posted,
                                    // so before the dialog has moved the
                                    // man's contract.
                                    let mut guard = self.state();
                                    if let Some(records) = guard.records.as_mut() {
                                        crate::fee_talk::apply_broken_off_mood(
                                            records,
                                            &self.data.rules.discipline.mood,
                                            broken.raise.player,
                                            mood,
                                        );
                                    }
                                }
                                self.season(|s| s.salary_raise = Some(broken.raise));
                                let reply = self.ask(Request::new(dialogs::SALARY_RAISE))?;
                                let applied = self.season(|s| s.salary_raise.take()).flatten();
                                // `FUN_00769c6c` sends the terms back only
                                // for the dialog's OK; closing it another
                                // way keeps his contract as it stands.
                                if let (Reply::Ok, Some(raise)) = (reply, applied) {
                                    let mut guard = self.state();
                                    if let Some(records) = guard.records.as_mut() {
                                        crate::transfers::accept_raise(records, raise.player, &raise.terms);
                                    }
                                }
                            } else {
                                let mut guard = self.state();
                                let state = &mut *guard;
                                if let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut())
                                {
                                    let tables = (&self.data.rules.contract, &self.data.rules.value);
                                    crate::fee_talk::computer_raise(records, tables, &mut season.random, &broken.raise);
                                    let mood = crate::fee_talk::broken_off_mood(
                                        records,
                                        tables,
                                        &broken.raise,
                                        broken.band,
                                    );
                                    crate::fee_talk::apply_broken_off_mood(
                                        records,
                                        &self.data.rules.discipline.mood,
                                        broken.raise.player,
                                        mood,
                                    );
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            let mut guard = self.state();
            let state = &mut *guard;
            if let Some(records) = state.records.as_mut() {
                crate::transfers::close_purchase_talk(records, player);
                // A human's man the talk sold (his release fee, or the
                // fee talk agreed) is gone from the club the season
                // follows too.
                if let Some(season) = state.season.as_mut() {
                    season.drop_departed(records, &self.data);
                }
            }
        }
    }

    /// What the managers booked for today in their planners with a player
    /// still in their squads, manager by manager (`FUN_0072fd53`): a talk
    /// opens in its manager's turn (`FUN_0048ddbe`); a sick visit happens
    /// (`FUN_00557e1f`) and tells how he took it — unless the game runs its
    /// preparation fast and the season is younger than day 42. The day's
    /// message starts fresh with its first step (`FUN_0076fac0` zeroes the
    /// day's twenty slots before its managers are walked), so the last
    /// manager with one stays on the week screen.
    fn appointments(&self) -> Result<(), Gone> {
        let managers = self.season(|s| s.managers.len()).unwrap_or(0);
        self.poaching_talks()?;
        for n in 0..managers {
            // His year calendar's party of the day first, for a manager
            // with a club (`FUN_005f1208`), its event in its window at
            // once.
            let party = {
                let mut state = self.state();
                let state = &mut *state;
                let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut())
                else {
                    return Ok(());
                };
                season.current = n;
                let booked = records.human_slot(n).and_then(|slot| {
                    let entry = records.calendars.get(slot)?.day(season.day);
                    let manager = records.managers.get(slot)?;
                    (entry.kind == crate::party::CALENDAR_PARTY && manager.country() != 0)
                        .then(|| ((manager.country() as u8, manager.team() as i16), entry.player))
                });
                booked.and_then(|(club, party)| {
                    season.planner_message = Some((crate::party::MESSAGE, season.managers[n].last_name.clone()));
                    crate::party::hold(records, &self.data.rules.discipline.mood, club, party, &mut season.random)
                })
            };
            if let Some(posted) = party {
                self.day_events(vec![posted])?;
            }
            // The association's court sits for the manager's club
            // (`FUN_00628309`, its planner's +4 the bans it hears).
            let court = {
                let mut state = self.state();
                let state = &mut *state;
                let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_ref())
                else {
                    return Ok(());
                };
                season.current = n;
                records.human_slot(n).and_then(|slot| {
                    let booked = records.planners.get(slot)?.day(season.day);
                    let manager = records.managers.get(slot)?;
                    (booked.kind == crate::court::COURT && manager.country() != 0)
                        .then(|| ((manager.country() as u8, manager.team() as i16), booked.player))
                })
            };
            if let Some((club, kind)) = court {
                self.court(club, kind)?;
                continue;
            }
            let booked = {
                let mut state = self.state();
                let state = &mut *state;
                let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut())
                else {
                    return Ok(());
                };
                season.current = n;
                let manager = &season.managers[n];
                let last_name = manager.last_name.clone();
                let club = manager.club;
                let booked = records
                    .human_slot(n)
                    .and_then(|slot| records.planners.get(slot))
                    .map(|p| p.day(season.day))
                    .filter(|b| b.player != 0);
                // The professional contract's talk on its day: the
                // original's day run walks the talks list the booking
                // wrote beside the planner and looks him up in the
                // club — the youth in its squad, the amateur in its
                // amateur pool — before it posts the week's message
                // (`FUN_0076cb3e`, `FUN_0076bb38`, `FUN_0076c613`);
                // the planner's own pump ignores these kinds. The
                // talk's own screen is not traced, so the replica
                // stops at the message.
                let talk = booked
                    .filter(|b| CONTRACT_TALKS.contains(&b.kind))
                    .filter(|b| {
                        if b.kind == youth::YOUTH_CONTRACT_TALK {
                            club.and_then(|key| season.clubs.get(&key)).is_some_and(|c| {
                                c.status.iter().any(|s| s.id == b.player)
                            })
                        } else {
                            records
                                .human_slot(n)
                                .and_then(|slot| records.managers.get(slot))
                                .is_some_and(|m| {
                                    youth::pool(records, m.country() as u8, m.team() as u16)
                                        .iter()
                                        .any(|list| list.contains(&b.player))
                                })
                        }
                    });
                if let Some(b) = talk {
                    let name = records
                        .player(b.player)
                        .map(|r| records.name(r.last_name()).to_owned());
                    season.planner_message = Some((CONTRACT_TALK_TEXT, name.unwrap_or_default()));
                }
                let status = booked
                    .filter(|b| !CONTRACT_TALKS.contains(&b.kind))
                    .and_then(|b| {
                        let club = season.clubs.get(&club?)?;
                        club.status.iter().position(|s| s.id == b.player).map(|p| (b, p))
                    });
                match status {
                    Some((b, _)) if b.kind == TALK => {
                        season.planner_message = Some((TALK_TEXT, last_name));
                        Some((TALK_DIALOG, Args::Record(b.player)))
                    }
                    Some((b, p)) if b.kind == VISIT => {
                        let Some(key) = club else { continue };
                        let days_out = season.clubs[&key].status[p].injured;
                        let Some(r) = records.players.get_mut(usize::from(b.player)) else {
                            continue;
                        };
                        let reaction = medical::visit(r, &mut season.random, days_out);
                        let morale = i32::from(r.morale());
                        if let Some(fitness) =
                            season.clubs.get_mut(&key).and_then(|c| c.fitness.get_mut(p))
                        {
                            fitness.morale = morale;
                        }
                        season.planner_message = Some((VISIT_TEXT, last_name));
                        let told = records.globals.preparation() == NORMAL_PREPARATION
                            || season.day >= TOLD_FROM;
                        told.then_some((
                            dialogs::VISIT,
                            Args::Visit {
                                player: b.player,
                                kind: reaction.kind,
                                draw: reaction.draw,
                            },
                        ))
                    }
                    // The extension talk the board booked (`FUN_0076b2ba`):
                    // the day's message opens the dialog on him at once.
                    // The talk's questions and alerts before it — the mode
                    // the dialog opens in — come with its "Verhandeln".
                    Some((b, _)) if b.kind == crate::contract::EXTENSION_KIND => {
                        Some((POACHING_TALK, Args::Extension(b.player)))
                    }
                    _ => None,
                }
            };
            if let Some((dialog, args)) = booked {
                self.ask(Request::with(dialog, args))?;
            }
        }
        self.season(|s| s.current = 0);
        Ok(())
    }

    /// The court's sitting for a club: each case it tells opens dialog 89
    /// at once (event 0xa3 run by `FUN_006c03ba`), its OK or Nein the
    /// answer to an appeal's question; a computer club takes the lawyers'
    /// advice.
    fn court(&self, club: (u8, i16), kind: u16) -> Result<(), Gone> {
        let mut hearing = crate::court::Hearing::new(club, kind);
        loop {
            let case = {
                let mut guard = self.state();
                let state = &mut *guard;
                let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut())
                else {
                    return Ok(());
                };
                hearing.next(records, &mut season.random)
            };
            let Some(case) = case else { return Ok(()) };
            let yes = if case.shown {
                self.ask(Request::with(COURT, Args::Court(case)))? == Reply::Ok
            } else {
                case.advised
            };
            if let Some(records) = self.state().records.as_mut() {
                crate::court::answer(records, &case, yes);
            }
        }
    }

    /// What the year calendars booked on the day just walked, manager by
    /// manager: save A's day 63 holds the open day, entry kind 8 with the
    /// open day's number 6 where a talk's would name the player. The
    /// dialog comes up in that day's walk, after the day's training and
    /// before its games; its constructor draws nothing. The eight draws
    /// of 9 or 10 the traced original makes at the load, before the turn's
    /// screen, are not the open day's but the week end's look at its last
    /// day's matches ([`crate::matches::list_day`]), left out after a load.
    /// The day's posted events, each in the window its text fits
    /// (`FUN_005f2234`); none in the first season's quiet days
    /// (`FUN_005ef56c`).
    fn day_events(&self, posted: Vec<crate::event_text::Posted>) -> Result<(), Gone> {
        if posted.is_empty() {
            return Ok(());
        }
        let Some(texts) = a3_files::saq::EventTexts::load(&self.data.dir) else { return Ok(()) };
        // The game's own texts (the dialog file's string table) only for
        // the posts that take one.
        let game = if posted.iter().any(|p| matches!(p.fill, crate::event_text::Fill::GameNamed(_))) {
            a3_files::rch::load_string_table(&self.data.dir.join("deb/MeineDialoge.rch")).unwrap_or_default()
        } else {
            Default::default()
        };
        let game = |id: u16| game.get(&id).cloned().unwrap_or_default();
        for p in posted {
            let dialog = {
                let state = self.state();
                let Some(records) = state.records.as_ref() else { return Ok(()) };
                if crate::event_text::quiet(records) {
                    return Ok(());
                }
                crate::event_text::make(records, &texts, &game, &self.data.rules.words.first_names, &p).dialog()
            };
            self.ask(Request::with(dialog, Args::Event(p)))?;
        }
        Ok(())
    }

    fn open_events_on(&self, day: usize) -> Result<(), Gone> {
        let managers = self.season(|s| s.managers.len()).unwrap_or(0);
        for n in 0..managers {
            let booked = {
                let mut state = self.state();
                let state = &mut *state;
                let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_ref())
                else {
                    return Ok(());
                };
                season.current = n;
                records
                    .human_slot(n)
                    .and_then(|slot| records.calendars.get(slot))
                    .is_some_and(|c| {
                        let entry = c.day(day);
                        entry.kind == CALENDAR_EVENT && entry.player == OPEN_DAY_EVENT
                    })
            };
            if booked {
                self.ask(Request::new(OPEN_DAY))?;
            }
        }
        self.season(|s| s.current = 0);
        Ok(())
    }

    /// The talk over a board's crisis (`CMyStartDialog::FUN_006d36bd`,
    /// at the head of the turn): while the manager's marks still carry
    /// the crisis, the alert names his club's president, dialog 440
    /// then holds the talk, and the third round's answer costs the
    /// manager's standing — its fourth the club's ultimatum with it.
    /// The talk's lines pick their wording by the seeds drawn here
    /// (`DAT_01ba9ecc`), the table's words per human and round.
    fn president_talk(&self) -> Result<(), Gone> {
        let Some(slot) = (|| {
            let guard = self.state();
            let season = guard.season.as_ref()?;
            let records = guard.records.as_ref()?;
            records
                .human_slot(season.current)
                .filter(|&slot| crate::board_election::crisis_waits(records, slot))
        })() else {
            return Ok(());
        };
        // The alert's opening is drawn first, then its text names the
        // president; the talk's seeds draw after it.
        let Some(intro) = self.season(|s| crate::board_election::talk_intro(&mut s.random)) else {
            return Ok(());
        };
        let Some(club) = ({
            let guard = self.state();
            guard
                .records
                .as_ref()
                .and_then(|records| crate::board_election::club_of(records, slot))
        }) else {
            return Ok(());
        };
        self.ask(Request::with(NOTICE, Args::PresidentWords { intro, club }))?;
        let Some(seeds) = ({
            let mut guard = self.state();
            let state = &mut *guard;
            match (state.records.as_ref(), state.season.as_mut()) {
                (Some(records), Some(season)) => Some(crate::board_election::talk_seeds(
                    records,
                    slot,
                    &mut season.random,
                )),
                _ => None,
            }
        }) else {
            return Ok(());
        };
        let answer = self.ask(Request::with(PRESIDENT_TALK, Args::PresidentTalk { club, seeds }))?;
        // Only the third round's answer counts (`FUN_006d36bd` reads
        // the table word of that round); a talk broken off leaves the
        // choice at nought, and the tail marks the crisis talked out
        // either way.
        let choice = match answer {
            Reply::Choice(k) => k,
            _ => usize::MAX,
        };
        let mut guard = self.state();
        if let Some(records) = guard.records.as_mut() {
            crate::board_election::talk_after(records, slot, choice);
        }
        Ok(())
    }

    /// The week after the turns: its screen. The week of a match now runs
    /// with the rest — the league matchdays are played as the days pass.
    fn start_week(&self, season: &mut Season) -> u16 {
        season.current = 0;
        season.start_week();
        let clubs = season.managers.iter().filter(|m| m.club.is_some()).count();
        WEEKS[clubs.min(WEEKS.len() - 1)]
    }

    /// The current manager's turn, on the main screens with the menu bar or
    /// in the office, until it is ended; false once the game is given up.
    /// `club` is the club's turn (event 100, `FUN_00650b84`) rather than
    /// the manager's own (0x65, `FUN_0065270d`).
    fn turn(&self, club: bool) -> Result<bool, Gone> {
        let Some(mut screen) = self.season(|s| self.turn_screen(s, club)) else { return Ok(true) };
        if club {
            self.club_turn_opens()?;
        }
        // The office and the text menu open the screens without the bar,
        // and the screen's OK leads back to them (`FUN_00652a86`'s loop
        // head, request byte 0 nought); built for the tactics alone.
        let menu = [OFFICE, GRAND_OFFICE, TEXT_MENU].contains(&screen).then_some(screen);
        let mut args = Args::None;
        loop {
            match self.ask(Request::with(screen, args))? {
                Reply::Goto(next) => {
                    let from_menu = menu == Some(screen);
                    screen = self.season(|s| line_up_view(s, next)).unwrap_or(next);
                    args = if from_menu && screen == TACTICS { Args::FromMenu } else { Args::None };
                }
                Reply::Ok if args == Args::FromMenu => {
                    screen = menu.unwrap_or(screen);
                    args = Args::None;
                }
                // "Spiel beenden": the career ends as "Karriereende" ends
                // it, at once, and the cycle with it — and the program,
                // before the highscores can show it, as the original's
                // goes straight to its extro.
                Reply::Quit => {
                    self.careers_end();
                    return Err(Gone);
                }
                // "Neues Spiel": its flag 8 ends the game cycle, and the
                // main loop goes back to the start menu (`FUN_00788115`).
                Reply::NewGame => return Ok(false),
                _ => {
                    // The turn does not end for a national coach whose
                    // squad is too small for his team's match this week:
                    // the week hub asks an international window on the
                    // week's Wednesday too, alerts with text 4966, and
                    // code −1600 opens his menu again (`FUN_00650b84` asm
                    // 0x6523d3); the manager's own hub gates on the match
                    // alone and alerts for nothing (`FUN_0065270d` asm
                    // 0x65292f).
                    let nation = self.season(|s| s.manager().and_then(|m| m.national_team)).flatten();
                    let blocked = nation.is_some_and(|nation| {
                        let guard = self.state();
                        guard.records.as_ref().is_some_and(|records| {
                            if club {
                                national::squad_blocks_turn(
                                    records,
                                    &self.data.calendar,
                                    nation as i16,
                                )
                            } else {
                                national::squad_blocks_clubless_turn(records, nation as i16)
                            }
                        })
                    });
                    if !blocked {
                        return Ok(true);
                    }
                    if club {
                        self.ask(Request::with(NOTICE, Args::Text(NOT_ENOUGH_PLAYERS)))?;
                    }
                    screen = NATIONAL_MENU;
                    args = Args::None;
                }
            }
        }
    }

    /// What the club's hub shows before its screen, in its order
    /// (`FUN_00650b84`); the manager's own hub opens none of it.
    fn club_turn_opens(&self) -> Result<(), Gone> {
        self.turn_opens();
        // The next match within the week is announced before all else, when
        // "Spielankündigung vor jedem Spiel" is on (`FUN_00650b84`).
        if let Some(announcement) = self.announcement() {
            self.ask(Request::new(announcement))?;
        }
        // Then the records he broke, a window each over the 3D picture
        // (`FUN_00650b84` asm 0x65116f).
        for broken in self.records_broken() {
            self.ask(Request::with(crate::render::RENDER, Args::Render(broken)))?;
        }
        // Then NORACSA's hits, when the week start searched the request
        // and found any (asm 0x651221, before the scouts' return). The
        // dialog leaves the request as it stands; the next week start
        // ends it.
        if self.noracsa_found() {
            self.ask(Request::new(dialogs::NORACSA_SUCCESS))?;
        }
        // A manager with a note on his page reads it before his turn screen:
        // the hub opens the notepad, and only then its own dialog — office,
        // text menu or line-up, all guarded by the same `strlen`
        // (`CMyStartDialog::FUN_00650b84`; behind them the manager's
        // turn flag — record +0x2128, nought since the week's end, the
        // turn setting it again right after this block).
        // Each man of his squad without a number gets one, a dialog each
        // in the squad's order (`FUN_00650b84`'s loop before the fan
        // article windows); the dialog writes it.
        for id in self.unnumbered() {
            self.ask(Request::with(NEW_SHIRT, Args::Record(id)))?;
        }
        // The president calls in the manager whose board crisis still
        // waits, before the notepad (`CMyStartDialog::FUN_006d36bd`).
        self.president_talk()?;
        if self.a_note_waits() {
            self.ask(Request::new(NOTEPAD))?;
        }
        Ok(())
    }

    /// The current manager's club and its merchandise range's offer of a
    /// new kind, the week's proposal (+0xc96 at nought or more) when one
    /// stands (`FUN_00614089` into `CMyStartDialog`'s local).
    fn merch_offer(&self) -> Option<(usize, u16, u16, i16)> {
        let (slot, index) = self.season(|s| s.manager().and_then(|m| m.club)).flatten()?;
        let nation = self.data.world.country(slot)?.nation;
        let number = u16::try_from(index).ok()?;
        let guard = self.state();
        let records = guard.records.as_ref()?;
        let range = records
            .team(nation, number)
            .and_then(|team| crate::merchandise::Range::of(records, team))?;
        (range.offer() >= 0).then(|| (slot, nation, number, range.offer()))
    }

    /// The window's answer: its OK takes the offered kind into the range
    /// (`FUN_00610ed0`, stock nought — the alert for a fortieth article,
    /// text 0xf2c, is left out with the scarves window), and either way
    /// the offer ends and the range is written back (`FUN_00650b84`'s −1
    /// and `FUN_0061412d`).
    fn merch_answer(&self, (slot, nation, number, offer): (usize, u16, u16, i16), took: bool) {
        let mut guard = self.state();
        let Some(records) = guard.records.as_mut() else { return };
        let Some(mut range) = records
            .team(nation, number)
            .and_then(|team| crate::merchandise::Range::of(records, team))
        else {
            return;
        };
        if took {
            // The offer's own window's opening strips `FOUND_ALONE`'s
            // bit before its OK reads the kind; a duplicate kind or a
            // full range changes nothing (`FUN_00610ed0`'s 100-up and
            // 0xffff answers).
            let kind = usize::try_from(offer & 0xff).unwrap_or(0);
            range.take(records, &self.data.rules.merchandise, kind, 0);
        }
        range.end_offer();
        range.write(records, slot);
    }

    /// The manager record's turn flag (+0x2128): his turn sets it
    /// (`FUN_006a5b81` behind `FUN_006971c7` in `CMyStartDialog`'s
    /// opening), the week's end noughts every manager's again
    /// (`FUN_0064e40f`'s loop), and the day's news reads the nought
    /// before the scarves window (`FUN_006a5b60`).
    const TURN_FLAG: usize = 0x2128;

    /// Whether the scarves window waits on this news (`FUN_00650b84`):
    /// the season's 84th half week, the current manager's turn flag at
    /// nought, and his club's range gate (`merchandise::scarves_may_open`).
    fn scarves_wait(&self) -> bool {
        let guard = self.state();
        let (Some(records), Some(season)) = (guard.records.as_ref(), guard.season.as_ref()) else {
            return false;
        };
        if records.globals.half_weeks() != crate::merchandise::SCARVES_HALF_WEEK {
            return false;
        }
        if records.managers.get(season.current).is_some_and(|m| m.get::<u32>(Self::TURN_FLAG) != 0) {
            return false;
        }
        let Some((slot, index)) = season.manager().and_then(|m| m.club) else {
            return false;
        };
        let Some(nation) = self.data.world.country(slot).map(|c| c.nation) else {
            return false;
        };
        let Ok(number) = u16::try_from(index) else {
            return false;
        };
        let Some(team) = records.team(nation, number) else {
            return false;
        };
        crate::merchandise::Range::of(records, team)
            .is_some_and(|range| crate::merchandise::scarves_may_open(team, &range))
    }

    /// The flag set again once the news passed its window: the original
    /// sets it on the turn's opening (`FUN_006a5b81`), while the
    /// replica's news hook runs on every day of the week — set here
    /// after the read, the window comes once a week like the turn.
    fn scarves_turned(&self) {
        let mut guard = self.state();
        let Some(current) = guard.season.as_ref().map(|s| s.current) else {
            return;
        };
        if let Some(records) = guard.records.as_mut() {
            if let Some(manager) = records.managers.get_mut(current) {
                manager.put::<u32>(Self::TURN_FLAG, 1);
            }
        }
    }

    /// Where a manager's turn opens: the office for one who chose it — the
    /// grand one for the grandest clubs — the text menu for one who chose
    /// that, else the line-up, or the dressing room for a manager without
    /// a club.
    /// The club's turn opens with its men's listing marks read off the
    /// transfer list ([`crate::transfers::mark_listed`]), then on its next
    /// opponent (`FUN_00650b84`): a
    /// computer opponent lined up by his co-trainer (`FUN_0042a76e`,
    /// [`crate::autolineup::line_up_computer`]), and at the end of the
    /// turn's opening the tactics' marking laid against his eleven where
    /// no pair stands yet (`FUN_006971c7`,
    /// [`crate::marking::lay_by_tactics`]), the club's screens taking it.
    /// The men's marks for the next match (`FUN_0062f609` with the club's
    /// next kind) wait: the replica's league cards keep their own
    /// suspension, which the league ban the marks read does not hold.
    fn turn_opens(&self) {
        let mut guard = self.state();
        let state = &mut *guard;
        let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) else { return };
        let Some((slot, index)) = season.manager().and_then(|m| m.club) else { return };
        let Some(nation) = self.data.world.country(slot).map(|c| c.nation) else { return };
        let Ok(number) = u16::try_from(index) else { return };
        let Some(squad) = records.team(nation, number).map(|t| t.players()) else { return };
        crate::transfers::mark_listed(records, &squad);
        let Some(team) = records.team(nation, number) else { return };
        let (country, opponent) = (u16::from(team.next_country()), team.next_number());
        let Ok(opponent) = u16::try_from(opponent) else { return };
        if country == 0 || records.team(country, opponent).is_none() {
            return;
        }
        crate::autolineup::line_up_computer(records, &self.data, country, opponent);
        crate::marking::lay_by_tactics(records, &self.data.rules.pitch, (nation, number), (country, opponent));
        if let (Some(club), Some(team)) = (season.clubs.get_mut(&(slot, index)), records.team(nation, number)) {
            club.marking = crate::marking::Marking::of(team);
        }
    }

    fn noracsa_found(&self) -> bool {
        let guard = self.state();
        let (Some(season), Some(records)) = (guard.season.as_ref(), guard.records.as_ref()) else { return false };
        records
            .human_slot(season.current)
            .and_then(|slot| records.managers.get(slot))
            .is_some_and(|m| crate::noracsa::Wanted::of(m).found())
    }

    /// The screen a turn opens on: the manager's own hub (`club` false,
    /// `FUN_0065270d`) has only the plain office, the text menu and the
    /// dressing room, whether he has a club or not.
    fn turn_screen(&self, season: &Season, club: bool) -> u16 {
        let Some(manager) = season.manager() else { return DRESSING_ROOM };
        if manager.menu == TEXT_MENU_CHOICE {
            return TEXT_MENU;
        }
        if manager.menu == OFFICE_MENU {
            let club = manager
                .club
                .filter(|_| club)
                .and_then(|(slot, c)| self.data.world.country(slot)?.clubs.get(c));
            return if club.is_some_and(|c| c.class >= GRAND_CLASS) {
                GRAND_OFFICE
            } else {
                OFFICE
            };
        }
        if club && manager.club.is_some() { line_up_view(season, LINEUP) } else { DRESSING_ROOM }
    }

    /// Works on a manager's club's record, by its index among the teams.
    fn on_club<T>(&self, manager: usize, work: impl FnOnce(&mut Records, usize) -> T) -> Option<T> {
        let mut state = self.state();
        let (slot, number) = state.season.as_ref()?.managers.get(manager)?.club?;
        let nation = self.data.world.country(slot)?.nation;
        let records = state.records.as_mut()?;
        let i = records.team_index(nation, u16::try_from(number).ok()?)?;
        Some(work(records, i))
    }

    /// A human club's season start on its records: cleared and planned
    /// before the talks ([`crate::settlement::start_human_season`]), its
    /// plan's rest after the preparation
    /// ([`crate::settlement::finish_human_season`]).
    fn plan_human_season(&self, manager: usize, finish: bool) {
        let mut state = self.state();
        let state = &mut *state;
        let Some(season) = state.season.as_mut() else { return };
        let Some((slot, number)) = season.managers.get(manager).and_then(|m| m.club) else { return };
        let Some(nation) = self.data.world.country(slot).map(|c| c.nation) else { return };
        let Some(records) = state.records.as_mut() else { return };
        let Some(i) = u16::try_from(number).ok().and_then(|n| records.team_index(nation, n)) else { return };
        if finish {
            let rules = &self.data.rules;
            crate::settlement::finish_human_season(records, i, &mut season.random, Some(&rules.forecast), Some(&rules.discipline.mood));
        } else {
            crate::settlement::start_human_season(records, i, &mut season.random);
        }
    }

    /// The season start's talks a manager left unticked, signed by the
    /// computer (`FUN_006741be`); whether the European TV talks follow —
    /// their box ticked and the club in Europe (team +0x110 0x4000,
    /// `FUN_0069a2e5`) —, the offer's two sums then cleared for them
    /// (`FUN_00671d57`: club +0x5e8, +0x5ec).
    fn leave_talks(&self, manager: usize, ticked: [bool; 6]) -> bool {
        let mut state = self.state();
        let state = &mut *state;
        let Some(season) = state.season.as_mut() else { return false };
        let Some((slot, number)) = season.managers.get(manager).and_then(|m| m.club) else { return false };
        let Some(nation) = self.data.world.country(slot).map(|c| c.nation) else { return false };
        let Some(records) = state.records.as_mut() else { return false };
        let Some(i) = u16::try_from(number).ok().and_then(|n| records.team_index(nation, n)) else { return false };
        crate::settlement::sign_left_talks(records, i, ticked, &mut season.random);
        let team = &mut records.teams[i];
        let talks = ticked[5] && crate::finances::in_europe(team);
        if talks {
            for at in [0x5e8, 0x5ec] {
                team.put::<i32>(at + crate::finances::CLUB_TO_TEAM, 0);
            }
        }
        talks
    }

    /// The announcement the current manager's turn opens with, if any: the
    /// game's switch for it on (`0xb5d13e`), and his club's next match
    /// within a week of today (club +0xb46, +0xb44) — 358 for a league
    /// match, else 201.
    fn announcement(&self) -> Option<u16> {
        let state = self.state();
        let (season, records) = (state.season.as_ref()?, state.records.as_ref()?);
        let (slot, number) = season.manager()?.club?;
        let nation = self.data.world.country(slot)?.nation;
        let team = records.team(nation, u16::try_from(number).ok()?)?;
        let today = records.globals.day() as i16;
        let due = records.globals.game_options()[ANNOUNCE_OPTION] == ON
            && team.next_country() != 0
            && team.next_day() < today + ANNOUNCE_AHEAD;
        let league = team.next_kind() == LEAGUE_MATCH;
        due.then_some(if league { LEAGUE_ANNOUNCEMENT } else { MATCH_ANNOUNCEMENT })
    }

    /// The records the current manager broke that open their windows, his
    /// word of them cleared: the club manager's hub alone looks
    /// (`FUN_00650b84`), not the clubless one (`FUN_0065270d`) nor the
    /// turns before the matches (`FUN_00652a86`) — save "Toni", saved in
    /// such a turn with the record set, opens on its line-up in the
    /// original and shows the record at the next turn.
    fn records_broken(&self) -> Vec<crate::render::Broken> {
        let mut guard = self.state();
        let state = &mut *guard;
        let (Some(season), Some(records)) = (state.season.as_ref(), state.records.as_mut()) else {
            return Vec::new();
        };
        if season.before_match || season.manager().and_then(|m| m.club).is_none() {
            return Vec::new();
        }
        let Some(slot) = records.human_slot(season.current) else { return Vec::new() };
        crate::render::take_broken(records, slot)
    }

    /// The current club manager's men without a shirt number, as his
    /// turn finds them ([`crate::shirts::unnumbered`]): the club's hub
    /// alone looks here, as the turns before the matches are not built.
    fn unnumbered(&self) -> Vec<u16> {
        let state = self.state();
        let (Some(season), Some(records)) = (state.season.as_ref(), state.records.as_ref()) else {
            return Vec::new();
        };
        let Some((slot, number)) = season.manager().and_then(|m| m.club) else { return Vec::new() };
        let Some(nation) = self.data.world.country(slot).map(|c| c.nation) else { return Vec::new() };
        let Some(team) = u16::try_from(number).ok().and_then(|n| records.team(nation, n)) else {
            return Vec::new();
        };
        crate::shirts::unnumbered(records, &team.players())
    }

    /// Whether the current manager left text on his notepad page: what
    /// the hub's `strlen` of `DAT_008ed400 + (human − 1) × 0x420` tests.
    fn a_note_waits(&self) -> bool {
        let state = self.state();
        let Some(season) = state.season.as_ref() else { return false };
        let Some(records) = state.records.as_ref() else { return false };
        records
            .human_slot(season.current)
            .and_then(|page| records.notes.get(page))
            .is_some_and(|note| !note.text().is_empty())
    }

    /// A saved game: read, and on with its weeks; for a network game, where
    /// it would be hosted.
    fn load(&mut self) -> Result<(), Gone> {
        if !self.ok(LOAD)? {
            return Ok(());
        }
        if self.state().mode == Mode::ServerLoad {
            return self.network_games();
        }
        let name = self.state().save.clone().unwrap_or_default();
        let path = self.data.dir.join("saves").join(format!("{name}.an3"));
        let records = match Save::read(&path).and_then(Records::from_save) {
            Ok(records) => records,
            Err(err) => {
                warn!("{}: {err}", path.display());
                return Ok(());
            }
        };
        let season = load::season(&records, &self.data, Random::new((self.seed)()));
        info!("Spielstand \"{name}\" geladen: Tag {}, {}", season.day, season.date());
        {
            let mut state = self.state();
            state.season = Some(season);
            // The play time it was saved with (`0xae6e34`), counting on from
            // now (`0xae6e30`).
            let stored = records.block(a3_files::an3::REAL_TIME[0]).and_then(|b| b.get(..4));
            let stored = stored.map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
            state.play.game_loaded(stored);
            state.records = Some(records);
        }
        self.weeks(false)
    }

    /// A network game: the player's name, the details for hosting one, and
    /// the list of games.
    fn network(&mut self) -> Result<(), Gone> {
        if !self.ok(NET_NAME)? {
            return Ok(());
        }
        if self.state().mode != Mode::Client && !self.ok(NET_DETAILS)? {
            return Ok(());
        }
        self.network_games()
    }

    fn network_games(&mut self) -> Result<(), Gone> {
        if !self.ok(NET_GAMES)? {
            return Ok(());
        }
        // Once the game is hosted or joined, the engine asks which of its
        // players to take over (step 0x27, `FUN_006c112f` from `FUN_006c11ba`
        // and `FUN_006c1857`) — the host of a saved game first for the save
        // to host, step 0x26, which the replica's `load` already asked up
        // front; hosting a new game never brings it (`FUN_006c11ba` with
        // `param_1` 0 never sends 0x26 or 0x27).
        if self.state().mode != Mode::ServerNew && !self.ok(LOAD_SELECT)? {
            return Ok(());
        }
        would_start("Netzwerkspiel");
        Ok(())
    }
}

/// A turn the week start posts (`FUN_0064e40f`): his club's (event 100),
/// the manager's own hub (0x65) — the turn of a man without a club, or
/// the one posted when nobody else has a turn — or a coach's national
/// week turn (0xc1) for his nation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Turn {
    Club(usize),
    Manager(usize),
    National(usize, u16),
}

/// The line-up in the view the current manager has it in: on the pitch or
/// as a list (`FUN_006a5ba7`, every turn's hub); any other screen as it is.
fn line_up_view(season: &Season, screen: u16) -> u16 {
    let manager = season.manager();
    match screen {
        LINEUP if manager.is_some_and(|m| m.list_view) => LINEUP_LIST,
        SHORT_TRAINING if manager.is_some_and(|m| m.training_pictures) => TRAINING_PICTURES,
        _ => screen,
    }
}

/// Where the game itself would begin, which is not built yet; back to the
/// start menu.
fn would_start(what: &str) {
    info!("{what}: here the game itself would begin; back to the start menu");
}

/// Whether the week's end rolls the autosaves: the options' switch on byte
/// 0x0f standing on (`DAT_00b5d14b`), and byte 0x1f (`DAT_00b5d15b`, the
/// dressing room's spinner 6348) telling every how many weeks — its zero
/// saving every week (`FUN_0064e40f` weighing half of `0xb5cbd2`).
fn autosave_due(options: &[u8; 39], weeks: usize) -> bool {
    let every = usize::from(options[AUTOSAVE_WEEKS]);
    options[AUTOSAVE] == ON && (every == 0 || weeks % every == 0)
}

/// `FUN_006ecfeb` over the game's saves: `DeleteFileA` on the oldest
/// `Auto2.an3`, `Auto1.an3` renamed into its place and `Autos.an3` into
/// `Auto1`'s, and the bytes written as the fresh `Autos.an3`.
fn roll_autosaves(saves: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::remove_file(saves.join("Auto2.an3"))
        .or_else(|err| if err.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(err) })?;
    for (from, to) in [("Auto1.an3", "Auto2.an3"), ("Autos.an3", "Auto1.an3")] {
        std::fs::rename(saves.join(from), saves.join(to))
            .or_else(|err| if err.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(err) })?;
    }
    std::fs::write(saves.join("Autos.an3"), bytes)
}

/// What the other humans' records hold of a human, by his number: +0x1b0.
const NAMES_HUMAN_AT: usize = 0x1b0;
/// The field after the team's `engaged`, which goes with it.
const ENGAGED_WITH_AT: usize = 0xb0;

/// The human of `slot` leaves the records (`FUN_006a40ce` and what
/// `FUN_006c5190` does around it): the humans after him in the order move
/// up a place, which leaves −1 at its end, and his slot closes — only
/// when he stands in the order at all; the humans count one fewer; the
/// other humans' +0x1b0 and the clubs that engaged him for next season let
/// go of his number.
fn leave(records: &mut Records, slot: usize) {
    let human = slot as i16 + 1;
    let mut order = records.globals.order();
    if let Some(at) = order.iter().position(|&h| h == human) {
        order.copy_within(at + 1.., at);
        order[order.len() - 1] = -1;
        records.globals.set_order(order);
        let mut slots = records.globals.slots();
        slots[slot] = 0;
        records.globals.set_slots(slots);
    }
    records.globals.set_humans(records.globals.humans().saturating_sub(1));
    for manager in &mut records.managers {
        if manager.get::<i16>(NAMES_HUMAN_AT) == human {
            manager.put(NAMES_HUMAN_AT, 0i16);
        }
    }
    for team in &mut records.teams {
        if team.engaged() == -human {
            team.set_engaged(0);
            team.put(ENGAGED_WITH_AT, 0i16);
        }
    }
}

/// The PC's clock date, as `GetSystemTime` gives it (UTC): day, month,
/// year (`FUN_006d4d20`).
fn clock_date() -> (u8, u8, u16) {
    use chrono::Datelike;
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let today = chrono::DateTime::from_timestamp(secs, 0).unwrap_or_default().date_naive();
    (today.day() as u8, today.month() as u8, today.year() as u16)
}

/// Whether the doctor ends the game of the human at record `slot`
/// (`FUN_006fceff`): he plays the real career, and his age has passed
/// the age he set for himself (`FUN_006a54d0` asking it of his
/// birthday, against his record's +0x11c, eighty by
/// [`crate::land_managers`]).
fn doctor_ends(records: &Records, slot: usize, today: chrono::NaiveDate) -> bool {
    let manager = &records.managers[slot];
    if manager.mode() != crate::highscore::CAREER {
        return false;
    }
    let born = chrono::NaiveDate::from_ymd_opt(
        i32::from(manager.birth_year()),
        u32::from(manager.birth_month()),
        u32::from(manager.birth_day()),
    );
    crate::autolineup::age(born, today) > i32::from(manager.age_limit())
}

/// Whether the game's fixed length has run out for the human at record
/// `slot` (`FUN_006fd1ef`, which `FUN_006fd099` asks of every human
/// playing neither the career nor on without end): the mode's seasons
/// are through with him — one past the season he started in when he
/// started it whole, its last week written; two past it when he joined
/// midway, the week he joined standing by the game's day.
fn length_over(records: &Records, slot: usize) -> bool {
    let mode = records.globals.mode();
    let manager = &records.managers[slot];
    if mode >= crate::highscore::CAREER || manager.mode() >= crate::highscore::CAREER {
        return false;
    }
    let seasons = crate::highscore::seasons(mode).unwrap_or(0);
    let (today, week) = (
        i32::from(records.globals.seasons()),
        i32::from(records.globals.day()),
    );
    let (start, joined) = (
        i32::from(manager.get::<i16>(0x12c)),
        i32::from(manager.get::<i16>(0x12e)),
    );
    if joined == 0 {
        today - seasons + 1 == start && week > 0x16b
    } else {
        today - seasons + 2 == start && joined <= week
    }
}

#[cfg(test)]
mod tests {
    /// The season ends on day 343 at the 98th half week; in a year a
    /// tournament closes (2025/26, the World Cup's) three weeks later, on
    /// day 364 — not at the top league's last matchday (day 322 in A's
    /// season).
    #[test]
    fn the_season_ends_at_its_half_week() {
        use super::season_ends_on;
        assert!(!season_ends_on(322, 2024));
        assert!(!season_ends_on(342, 2024));
        assert!(season_ends_on(343, 2024));
        assert!(!season_ends_on(322, 2025));
        assert!(!season_ends_on(343, 2025));
        assert!(!season_ends_on(363, 2025));
        assert!(season_ends_on(364, 2025));
    }

    use super::*;

    #[test]
    fn the_week_rolls_the_autosaves_on_the_options() {
        let mut options = [0_u8; 39];
        assert!(!autosave_due(&options, 1), "the switch off keeps them away");
        options[AUTOSAVE] = ON;
        options[AUTOSAVE_WEEKS] = 1;
        for weeks in 1..=12 {
            assert!(autosave_due(&options, weeks), "week {weeks}");
        }
        options[AUTOSAVE_WEEKS] = 0;
        assert!(autosave_due(&options, 7), "no number means every week");
        options[AUTOSAVE_WEEKS] = 3;
        assert!(autosave_due(&options, 6) && autosave_due(&options, 9));
        assert!(!autosave_due(&options, 7) && !autosave_due(&options, 8));
    }

    #[test]
    fn three_rolling_autosaves() {
        let dir = std::env::temp_dir().join("a3-autosave-roll");
        let saves = dir.join("saves");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::write(saves.join("Toni.an3"), b"the manager's own").unwrap();
        let kept = |name: &str| std::fs::read(saves.join(name)).unwrap();
        for week in 1..=4 {
            roll_autosaves(&saves, format!("save {week}").as_bytes()).unwrap();
            assert_eq!(kept("Autos.an3"), format!("save {week}").as_bytes());
        }
        // The fourth roll dropped the first: three saves remain around,
        // the newest first, and the manager's own file untouched.
        assert_eq!(kept("Autos.an3"), b"save 4");
        assert_eq!(kept("Auto1.an3"), b"save 3");
        assert_eq!(kept("Auto2.an3"), b"save 2");
        assert_eq!(kept("Toni.an3"), b"the manager's own");
        assert_eq!(std::fs::read_dir(&saves).unwrap().count(), 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The tournament's weeks begin with the tick to 0x62 in a year a
    /// tournament closes; an even start year ends its season there.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_closing_tournament_takes_the_last_weeks() {
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        for (year, half_weeks, closing) in
            [(2025, 0x61, false), (2025, 0x62, true), (2025, 0x67, true), (2024, 0x62, false), (2024, 0x30, false)]
        {
            records.globals.set_start_year(year);
            records.globals.set_half_weeks(half_weeks);
            assert_eq!(tournament_week(&records), closing, "{year}, half week {half_weeks:#x}");
        }
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_autosave_holds_the_loaded_game() {
        let dir = std::env::temp_dir().join("a3-autosave-save");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records =
            Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        records.globals.set_half_weeks(2);
        let options = records.globals.game_options();
        assert!(autosave_due(&options, usize::from(records.globals.half_weeks()) / 2));
        let bytes = records.to_save().to_bytes_stored().unwrap();
        roll_autosaves(&dir, &bytes).unwrap();
        let rolled = Save::parse(&std::fs::read(dir.join("Autos.an3")).unwrap()).unwrap();
        assert!(a3_files::an3::compare(&rolled, &records.to_save()).blocks.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The doctor ends the game of a career manager grown past the age
    /// he set, and no one else's (`FUN_006fceff`); the fixed game's
    /// length runs out one past the season its man started in, its last
    /// week written, two past it with a joining week (`FUN_006fd1ef`).
    #[test]
    fn the_doctor_and_the_games_length() {
        use super::{doctor_ends, length_over};
        let mut records = Records::blank();
        records.globals.set_mode(9);
        records.managers[0].set_mode(9);
        records.managers[0].set_age_limit(80);
        records.managers[0].set_birth_year(1945);
        records.managers[0].set_birth_month(7);
        records.managers[0].set_birth_day(1);
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        assert!(doctor_ends(&records, 0, today));
        records.managers[0].set_birth_year(1980);
        assert!(!doctor_ends(&records, 0, today));
        records.managers[0].set_mode(1);
        records.managers[0].set_birth_year(1945);
        assert!(!doctor_ends(&records, 0, today));
        // Two seasons long, started whole in the game's first: through
        // with the second, past its year's 363rd day.
        records.globals.set_mode(1);
        records.managers[0].put(0x12c, 1u16);
        records.managers[0].put(0x12e, 0u16);
        records.globals.set_seasons(2);
        records.globals.set_day(340);
        assert!(!length_over(&records, 0));
        records.globals.set_day(370);
        assert!(length_over(&records, 0));
        // Joined midway in the second season: two past it, his joining
        // week standing by the game's day.
        records.managers[0].put(0x12c, 3u16);
        records.managers[0].put(0x12e, 100u16);
        records.globals.set_seasons(2);
        records.globals.set_day(370);
        assert!(!length_over(&records, 0));
        records.globals.set_seasons(3);
        assert!(length_over(&records, 0));
        records.globals.set_day(99);
        assert!(!length_over(&records, 0));
        // The career and a game played on without end hear neither.
        records.globals.set_day(370);
        records.globals.set_mode(9);
        assert!(!length_over(&records, 0));
        records.globals.set_mode(10);
        assert!(!length_over(&records, 0));
    }
}
