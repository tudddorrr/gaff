use std::time::Duration;

use crate::screen::Screen;
use crate::theme;
use crate::tree::{Child, Drag, Drop, Line, Row, same_kind};

// The share of a folder row at each end that reorders instead of landing inside.
const EDGE: f64 = 1. / 3.;
// How long a carried row rests on a closed folder before it opens.
pub const DWELL: Duration = Duration::from_millis(550);

/// A closed folder a carried row rests on. The poll sets `opens` on its first pass and opens the
/// folder once the frame clock reaches that moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Dwell {
    pub folder: crate::ids::FolderId,
    // The frame time when the poll opens the folder, set on the first poll after the pointer rests.
    pub opens: Option<f64>,
}

impl Screen {
    pub fn band(&self, row: &Row, inside: f64) -> Drop {
        let tall = theme::ROW_HEIGHT as f64;
        let edge = tall * EDGE;

        let Row::Folder(id) = row else {
            return match inside < tall / 2. {
                true => Drop::Before(row.clone()),
                false => Drop::After(row.clone()),
            };
        };

        if self.carrying_folder() {
            if inside < edge {
                return Drop::Before(row.clone());
            }

            if inside > tall - edge {
                return Drop::After(row.clone());
            }

            return Drop::Inside(id.clone());
        }

        // The foot of a folder row is the first place inside it, so a last child can reach the top.
        if inside > tall - edge
            && self.is_expanded(id)
            && let Some(first) = self.children(Some(id)).first()
        {
            return Drop::Before(first.row());
        }

        Drop::Inside(id.clone())
    }

    /// Where the drop line hangs, and the level it stands for.
    pub fn line_of(&self, drop: &Drop) -> Option<Line> {
        match drop {
            Drop::Root => Some(Line {
                under: self.head_under(),
                depth: 0,
            }),
            Drop::Inside(_) => None,
            Drop::Before(row) => Some(Line {
                under: self.previous_row(row),
                depth: self.depth_of(row),
            }),
            Drop::After(row) => Some(Line {
                under: Some(self.foot_of(row)),
                depth: self.depth_of(row),
            }),
        }
    }

    /// Where the head of the tree starts for the row in hand: under the folders, or at the very top.
    pub fn head_under(&self) -> Option<Row> {
        if self.carrying_folder() {
            return None;
        }

        self.children(None)
            .iter()
            .rev()
            .find(|child| matches!(child, Child::Folder(_)))
            .map(Child::row)
    }

    /// The row taken hold of, if any.
    pub fn carried(&self) -> Option<Row> {
        self.drag
            .as_ref()
            .map(|drag| drag.row.clone())
            .or_else(|| self.holding.clone())
    }

    pub fn carrying_folder(&self) -> bool {
        matches!(self.carried(), Some(Row::Folder(_)))
    }

    /// A press takes hold of a row. Nothing carries yet: the carry begins with the pointer's first
    /// travel, so a press that never moves is a click.
    pub fn press(&mut self, row: &Row) {
        self.holding = Some(row.clone());
        self.drag = None;
        self.dwell = None;
    }

    /// The pointer travelled with a row held, so the row is carried now.
    pub fn carry_now(&mut self) {
        if self.drag.is_some() {
            return;
        }

        let Some(row) = self.holding.clone() else {
            return;
        };

        self.drag = Some(Drag { row, drop: None });
    }

    /// A row under the pointer says where the carried row would land. With nothing carried the
    /// pointer says nothing, so a row at rest costs one early return.
    pub fn aim(&mut self, row: &Row, inside: f64) {
        let drop = self.band(row, inside);
        self.aim_drop(drop);
    }

    /// A target that is not a row: the head of the level, or the foot of the whole tree.
    pub fn aim_past(&mut self, drop: Drop) {
        self.aim_drop(drop);
    }

    fn aim_drop(&mut self, drop: Drop) {
        self.carry_now();

        let Some(drag) = self.drag.clone() else {
            return;
        };
        let landed = self.settle(&drag.row, drop);

        self.rested(landed.as_ref());
        self.drag = Some(Drag {
            row: drag.row,
            drop: landed,
        });
    }

