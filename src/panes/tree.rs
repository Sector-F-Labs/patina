//! The pane area's tree (ADR-0046), from Programmer's, which is Teleprinter's (its ADR-0005,
//! ADR-0008) less folding: rows and columns, each holding any number of children with a weight
//! each, as a tiling window manager arranges windows. Splitting a pane halves it; moving one takes
//! it out of its row or column and inserts it beside another pane; swapping exchanges two leaves.

use egui::{Pos2, Rect, pos2};

pub type PaneId = u64;

/// Which way a split runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    /// A row: children side by side, new ones to the right.
    Right,
    /// A column: children stacked, new ones below.
    Down,
}

/// Which side of a pane another one is put on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    fn dir(self) -> Dir {
        match self {
            Side::Left | Side::Right => Dir::Right,
            Side::Top | Side::Bottom => Dir::Down,
        }
    }

    fn after(self) -> bool {
        matches!(self, Side::Right | Side::Bottom)
    }

    /// Where in `rect` a pane dropped at `pos` goes, by the rule of thirds: the
    /// middle third (both ways) is `None`, to replace the pane; anywhere else
    /// is a side to split on. The edge thirds give their side; in a corner, the
    /// side `pos` is nearer to, relative to the size.
    pub fn zone(rect: Rect, pos: Pos2) -> Option<Side> {
        let u = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let v = ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        let third = 1.0 / 3.0;
        let middle = |t: f32| (third..=1.0 - third).contains(&t);
        if middle(u) && middle(v) {
            return None;
        }
        let sides = [
            (u, Side::Left),
            (1.0 - u, Side::Right),
            (v, Side::Top),
            (1.0 - v, Side::Bottom),
        ];
        sides
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, side)| side)
    }

    /// The half of `rect` a pane dropped on this side would take, for the preview.
    pub fn half(self, rect: Rect) -> Rect {
        let c = rect.center();
        match self {
            Side::Left => Rect::from_min_max(rect.min, pos2(c.x, rect.bottom())),
            Side::Right => Rect::from_min_max(pos2(c.x, rect.top()), rect.max),
            Side::Top => Rect::from_min_max(rect.min, pos2(rect.right(), c.y)),
            Side::Bottom => Rect::from_min_max(pos2(rect.left(), c.y), rect.max),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Leaf(PaneId),
    /// Two or more children in a row or column; each `f32` is a weight, its
    /// share of the space.
    Split {
        dir: Dir,
        children: Vec<(Node, f32)>,
    },
}

/// The gap between two neighbours in a row or column, for dragging.
#[derive(Clone, Debug, PartialEq)]
pub struct Divider {
    pub rect: Rect,
    pub dir: Dir,
    /// Child indexes from the root to the split.
    pub path: Vec<usize>,
    /// The divider sits after child `index` and before `index + 1`.
    pub index: usize,
    /// The two neighbours' area together, to turn a drag into weights.
    pub area: Rect,
}

/// The least share of a pair either neighbour can be dragged down to.
pub const MIN_RATIO: f32 = 0.1;

impl Node {
    pub fn panes(&self) -> Vec<PaneId> {
        match self {
            Node::Leaf(id) => vec![*id],
            Node::Split { children, .. } => children.iter().flat_map(|(c, _)| c.panes()).collect(),
        }
    }

    /// Splits `pane` in two, putting `new` to its right or below it. Returns false if `pane` isn't
    /// in the tree.
    pub fn split(&mut self, pane: PaneId, dir: Dir, new: PaneId) -> bool {
        self.put(
            pane,
            if dir == Dir::Right {
                Side::Right
            } else {
                Side::Bottom
            },
            new,
            false,
        )
    }

    /// Splits `pane` in two, putting `new` on `side` of it.
    pub fn split_side(&mut self, pane: PaneId, side: Side, new: PaneId) -> bool {
        self.put(pane, side, new, false)
    }

    /// Puts `new` beside `target` on `side`. In a row or column already
    /// running that way it joins it and the children share the space evenly
    /// (`even`), or it takes half of `target`'s share; otherwise `target`
    /// becomes a split of the two.
    fn put(&mut self, target: PaneId, side: Side, new: PaneId, even: bool) -> bool {
        match self {
            Node::Leaf(id) if *id == target => {
                let pair = if side.after() { [*id, new] } else { [new, *id] };
                *self = Node::Split {
                    dir: side.dir(),
                    children: pair.map(|id| (Node::Leaf(id), 1.0)).to_vec(),
                };
                true
            }
            Node::Leaf(_) => false,
            Node::Split { dir, children } => {
                let here = children.iter().position(|(c, _)| *c == Node::Leaf(target));
                if let Some(i) = here
                    && *dir == side.dir()
                {
                    let at = if side.after() { i + 1 } else { i };
                    if even {
                        children.insert(at, (Node::Leaf(new), 1.0));
                        let total: f32 = children.iter().map(|(_, w)| w).sum();
                        let each = total / children.len() as f32;
                        children.iter_mut().for_each(|(_, w)| *w = each);
                    } else {
                        let half = children[i].1 / 2.0;
                        children[i].1 = half;
                        children.insert(at, (Node::Leaf(new), half));
                    }
                    return true;
                }
                children
                    .iter_mut()
                    .any(|(c, _)| c.put(target, side, new, even))
            }
        }
    }

    /// Removes `pane`; its row or column's others share its space. A split
    /// left with one child becomes that child. The last pane can't be
    /// removed (returns false); the window closes instead.
    pub fn remove(&mut self, pane: PaneId) -> bool {
        let Node::Split { children, .. } = self else {
            return false;
        };
        let found = if let Some(i) = children.iter().position(|(c, _)| *c == Node::Leaf(pane)) {
            children.remove(i);
            true
        } else {
            children.iter_mut().any(|(c, _)| c.remove(pane))
        };
        if found {
            self.tidy();
        }
        found
    }

    /// Moves `pane` beside `target`, on `side`, as a tiling window manager
    /// does: it leaves its place and joins `target`'s row or column, which
    /// then shares its space evenly.
    pub fn move_pane(&mut self, pane: PaneId, target: PaneId, side: Side) -> bool {
        if pane == target || !self.panes().contains(&target) || !self.remove(pane) {
            return false;
        }
        self.put(target, side, pane, true)
    }

    /// Swaps two panes' places.
    pub fn swap(&mut self, a: PaneId, b: PaneId) {
        match self {
            Node::Leaf(id) if *id == a => *id = b,
            Node::Leaf(id) if *id == b => *id = a,
            Node::Leaf(_) => {}
            Node::Split { children, .. } => children.iter_mut().for_each(|(c, _)| c.swap(a, b)),
        }
    }

    /// A split of one becomes its child; a split inside a split running the
    /// same way is merged into it, its children sharing its weight.
    fn tidy(&mut self) {
        let Node::Split { dir, children } = self else {
            return;
        };
        let dir = *dir;
        let mut merged = Vec::new();
        for (mut child, weight) in std::mem::take(children) {
            child.tidy();
            match child {
                Node::Split {
                    dir: d,
                    children: inner,
                } if d == dir => {
                    let total: f32 = inner.iter().map(|(_, w)| w).sum();
                    merged.extend(inner.into_iter().map(|(c, w)| (c, weight * w / total)));
                }
                other => merged.push((other, weight)),
            }
        }
        if merged.len() == 1 {
            *self = merged.pop().map(|(c, _)| c).unwrap_or(Node::Leaf(0));
        } else {
            *children = merged;
        }
    }

    /// Moves the divider after child `index` of the split at `path`, giving
    /// the first of the pair `ratio` of their space together.
    pub fn set_ratio(&mut self, path: &[usize], index: usize, ratio: f32) {
        let Node::Split { children, .. } = self else {
            return;
        };
        match path.split_first() {
            Some((&step, rest)) => {
                if let Some((child, _)) = children.get_mut(step) {
                    child.set_ratio(rest, index, ratio);
                }
            }
            None if index + 1 < children.len() => {
                let total = children[index].1 + children[index + 1].1;
                let ratio = ratio.clamp(MIN_RATIO, 1.0 - MIN_RATIO);
                children[index].1 = total * ratio;
                children[index + 1].1 = total * (1.0 - ratio);
            }
            None => {}
        }
    }

    /// Each pane's rectangle within `area`, with `gap` between neighbours, and the dividers in
    /// those gaps; a negative gap overlaps neighbours by that much, for borders they share.
    pub fn layout(&self, area: Rect, gap: f32) -> (Vec<(PaneId, Rect)>, Vec<Divider>) {
        let mut out = (Vec::new(), Vec::new());
        self.layout_into(area, gap, &mut Vec::new(), &mut out);
        out
    }

    fn layout_into(
        &self,
        area: Rect,
        gap: f32,
        path: &mut Vec<usize>,
        out: &mut (Vec<(PaneId, Rect)>, Vec<Divider>),
    ) {
        let (dir, children) = match self {
            Node::Leaf(id) => {
                out.0.push((*id, area));
                return;
            }
            Node::Split { dir, children } => (*dir, children),
        };
        // Each child's length along the split, shared by weight.
        let length = match dir {
            Dir::Right => area.width(),
            Dir::Down => area.height(),
        } - gap * (children.len() - 1) as f32;
        let weights: f32 = children.iter().map(|(_, w)| w).sum();
        let mut start = match dir {
            Dir::Right => area.left(),
            Dir::Down => area.top(),
        };
        let mut rects = Vec::new();
        for (_, w) in children {
            let len = length.max(0.0) * w / weights;
            rects.push(match dir {
                Dir::Right => {
                    Rect::from_min_max(pos2(start, area.top()), pos2(start + len, area.bottom()))
                }
                Dir::Down => {
                    Rect::from_min_max(pos2(area.left(), start), pos2(area.right(), start + len))
                }
            });
            start += len + gap;
        }
        for i in 0..children.len() {
            if i + 1 < children.len() {
                let (a, b) = (rects[i], rects[i + 1]);
                let rect = match dir {
                    Dir::Right => Rect::from_min_max(
                        pos2(a.right(), area.top()),
                        pos2(b.left(), area.bottom()),
                    ),
                    Dir::Down => Rect::from_min_max(
                        pos2(area.left(), a.bottom()),
                        pos2(area.right(), b.top()),
                    ),
                };
                out.1.push(Divider {
                    rect,
                    dir,
                    path: path.clone(),
                    index: i,
                    area: a.union(b),
                });
            }
            path.push(i);
            children[i].0.layout_into(rects[i], gap, path, out);
            path.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rect {
        Rect::from_min_max(pos2(0.0, 0.0), pos2(104.0, 52.0))
    }

    fn open(tree: &Node) -> Vec<(PaneId, Rect)> {
        tree.layout(area(), 4.0).0
    }

    #[test]
    fn a_negative_gap_overlaps_neighbours() {
        let mut tree = Node::Leaf(1);
        tree.split(1, Dir::Right, 2);
        tree.split(2, Dir::Down, 3);
        let (panes, dividers) = tree.layout(area(), -1.0);
        let rect = |id| panes.iter().find(|(p, _)| *p == id).unwrap().1;
        assert_eq!(
            rect(1).right() - 1.0,
            rect(2).left(),
            "1 | 2 share a column of pixels"
        );
        assert_eq!(rect(2).bottom() - 1.0, rect(3).top());
        assert_eq!(
            (rect(1).left(), rect(1).right() + rect(2).width() - 1.0),
            (0.0, 104.0),
            "together they fill the area"
        );
        assert_eq!(dividers.len(), 2);
    }

    /// Two on the left (1 over 2), two on the right (3 over 4).
    fn two_by_two() -> Node {
        let mut tree = Node::Leaf(1);
        tree.split(1, Dir::Right, 3);
        tree.split(1, Dir::Down, 2);
        tree.split(3, Dir::Down, 4);
        tree
    }

    #[test]
    fn split_right_then_down() {
        let mut tree = Node::Leaf(1);
        assert!(tree.split(1, Dir::Right, 2));
        assert!(tree.split(2, Dir::Down, 3));
        assert_eq!(tree.panes(), [1, 2, 3]);
        let (panes, dividers) = tree.layout(area(), 4.0);
        assert_eq!(
            panes[0],
            (1, Rect::from_min_max(pos2(0.0, 0.0), pos2(50.0, 52.0)))
        );
        assert_eq!(
            panes[1],
            (2, Rect::from_min_max(pos2(54.0, 0.0), pos2(104.0, 24.0)))
        );
        assert_eq!(
            panes[2],
            (3, Rect::from_min_max(pos2(54.0, 28.0), pos2(104.0, 52.0)))
        );
        assert_eq!(dividers.len(), 2);
        assert_eq!(
            (dividers[1].path.as_slice(), dividers[1].index),
            (&[1usize][..], 0)
        );
    }

    #[test]
    fn splitting_in_a_row_halves_the_pane() {
        let mut tree = Node::Leaf(1);
        tree.split(1, Dir::Right, 2);
        tree.split(2, Dir::Right, 3);
        let Node::Split { children, .. } = &tree else {
            panic!()
        };
        assert_eq!(
            children.iter().map(|(_, w)| *w).collect::<Vec<_>>(),
            [1.0, 0.5, 0.5]
        );
    }

    #[test]
    fn moving_one_from_the_left_gives_one_left_three_right() {
        let mut tree = two_by_two();
        // Drop pane 2 below pane 4.
        assert!(tree.move_pane(2, 4, Side::Bottom));
        assert_eq!(tree.panes(), [1, 3, 4, 2]);
        let panes = open(&tree);
        assert_eq!(panes[0].1.height(), 52.0, "pane 1 has the whole left");
        let heights: Vec<f32> = panes[1..].iter().map(|(_, r)| r.height()).collect();
        assert!(
            heights.iter().all(|h| (h - heights[0]).abs() < 0.01),
            "even thirds: {heights:?}"
        );
        assert!(panes[1..].iter().all(|(_, r)| r.left() == 54.0));
    }

    #[test]
    fn dropping_on_a_side_across_the_split_makes_a_new_split() {
        let mut tree = two_by_two();
        // Pane 2 to the left of pane 3: the right column's top becomes a row.
        assert!(tree.move_pane(2, 3, Side::Left));
        assert_eq!(tree.panes(), [1, 2, 3, 4]);
        let panes = open(&tree);
        assert_eq!(panes[1].1.top(), panes[2].1.top(), "2 and 3 side by side");
        assert!(panes[1].1.left() >= 54.0);
    }

    #[test]
    fn moving_the_last_pane_out_of_a_split_dissolves_it() {
        let mut tree = Node::Leaf(1);
        tree.split(1, Dir::Right, 2);
        assert!(tree.move_pane(1, 2, Side::Bottom));
        assert_eq!(
            tree,
            Node::Split {
                dir: Dir::Down,
                children: vec![(Node::Leaf(2), 1.0), (Node::Leaf(1), 1.0)]
            }
        );
        assert!(!tree.move_pane(1, 1, Side::Top), "onto itself does nothing");
    }

    #[test]
    fn closing_a_pane_gives_its_space_to_its_neighbours() {
        let mut tree = Node::Leaf(1);
        tree.split(1, Dir::Right, 2);
        tree.split(2, Dir::Down, 3);
        assert!(tree.remove(2));
        assert_eq!(tree.panes(), [1, 3]);
        assert!(tree.remove(1));
        assert_eq!(tree, Node::Leaf(3));
        assert!(!tree.remove(3), "the last pane stays");
    }

    #[test]
    fn removing_merges_splits_running_the_same_way() {
        let mut tree = Node::Leaf(1);
        tree.split(1, Dir::Down, 2);
        tree.split(2, Dir::Right, 3);
        tree.split(3, Dir::Down, 4); // column [1, row [2, column [3, 4]]]
        tree.remove(2); // the row dissolves: its column joins the outer column
        let Node::Split { dir, children } = &tree else {
            panic!()
        };
        assert_eq!((*dir, children.len()), (Dir::Down, 3));
        assert_eq!(tree.panes(), [1, 3, 4]);
    }

    #[test]
    fn swapping_keeps_the_shape() {
        let mut tree = two_by_two();
        let before = open(&tree);
        tree.swap(1, 4);
        let after = open(&tree);
        assert_eq!(after[0], (4, before[0].1));
        assert_eq!(after[3], (1, before[3].1));
    }

    #[test]
    fn dividers_move_only_their_two_neighbours() {
        let mut tree = Node::Leaf(1);
        tree.split(1, Dir::Right, 2);
        tree.split(2, Dir::Right, 3);
        tree.set_ratio(&[], 1, 0.0);
        let Node::Split { children, .. } = &tree else {
            panic!()
        };
        let w: Vec<f32> = children.iter().map(|(_, w)| *w).collect();
        assert_eq!(w[0], 1.0);
        assert!(
            (w[1] - 0.1).abs() < 1e-6 && (w[2] - 0.9).abs() < 1e-6,
            "{w:?}"
        );
    }

    #[test]
    fn thirds_pick_the_drop_zone() {
        let r = Rect::from_min_max(pos2(0.0, 0.0), pos2(300.0, 300.0));
        assert_eq!(Side::zone(r, pos2(50.0, 150.0)), Some(Side::Left));
        assert_eq!(Side::zone(r, pos2(250.0, 150.0)), Some(Side::Right));
        assert_eq!(Side::zone(r, pos2(150.0, 50.0)), Some(Side::Top));
        assert_eq!(Side::zone(r, pos2(150.0, 250.0)), Some(Side::Bottom));
        assert_eq!(
            Side::zone(r, pos2(150.0, 150.0)),
            None,
            "the middle replaces"
        );
        assert_eq!(Side::zone(r, pos2(110.0, 190.0)), None);
        assert_eq!(
            Side::zone(r, pos2(20.0, 90.0)),
            Some(Side::Left),
            "a corner: the nearer side"
        );
        assert_eq!(Side::zone(r, pos2(90.0, 20.0)), Some(Side::Top));
    }
}
