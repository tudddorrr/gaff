use std::time::Duration;

use crate::screen::Screen;
use crate::theme;
use crate::tree::{Child, Drag, Drop, Line, Row};

// The share of a row at each end that means "before" or "after" rather than "inside".
const EDGE: f64 = 0.25;
// How long a carried row rests on a closed folder before it opens.
pub const DWELL: Duration = Duration::from_millis(550);

/// A closed folder a carried row rests on. The wake that opens it carries the moment it opens,
/// so a pointer that moves on before then opens nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Dwell {
    pub folder: crate::ids::FolderId,
    // None until the first poll after the pointer comes to rest.
    pub opens: Option<f64>,
}

impl Screen {
    pub fn band(&self, row: &Row, inside: f64) -> Drop {
        let tall = theme::ROW_HEIGHT as f64;
        let edge = tall * EDGE;

        if let Row::Folder(id) = row {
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

            return Drop::Inside(id.clone());
        }

        if inside < edge {
            return Drop::Before(row.clone());
        }

        if inside > tall - edge {
            return Drop::After(row.clone());
        }

        if inside < tall / 2. {
            Drop::Before(row.clone())
        } else {
            Drop::After(row.clone())
        }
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
        matches!(self.drag.as_ref(), Some(drag) if matches!(drag.row, Row::Folder(_)))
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
        self.carry_now();

        let Some(drag) = self.drag.clone() else {
            return;
        };
        let drop = self.band(row, inside);
        let landed = self.settle(&drag.row, drop);

        self.rested(landed.as_ref());
        self.drag = Some(Drag {
            row: drag.row,
            drop: landed,
        });
    }

    /// A target that is not a row: the head of the level, or the foot of the whole tree.
    pub fn aim_past(&mut self, drop: Drop) {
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
        if let Drop::Inside(folder) = &drop {
            let inside = self.children(Some(folder));
            let last = inside.last().map(Child::row);

            if last.as_ref() == Some(&carried.clone()) {
                return None;
            }
        }

        // A document never stands above a folder, so an aim at a folder's head slides below it.
        if matches!(carried, Row::Document(_))
            && let Drop::Before(one) = &drop
            && let Row::Folder(_) = one
        {
            return Some(self.below_folders(one));
        }

        if let Row::Folder(id) = carried {
            if let Drop::Inside(into) = &drop
                && self.folders_under(id).contains(into)
            {
                return None;
            }

            if matches!(&drop, Drop::Before(one) | Drop::After(one) if !matches!(one, Row::Folder(_)))
            {
                return None;
            }
        }

        Some(drop)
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
    pub fn finish_drag(&mut self, drag: Drag) {
        let Some(drop) = drag.drop else {
            return;
        };
        let moved = drag.row;
        let blocked = match &moved {
            Row::Folder(id) => self.folders_under(id),
            Row::Document(_) => Vec::new(),
        };

        if let Drop::Inside(folder) = &drop
            && blocked.contains(folder)
        {
            return;
        }

        let (parent, position) = match &drop {
            Drop::Root => (None, self.foot(&moved, None)),
            Drop::Inside(folder) => (Some(folder.clone()), self.foot(&moved, Some(folder))),
            Drop::Before(_) | Drop::After(_) => {
                let target = match &drop {
                    Drop::Before(row) | Drop::After(row) => row.clone(),
                    _ => unreachable!(),
                };

                if target == moved {
                    return;
                }

                let parent = self.parent_of(&target);

                if let Some(parent) = &parent
                    && blocked.contains(parent)
                {
                    return;
                }

                let siblings = self.children(parent.as_ref());
                let placed = if matches!(drop, Drop::Before(_)) {
                    self.place_before(&siblings, &target)
                } else {
                    self.place_after(&siblings, &target)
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
