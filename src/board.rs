//! The boxes on the home page: which ones, how large, and how the others make room for the one being moved.
//! Everything is counted in cells of a grid that is four wide.
use serde::{Deserialize, Serialize};

pub const WIDE: i32 = 4;
/// Nobody needs more rows than this, and a broken file can't ask for a thousand.
const TALL: i32 = 12;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub struct Kind {
    pub id: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    /// The sizes it can have. The first is the one it starts with.
    pub sizes: &'static [(i32, i32)],
}

const fn kind(id: &'static str, name: &'static str, detail: &'static str, sizes: &'static [(i32, i32)]) -> Kind {
    Kind { id, name, detail, sizes }
}

/// In the order they are listed.
pub const ALL: [Kind; 14] = [
    kind("music", "Music", "What is playing, with its buttons", &[(2, 1), (1, 1), (2, 2)]),
    kind("clock", "Clock", "Opens your time zones", &[(1, 1), (2, 1), (2, 2)]),
    kind("date", "Calendar", "Today, or the whole month when it is large", &[(1, 1), (2, 2)]),
    kind("apps", "Apps", "Pinned and recent ones", &[(2, 1), (1, 1)]),
    kind("todo", "To-do", "The next things on your list", &[(2, 1), (1, 1), (2, 2)]),
    kind("games", "Steam games", "The ones you played last, one click to play", &[(2, 1), (1, 1), (2, 2), (4, 1)]),
    kind("pc", "This PC", "Processor, memory and graphics card", &[(2, 1), (1, 1)]),
    kind("battery", "Batteries", "Your wireless mouse, headset, controller and more", &[(2, 1), (1, 1), (2, 2)]),
    kind("disk", "Storage", "Free space on your drives", &[(2, 1), (1, 1)]),
    kind("focus", "Focus timer", "Start and pause it from here", &[(1, 1), (2, 1)]),
    kind("clip", "Clipboard", "The last things you copied", &[(2, 1), (2, 2)]),
    kind("quick", "Quick buttons", "Screenshot, mute mic, next theme and lock", &[(2, 1), (1, 1)]),
    kind("ask", "Ask AI", "Opens your question in ChatGPT or Claude", &[(2, 1), (4, 1)]),
    kind("jarvis", "Ask Jarvis", "Type to Jarvis and read its answer", &[(4, 1), (2, 1)]),
];

pub fn usual() -> Vec<Spot> {
    let spot = |id: &str, x, y, w| Spot { id: id.into(), x, y, w, h: 1 };
    vec![spot("music", 0, 0, 2), spot("clock", 2, 0, 1), spot("date", 3, 0, 1), spot("apps", 0, 1, 2), spot("todo", 2, 1, 2)]
}

pub fn rows(board: &[Spot]) -> i32 {
    board.iter().map(|s| s.y + s.h).max().unwrap_or(0)
}

fn kind_of(id: &str) -> Option<&'static Kind> {
    ALL.iter().find(|k| k.id == id)
}

fn free(board: &[Spot], x: i32, y: i32, w: i32, h: i32) -> bool {
    x >= 0 && y >= 0 && x + w <= WIDE && !board.iter().any(|s| x < s.x + s.w && s.x < x + w && y < s.y + s.h && s.y < y + h)
}

/// The free place for this box that is closest to where it was. There always is one below everything else.
fn near(board: &[Spot], s: &Spot) -> Spot {
    let places = (0..=rows(board).max(s.y)).flat_map(|y| (0..=WIDE - s.w).map(move |x| (x, y)));
    let (x, y) = places.filter(|(x, y)| free(board, *x, *y, s.w, s.h)).min_by_key(|(x, y)| ((y - s.y).abs() * WIDE + (x - s.x).abs(), *y, *x)).unwrap_or((0, rows(board)));
    Spot { x, y, ..s.clone() }
}

/// The first free place, read like text.
fn first(board: &[Spot], s: &Spot) -> Spot {
    near(board, &Spot { x: 0, y: 0, ..s.clone() })
}

/// Takes out rows with nothing in them.
fn close_up(board: &mut [Spot]) {
    for y in (0..rows(board)).rev() {
        if !board.iter().any(|s| (s.y..s.y + s.h).contains(&y)) {
            board.iter_mut().filter(|s| s.y > y).for_each(|s| s.y -= 1);
        }
    }
}

/// Puts one box where it is wanted. The others stay where they are if they can. If that takes more rows than it did
/// before, they close ranks around it instead, when that is shorter.
fn settle(board: &[Spot], fixed: Spot) -> Vec<Spot> {
    let mut others: Vec<&Spot> = board.iter().filter(|s| s.id != fixed.id).collect();
    others.sort_by_key(|s| (s.y, s.x));
    let lay = |place: fn(&[Spot], &Spot) -> Spot, stay: bool| {
        let mut out = vec![fixed.clone()];
        let (keep, moved): (Vec<&Spot>, Vec<&Spot>) = others.iter().partition(|s| stay && free(&out, s.x, s.y, s.w, s.h));
        out.extend(keep.into_iter().cloned());
        for s in moved {
            let s = place(&out, s);
            out.push(s);
        }
        close_up(&mut out);
        out
    };
    let calm = lay(near, true);
    let tight = if rows(&calm) > rows(board) { lay(first, false) } else { calm.clone() };
    let best = if rows(&tight) < rows(&calm) { tight } else { calm };
    // In the order they had, so that the interface can move the boxes it already has.
    board.iter().filter_map(|s| best.iter().find(|b| b.id == s.id).cloned()).collect()
}

pub fn moved(board: &[Spot], id: &str, x: i32, y: i32) -> Vec<Spot> {
    let Some(s) = board.iter().find(|s| s.id == id) else { return board.to_vec() };
    settle(board, Spot { x: x.clamp(0, WIDE - s.w), y: y.clamp(0, rows(board)), ..s.clone() })
}

