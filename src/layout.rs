//! Raspored panela u tabu: binarno stablo podela.
//!
//! List je panel (terminal), čvor je podela na dva dela sa odnosom `ratio`.
//! Rust računa pravougaonik svakog panela, a Slint ih samo iscrtava.

/// Pravougaonik u logičkim pikselima, relativno na površinu za terminale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// Paneli jedan pored drugog (uspravan razdelnik)
    Row,
    /// Paneli jedan ispod drugog (vodoravan razdelnik)
    Column,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug)]
pub enum Node {
    Leaf(u64),
    Split { id: u64, dir: Dir, ratio: f32, a: Box<Node>, b: Box<Node> },
}

/// Razdelnik za crtanje i prevlačenje mišem
#[derive(Clone, Copy, Debug)]
pub struct DividerInfo {
    pub split_id: u64,
    pub dir: Dir,
    /// Gde se crta (prostor između dva panela)
    pub rect: Rect,
    /// Ceo prostor podele — za računanje novog odnosa pri prevlačenju
    pub parent: Rect,
}

impl Node {
    /// Deli panel `target`: on ostaje levo/gore, `new_pane` ide desno/dole.
    pub fn split(&mut self, target: u64, new_pane: u64, dir: Dir, split_id: u64) -> bool {
        match self {
            Node::Leaf(id) if *id == target => {
                let old = std::mem::replace(self, Node::Leaf(0));
                *self = Node::Split {
                    id: split_id,
                    dir,
                    ratio: 0.5,
                    a: Box::new(old),
                    b: Box::new(Node::Leaf(new_pane)),
                };
                true
            }
            Node::Leaf(_) => false,
            Node::Split { a, b, .. } => {
                a.split(target, new_pane, dir, split_id) || b.split(target, new_pane, dir, split_id)
            }
        }
    }

    /// Uklanja panel; podela koja ga je sadržala se zamenjuje drugim delom.
    /// Vraća `None` ako je uklonjen poslednji panel.
    pub fn remove(self, target: u64) -> Option<Node> {
        match self {
            Node::Leaf(id) if id == target => None,
            Node::Leaf(_) => Some(self),
            Node::Split { id, dir, ratio, a, b } => match (a.remove(target), b.remove(target)) {
                (Some(a), Some(b)) => Some(Node::Split { id, dir, ratio, a: Box::new(a), b: Box::new(b) }),
                (Some(only), None) | (None, Some(only)) => Some(only),
                (None, None) => None,
            },
        }
    }

    pub fn contains(&self, pane: u64) -> bool {
        match self {
            Node::Leaf(id) => *id == pane,
            Node::Split { a, b, .. } => a.contains(pane) || b.contains(pane),
        }
    }

    /// Panel koji je bio "u paru" sa datim (drugi deo iste podele) — dobija fokus
    /// kad se dati panel zatvori.
    pub fn sibling(&self, pane: u64) -> Option<u64> {
        match self {
            Node::Leaf(_) => None,
            Node::Split { a, b, .. } => match (a.as_ref(), b.as_ref()) {
                (Node::Leaf(id), other) if *id == pane => Some(other.last_leaf()),
                (other, Node::Leaf(id)) if *id == pane => Some(other.last_leaf()),
                _ => a.sibling(pane).or_else(|| b.sibling(pane)),
            },
        }
    }

    pub fn last_leaf(&self) -> u64 {
        match self {
            Node::Leaf(id) => *id,
            Node::Split { b, .. } => b.last_leaf(),
        }
    }

    pub fn first_leaf(&self) -> u64 {
        match self {
            Node::Leaf(id) => *id,
            Node::Split { a, .. } => a.first_leaf(),
        }
    }

    /// Raspoređuje panele u `rect`; `gap` je razmak između panela.
    pub fn layout(&self, rect: Rect, gap: f32, panes: &mut Vec<(u64, Rect)>, dividers: &mut Vec<DividerInfo>) {
        match self {
            Node::Leaf(id) => panes.push((*id, rect)),
            Node::Split { id, dir, ratio, a, b } => {
                let (ra, rb, div) = match dir {
                    Dir::Row => {
                        let avail = (rect.w - gap).max(0.0);
                        let wa = (avail * ratio).round();
                        (
                            Rect { w: wa, ..rect },
                            Rect { x: rect.x + wa + gap, w: avail - wa, ..rect },
                            Rect { x: rect.x + wa, w: gap, ..rect },
                        )
                    }
                    Dir::Column => {
                        let avail = (rect.h - gap).max(0.0);
                        let ha = (avail * ratio).round();
                        (
                            Rect { h: ha, ..rect },
                            Rect { y: rect.y + ha + gap, h: avail - ha, ..rect },
                            Rect { y: rect.y + ha, h: gap, ..rect },
                        )
                    }
                };
                dividers.push(DividerInfo { split_id: *id, dir: *dir, rect: div, parent: rect });
                a.layout(ra, gap, panes, dividers);
                b.layout(rb, gap, panes, dividers);
            }
        }
    }

