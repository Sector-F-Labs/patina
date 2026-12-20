//! Characters the app's fonts don't have, drawn from the system's fonts (feature `fallback`,
//! ADR-0038). egui draws only from the fonts it's given, and a character none of them has is a
//! box: runes, most scripts outside Latin, Greek and Cyrillic, many symbols. [`cover`] is told the
//! text an app is about to show; the characters no family has are looked for among the fonts
//! installed on the system ([`fontdb`], on Linux through fontconfig's folders, on macOS and
//! Windows their own), on a thread, and each face that has some is added to every family, after
//! the app's own fonts. The text shows boxes for a frame or two, then the characters.
//!
//! Colour emoji are [`crate::emoji`]'s: a face with no outlines (a bitmap emoji font) isn't added.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};

use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use egui::{Context, FontData, FontId};

/// What's been looked for and added.
struct State {
    /// Characters already looked at, found or not: each is looked for once a run.
    asked: HashSet<char>,
    /// The faces added, to add again if the app sets its fonts afresh.
    added: Vec<(String, FontData)>,
    /// To the thread that searches the system's fonts.
    search: Sender<(Vec<char>, Context)>,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn state() -> &'static Mutex<State> {
    STATE.get_or_init(|| {
        let (search, asked) = channel::<(Vec<char>, Context)>();
        std::thread::Builder::new()
            .name("patina-font-fallback".into())
            .spawn(move || {
                let mut db: Option<fontdb::Database> = None;
                let mut used = HashSet::new();
                for (missing, ctx) in asked {
                    let db = db.get_or_insert_with(|| {
                        let mut db = fontdb::Database::new();
                        db.load_system_fonts();
                        db
                    });
                    add(&ctx, db, &missing, &mut used);
                }
            })
            .expect("font fallback thread");
        Mutex::new(State {
            asked: HashSet::new(),
            added: Vec::new(),
            search,
        })
    })
}

/// Counts the faces added that egui has loaded: a cache of laid-out text that keeps its galleys
/// between frames lays them out again when this changes. Counted from the fonts in use, not the
/// faces asked for: a face is asked for from a thread, loaded at the start of a later frame, and
/// a galley laid out with the fonts before is drawn from an atlas that's gone (garbled glyphs).
pub fn generation(ctx: &Context) -> usize {
    ctx.fonts(|f| {
        f.definitions()
            .font_data
            .keys()
            .filter(|name| name.starts_with(PREFIX))
            .count()
    })
}

/// Names the faces added.
const PREFIX: &str = "fallback:";

/// Makes sure the characters of `text` can be drawn: those no font family has are looked for among
/// the system's fonts, once each, on a thread, and the faces found are added to every family. Cheap
/// for text already covered; call it with text as it's loaded or changed, from inside a frame
/// (egui has no fonts before the first).
pub fn cover(ctx: &Context, text: &str) {
    if text.is_ascii() {
        return;
    }
    let mut state = state().lock().expect("fallback state");
    // An app that set its fonts afresh dropped the faces added: they go back.
    if let Some((first, _)) = state.added.first()
        && !ctx.fonts(|f| f.definitions().font_data.contains_key(first))
    {
        for (name, data) in &state.added {
            insert(ctx, name, data.clone());
        }
    }
    let mut new: Vec<char> = Vec::new();
    for c in text.chars() {
        if !c.is_ascii() && !c.is_control() && !c.is_whitespace() && state.asked.insert(c) {
            new.push(c);
        }
    }
    if new.is_empty() {
        return;
    }
    let families = [FontId::proportional(14.0), FontId::monospace(14.0)];
    let missing: Vec<char> = ctx.fonts_mut(|f| {
        new.into_iter()
            .filter(|&c| families.iter().any(|id| !f.has_glyph(id, c)))
            .collect()
    });
    if !missing.is_empty() {
        let _ = state.search.send((missing, ctx.clone()));
    }
}

/// Adds a face to every family, last.
fn insert(ctx: &Context, name: &str, data: FontData) {
    let families = ctx.fonts(|f| f.families());
    let families = families
        .into_iter()
        .map(|family| InsertFontFamily {
            family,
            priority: FontPriority::Lowest,
        })
        .collect();
    ctx.add_font(FontInsert {
        name: name.to_string(),
        data,
        families,
    });
}