/// The size closest to what was asked for, out of those this box can have.
pub fn sized(board: &[Spot], id: &str, w: f32, h: f32) -> Vec<Spot> {
    let (Some(s), Some(kind)) = (board.iter().find(|s| s.id == id), kind_of(id)) else { return board.to_vec() };
    let off = |(a, b): (i32, i32)| (a as f32 - w).powi(2) + (b as f32 - h).powi(2);
    let (w, h) = kind.sizes.iter().copied().min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or((s.w, s.h));
    if (w, h) == (s.w, s.h) { board.to_vec() } else { settle(board, Spot { x: s.x.min(WIDE - w), w, h, ..s.clone() }) }
}

/// Adds the box, or takes it out if it is there.
pub fn flipped(board: &[Spot], id: &str) -> Vec<Spot> {
    let mut out = board.to_vec();
    if out.iter().any(|s| s.id == id) {
        out.retain(|s| s.id != id);
        close_up(&mut out);
    } else if let Some(kind) = kind_of(id) {
        let (w, h) = kind.sizes[0];
        out.push(first(&out, &Spot { id: id.into(), x: 0, y: 0, w, h }));
    }
    out
}

/// A file that was edited by hand can hold anything: unknown boxes go, and the rest get a real size and a place of their own.
pub fn tidy(board: Vec<Spot>) -> Vec<Spot> {
    let mut out: Vec<Spot> = Vec::new();
    for s in board {
        let Some(kind) = kind_of(&s.id).filter(|_| !out.iter().any(|o| o.id == s.id)) else { continue };
        let (w, h) = if kind.sizes.contains(&(s.w, s.h)) { (s.w, s.h) } else { kind.sizes[0] };
        let s = Spot { x: s.x.clamp(0, WIDE - w), y: s.y.clamp(0, TALL), w, h, ..s };
        out.push(near(&out, &s));
    }
    close_up(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(board: &[Spot], id: &str) -> (i32, i32, i32, i32) {
        board.iter().find(|s| s.id == id).map(|s| (s.x, s.y, s.w, s.h)).unwrap()
    }

    fn sound(board: &[Spot]) {
        for (i, s) in board.iter().enumerate() {
            assert!(free(&board[..i], s.x, s.y, s.w, s.h), "{} lies over another one or past the edge: {board:?}", s.id);
            assert!(kind_of(&s.id).unwrap().sizes.contains(&(s.w, s.h)));
        }
        for y in 0..rows(board) {
            assert!(board.iter().any(|s| (s.y..s.y + s.h).contains(&y)), "row {y} is empty: {board:?}");
        }
    }

    #[test]
    fn a_box_trades_places_with_one_of_its_size() {
        let board = moved(&usual(), "music", 0, 1);
        assert_eq!((at(&board, "music"), at(&board, "apps")), ((0, 1, 2, 1), (0, 0, 2, 1)));
        assert_eq!(at(&board, "clock"), (2, 0, 1, 1));
    }

    #[test]
    fn others_close_ranks_before_a_row_is_added() {
        let board = moved(&usual(), "clock", 0, 0);
        assert_eq!((at(&board, "clock"), at(&board, "music"), at(&board, "date")), ((0, 0, 1, 1), (1, 0, 2, 1), (3, 0, 1, 1)));
        assert_eq!(rows(&board), 2);
    }

    #[test]
    fn a_gap_can_be_left_on_purpose() {
        let board = flipped(&usual(), "date");
        assert_eq!(at(&moved(&board, "clock", 3, 0), "clock"), (3, 0, 1, 1));
    }

    #[test]
    fn resizing_picks_a_size_the_box_can_have() {
        let board = sized(&usual(), "clock", 1.8, 1.9);
        assert_eq!(at(&board, "clock"), (2, 0, 2, 2));
        assert_eq!(at(&sized(&usual(), "date", 9.0, 9.0), "date"), (2, 0, 2, 2));
        sound(&board);
    }

    #[test]
    fn adding_fills_a_hole_and_removing_closes_empty_rows() {
        let board = flipped(&usual(), "games");
        assert_eq!(at(&board, "games"), (0, 2, 2, 1));
        assert_eq!(flipped(&board, "games"), usual());
        let bare = flipped(&flipped(&usual(), "clock"), "date");
        assert_eq!(at(&flipped(&bare, "games"), "games"), (2, 0, 2, 1));
    }

    #[test]
    fn nothing_ever_overlaps() {
        let mut board = usual();
        for k in &ALL {
            if !board.iter().any(|s| s.id == k.id) {
                board = flipped(&board, k.id);
            }
        }
        // Every box to every place and size, one after the other.
        for k in &ALL {
            for y in 0..=rows(&board) {
                for x in 0..WIDE {
                    let next = moved(&board, k.id, x, y);
                    sound(&next);
                    assert_eq!(next.len(), board.len());
                    if (x + y) % 3 == 0 {
                        board = next;
                    }
                }
            }
            for (w, h) in k.sizes {
                board = sized(&board, k.id, *w as f32, *h as f32);
                sound(&board);
            }
        }
    }

    #[test]
    fn a_broken_file_is_put_right() {
        let spot = |id: &str, x, y, w, h| Spot { id: id.into(), x, y, w, h };
        let board = tidy(vec![spot("music", -5, 900, 2, 1), spot("nope", 0, 0, 1, 1), spot("clock", 3, 3, 7, 7), spot("clock", 0, 0, 1, 1), spot("date", 3, 3, 1, 1)]);
        assert_eq!(board.len(), 3);
        sound(&board);
        assert_eq!(tidy(usual()), usual());
    }
}