    pub fn set_ratio(&mut self, split_id: u64, value: f32) -> bool {
        match self {
            Node::Leaf(_) => false,
            Node::Split { id, ratio, a, b, .. } => {
                if *id == split_id {
                    *ratio = value.clamp(0.1, 0.9);
                    true
                } else {
                    a.set_ratio(split_id, value) || b.set_ratio(split_id, value)
                }
            }
        }
    }

    /// Pomera granicu najbliže podele oko panela u datom smeru (Alt+Shift+strelica).
    pub fn grow(&mut self, pane: u64, side: Side, delta: f32) -> bool {
        let Node::Split { dir, ratio, a, b, .. } = self else {
            return false;
        };
        // Prvo probaj dublje — najbliža podela ima prednost
        if a.contains(pane) && a.grow(pane, side, delta) {
            return true;
        }
        if b.contains(pane) && b.grow(pane, side, delta) {
            return true;
        }
        let in_a = a.contains(pane);
        if !in_a && !b.contains(pane) {
            return false;
        }
        // Granica se pomera u smeru strelice
        let amount = match (*dir, side) {
            (Dir::Row, Side::Right) | (Dir::Column, Side::Down) => delta,
            (Dir::Row, Side::Left) | (Dir::Column, Side::Up) => -delta,
            _ => return false,
        };
        *ratio = (*ratio + amount).clamp(0.1, 0.9);
        true
    }
}

/// Panel do kog se stiže iz `from` idući na datu stranu (Alt+strelica).
pub fn neighbor(panes: &[(u64, Rect)], from: u64, side: Side) -> Option<u64> {
    let (_, r) = panes.iter().find(|(id, _)| *id == from)?;
    let (cx, cy) = r.center();
    panes
        .iter()
        .filter(|(id, _)| *id != from)
        .filter(|(_, o)| match side {
            // Kandidat mora biti s te strane i da se preklapa po drugoj osi
            Side::Left => o.x + o.w <= r.x + 1.0 && o.y < r.y + r.h && o.y + o.h > r.y,
            Side::Right => o.x >= r.x + r.w - 1.0 && o.y < r.y + r.h && o.y + o.h > r.y,
            Side::Up => o.y + o.h <= r.y + 1.0 && o.x < r.x + r.w && o.x + o.w > r.x,
            Side::Down => o.y >= r.y + r.h - 1.0 && o.x < r.x + r.w && o.x + o.w > r.x,
        })
        .min_by(|(_, a), (_, b)| {
            let d = |o: &Rect| {
                let (ox, oy) = o.center();
                (ox - cx).powi(2) + (oy - cy).powi(2)
            };
            d(a).total_cmp(&d(b))
        })
        .map(|(id, _)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_layout_remove() {
        let mut root = Node::Leaf(1);
        assert!(root.split(1, 2, Dir::Row, 100));
        assert!(root.split(2, 3, Dir::Column, 101));
        let mut panes = vec![];
        let mut divs = vec![];
        root.layout(Rect { x: 0.0, y: 0.0, w: 210.0, h: 110.0 }, 10.0, &mut panes, &mut divs);
        assert_eq!(panes.len(), 3);
        assert_eq!(divs.len(), 2);
        assert_eq!(panes[0].1, Rect { x: 0.0, y: 0.0, w: 100.0, h: 110.0 });
        assert_eq!(panes[1].1, Rect { x: 110.0, y: 0.0, w: 100.0, h: 50.0 });
        assert_eq!(panes[2].1, Rect { x: 110.0, y: 60.0, w: 100.0, h: 50.0 });

        assert_eq!(neighbor(&panes, 1, Side::Right), Some(2));
        assert_eq!(neighbor(&panes, 3, Side::Up), Some(2));
        assert_eq!(neighbor(&panes, 3, Side::Left), Some(1));
        assert_eq!(neighbor(&panes, 1, Side::Left), None);

        assert_eq!(root.sibling(3), Some(2));
        assert_eq!(root.sibling(1), Some(3));
        assert!(root.grow(1, Side::Right, 0.1));
        let root = root.remove(2).unwrap();
        assert!(root.contains(1) && root.contains(3) && !root.contains(2));
        let root = root.remove(1).unwrap();
        assert!(matches!(root, Node::Leaf(3)));
        assert!(root.remove(3).is_none());
    }
}