/// Finds faces for `missing` and adds them.
fn add(ctx: &Context, db: &fontdb::Database, missing: &[char], used: &mut HashSet<fontdb::ID>) {
    let mut faces = Vec::new();
    let mut info = HashMap::new();
    for face in db.faces().filter(|f| !used.contains(&f.id)) {
        let has = db
            .with_face_data(face.id, |data, index| {
                let parsed = ttf_parser::Face::parse(data, index).ok()?;
                let tables = parsed.tables();
                // egui draws outlines; a bitmap-only face (colour emoji) would draw nothing.
                if tables.glyf.is_none() && tables.cff.is_none() && tables.cff2.is_none() {
                    return None;
                }
                Some(
                    missing
                        .iter()
                        .copied()
                        .filter(|&c| parsed.glyph_index(c).is_some())
                        .collect::<Vec<char>>(),
                )
            })
            .flatten()
            .unwrap_or_default();
        if !has.is_empty() {
            faces.push(Candidate {
                id: faces.len(),
                has,
                rank: rank(face),
            });
            info.insert(faces.len() - 1, face.id);
        }
    }
    let mut added = false;
    for pick in pick(missing, faces) {
        let id = info[&pick];
        used.insert(id);
        let Some(face) = db.face(id) else { continue };
        let Some(data) = db.with_face_data(id, |data, index| FontData {
            font: data.to_vec().into(),
            index,
            tweak: Default::default(),
        }) else {
            continue;
        };
        let name = format!("{PREFIX}{}", face.post_script_name);
        insert(ctx, &name, data.clone());
        state()
            .lock()
            .expect("fallback state")
            .added
            .push((name, data));
        added = true;
    }
    if added {
        ctx.request_repaint();
    }
}

/// How plain a face is, lower first: upright, regular weight, normal width.
fn rank(face: &fontdb::FaceInfo) -> u32 {
    let style = if face.style == fontdb::Style::Normal {
        0
    } else {
        1000
    };
    style + face.weight.0.abs_diff(400) as u32 + face.stretch.to_number().abs_diff(5) as u32 * 10
}

/// A face and the missing characters it has.
struct Candidate {
    id: usize,
    has: Vec<char>,
    rank: u32,
}

/// The fewest faces that cover what they can of `missing`: each time the one that has the most of
/// what's left, the plainer on a tie.
fn pick(missing: &[char], mut faces: Vec<Candidate>) -> Vec<usize> {
    let mut left: HashSet<char> = missing.iter().copied().collect();
    let mut picked = Vec::new();
    while !left.is_empty() {
        let best = faces
            .iter()
            .enumerate()
            .map(|(i, f)| (i, f.has.iter().filter(|c| left.contains(c)).count(), f.rank))
            .filter(|&(_, n, _)| n > 0)
            .min_by_key(|&(_, n, rank)| (std::cmp::Reverse(n), rank));
        let Some((i, _, _)) = best else { break };
        let face = faces.swap_remove(i);
        for c in &face.has {
            left.remove(c);
        }
        picked.push(face.id);
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(id: usize, has: &str, rank: u32) -> Candidate {
        Candidate {
            id,
            has: has.chars().collect(),
            rank,
        }
    }

    #[test]
    fn the_fewest_faces_cover_the_most_the_plainest_first() {
        let missing: Vec<char> = "ᚠᚢᚦαβ".chars().collect();
        let faces = vec![
            face(0, "ᚠ", 0),
            face(1, "ᚠᚢᚦ", 1000),
            face(2, "ᚠᚢᚦ", 0),
            face(3, "αβ", 0),
            face(4, "β", 0),
        ];
        assert_eq!(pick(&missing, faces), [2, 3]);
    }

    #[test]
    fn characters_no_face_has_are_left_out() {
        assert_eq!(pick(&['ᚠ', '\u{10FFFD}'], vec![face(7, "ᚠ", 0)]), [7]);
        assert!(pick(&['x'], Vec::new()).is_empty());
    }

    #[test]
    #[ignore = "needs a system font with runes, such as Noto Sans Runic"]
    fn a_rune_is_found_among_the_system_s_fonts() {
        let ctx = Context::default();
        let _ = ctx.run_ui(Default::default(), |_| {});
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        add(&ctx, &db, &['ᚠ'], &mut HashSet::new());
        assert_eq!(generation(&ctx), 0, "loaded at the next frame");
        let _ = ctx.run_ui(Default::default(), |_| {});
        assert_eq!(generation(&ctx), 1);
        assert!(ctx.fonts_mut(|f| f.has_glyph(&FontId::proportional(14.0), 'ᚠ')));
    }
}