    // A closed folder under a carried row opens after a moment, and only while it is still aimed at.
    fn rested(&mut self, drop: Option<&Drop>) {
        let Some(Drop::Inside(folder)) = drop else {
            self.dwell = None;

            return;
        };

        if self.is_expanded(folder) {
            self.dwell = None;

            return;
        }

        if self
            .dwell
            .as_ref()
            .is_some_and(|held| &held.folder == folder)
        {
            return;
        }

        self.dwell = Some(Dwell {
            folder: folder.clone(),
            opens: None,
        });
    }

    /// Drops the landing when the carried row cannot take it, so the marks stay honest.
    pub fn settle(&self, carried: &Row, drop: Drop) -> Option<Drop> {
        if matches!(&drop, Drop::Before(one) | Drop::After(one) if one == carried) {
            return None;
        }

        // A landing that would leave the row where it already is draws nothing.
        if self.lands_in_place(carried, &drop) {
            return None;
        }

        // A document never stands above a folder, so an aim at a folder's head slides below it.
        if matches!(carried, Row::Document(_))
            && let Drop::Before(one) = &drop
            && let Row::Folder(_) = one
        {
            return Some(self.below_folders(one));
        }

        if let Row::Folder(id) = carried {
            let blocked = self.folders_under(id);

            if let Drop::Inside(into) = &drop
                && blocked.contains(into)
            {
                return None;
            }

            match &drop {
                Drop::Before(Row::Folder(one)) | Drop::After(Row::Folder(one))
                    if blocked.contains(one) =>
                {
                    return None;
                }
                Drop::Before(one) | Drop::After(one) if !matches!(one, Row::Folder(_)) => {
                    return None;
                }
                _ => {}
            }
        }

        Some(drop)
    }

    // Whether the drop leaves the carried row in the place it already holds.
    fn lands_in_place(&self, carried: &Row, drop: &Drop) -> bool {
        match drop {
            Drop::Inside(folder) => self
                .children(Some(folder))
                .into_iter()
                .rfind(|child| same_kind(child, carried))
                .is_some_and(|child| &child.row() == carried),
            Drop::Before(target) | Drop::After(target) => {
                let parent = self.parent_of(target);

                if parent != self.parent_of(carried) {
                    return false;
                }

                let line: Vec<Row> = self
                    .children(parent.as_ref())
                    .into_iter()
                    .filter(|child| same_kind(child, carried))
                    .map(|child| child.row())
                    .collect();
                let Some(at) = line.iter().position(|row| row == carried) else {
                    return false;
                };

                if matches!(drop, Drop::Before(_)) {
                    line.get(at + 1) == Some(target)
                } else {
                    at > 0 && &line[at - 1] == target
                }
            }
            Drop::Root => {
                self.parent_of(carried).is_none()
                    && self
                        .children(None)
                        .into_iter()
                        .rfind(|child| same_kind(child, carried))
                        .is_some_and(|child| &child.row() == carried)
            }
        }
    }

    /// A release anywhere ends a carry. The pointer letting go says where the row goes.
    pub fn release(&mut self) {
        self.dwell = None;
        self.holding = None;

        let Some(drag) = self.drag.take() else {
            return;
        };

        self.finish_drag(drag);
    }

    // The row goes where the indicator sat, in one request.
    fn finish_drag(&mut self, drag: Drag) {
        let Some(drop) = drag.drop else {
            return;
        };
        let moved = drag.row;

        let (parent, position) = match &drop {
            Drop::Root => (None, self.foot(&moved, None)),
            Drop::Inside(folder) => (Some(folder.clone()), self.foot(&moved, Some(folder))),
            Drop::Before(target) | Drop::After(target) => {
                let parent = self.parent_of(target);
                let siblings = self.children(parent.as_ref());
                let placed = if matches!(drop, Drop::Before(_)) {
                    self.place_before(&siblings, target)
                } else {
                    self.place_after(&siblings, target)
                };
                let Some(placed) = placed else {
                    return;
                };

                (parent, placed)
            }
        };

        self.place(&moved, parent, position);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use rune::Env;

    use super::*;
    use crate::http::{Document, Folder};
    use crate::ids::{DocumentId, FolderId};
    use crate::startup::Start;

    fn screen(name: &str) -> (rune::Runtime<Screen>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("gaff-drag-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch dir");
        let start = Start {
            server: None,
            user: None,
            data_dir: dir.clone(),
        };

        (
            crate::ui::app(start).headless_runtime((1280., 720.), Env::new(true, 1.0)),
            dir,
        )
    }

    const OUTER: &str = "00000000-0000-4000-8000-000000000001";
    const INNER: &str = "00000000-0000-4000-8000-000000000002";
    const OTHER: &str = "00000000-0000-4000-8000-000000000003";
    const ONE: &str = "00000000-0000-4000-8000-000000000004";
    const TWO: &str = "00000000-0000-4000-8000-000000000005";
    const THREE: &str = "00000000-0000-4000-8000-000000000006";
    const DOC: &str = "00000000-0000-4000-8000-000000000007";
    const TARGET: &str = "00000000-0000-4000-8000-000000000008";

    fn folder_id(raw: &str) -> FolderId {
        raw.parse().expect("a folder id")
    }

    fn document_id(raw: &str) -> DocumentId {
        raw.parse().expect("a document id")
    }

    fn folder(id: &str, parent: Option<&str>, position: f64) -> Folder {
        Folder {
            id: folder_id(id),
            parent_id: parent.map(folder_id),
            name: id.to_string(),
            position,
        }
    }

    fn document(id: &str, parent: Option<&str>, position: f64) -> Document {
        Document {
            id: document_id(id),
            title: id.to_string(),
            folder_id: parent.map(folder_id),
            position,
        }
    }

    #[test]
    fn a_folder_never_aims_beside_a_folder_it_holds() {
        let (mut rt, dir) = screen("subtree");
        let s = &mut rt.state;
        s.folders = vec![
            folder(OUTER, None, 1.),
            folder(INNER, Some(OUTER), 1.),
            folder(OTHER, None, 2.),
        ];
        s.expanded.push(folder_id(OUTER));

        let outer = Row::Folder(folder_id(OUTER));
        let inner = Row::Folder(folder_id(INNER));
        let other = Row::Folder(folder_id(OTHER));

        assert_eq!(s.settle(&outer, Drop::Before(inner.clone())), None);
        assert_eq!(s.settle(&outer, Drop::After(inner)), None);
        assert_eq!(s.settle(&outer, Drop::Inside(folder_id(OUTER))), None);
        assert_eq!(
            s.settle(&other, Drop::Before(outer.clone())),
            Some(Drop::Before(outer))
        );

        drop(rt);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_drop_beside_its_own_neighbour_draws_nothing() {
        let (mut rt, dir) = screen("noop");
        let s = &mut rt.state;
        s.documents = vec![
            document(ONE, None, 1.),
            document(TWO, None, 2.),
            document(THREE, None, 3.),
        ];

        let one = Row::Document(document_id(ONE));
        let two = Row::Document(document_id(TWO));
        let three = Row::Document(document_id(THREE));

        assert_eq!(s.settle(&one, Drop::Before(two.clone())), None);
        assert_eq!(s.settle(&two, Drop::After(one.clone())), None);
        assert_eq!(s.settle(&three, Drop::Root), None);
        assert_eq!(
            s.settle(&one, Drop::After(two.clone())),
            Some(Drop::After(two))
        );
        assert_eq!(
            s.settle(&three, Drop::After(one.clone())),
            Some(Drop::After(one.clone()))
        );
        assert_eq!(s.settle(&one, Drop::Root), Some(Drop::Root));

        drop(rt);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_band_follows_the_documented_thirds() {
        let (mut rt, dir) = screen("band");
        let s = &mut rt.state;
        s.folders = vec![folder(OUTER, None, 1.), folder(TARGET, None, 2.)];
        s.documents = vec![document(DOC, None, 1.)];

        let outer = Row::Folder(folder_id(OUTER));
        let target = Row::Folder(folder_id(TARGET));
        let doc = Row::Document(document_id(DOC));
        let tall = theme::ROW_HEIGHT as f64;

        s.holding = Some(outer);
        assert_eq!(
            s.band(&target, tall / 3. - 1.),
            Drop::Before(target.clone())
        );
        assert_eq!(s.band(&target, tall / 2.), Drop::Inside(folder_id(TARGET)));
        assert_eq!(
            s.band(&target, tall - tall / 3. + 1.),
            Drop::After(target.clone())
        );

        s.holding = Some(doc.clone());
        assert_eq!(s.band(&target, 1.), Drop::Inside(folder_id(TARGET)));
        assert_eq!(s.band(&doc, tall / 2. - 1.), Drop::Before(doc.clone()));
        assert_eq!(s.band(&doc, tall / 2.), Drop::After(doc.clone()));

        drop(rt);
        let _ = fs::remove_dir_all(&dir);
    }
}
