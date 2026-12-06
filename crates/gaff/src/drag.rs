use std::time::Duration;

use freya::prelude::*;

use crate::screen::Screen;
use crate::theme::{self, radius, space, stroke, use_palette};
use crate::tree::{Child, Drag, Drop, Line, Press, Release, Row};
use crate::ui::{take, write};

pub const DOUBLE_CLICK: Duration = Duration::from_millis(400);
const DRAG_STEP: f64 = 4.;
// The share of a row at each end that means "before" or "after" rather than "inside".
const EDGE: f64 = 0.25;
// How long a carried row rests on a closed folder before it opens.
const DWELL: Duration = Duration::from_millis(550);
// How far the carried label sits from the pointer, so it never covers the cursor.
const GHOST_OFFSET: f32 = space::SM;

impl Screen {
    pub fn band(&self, row: &Row, folder: bool, y: f64) -> Drop {
        let tall = theme::ROW_HEIGHT as f64;
        let edge = tall * EDGE;

        if folder && let Row::Folder(id) = row {
            if self.pressing_folder() {
                if y < edge {
                    return Drop::Before(row.clone());
                }

                if y > tall - edge {
                    return Drop::After(row.clone());
                }

                return Drop::Inside(id.clone());
            }

            // The foot of a folder row is the first place inside it, so a last child can reach the top.
            if y > tall - edge
                && self.is_expanded(id)
                && let Some(first) = self.children(Some(id)).first()
            {
                return Drop::Before(first.row());
            }

            return Drop::Inside(id.clone());
        }

        if y < edge {
            return Drop::Before(row.clone());
        }

        if y > tall - edge {
            return Drop::After(row.clone());
        }

        if y < tall / 2. {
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
    pub(crate) fn head_under(&self) -> Option<Row> {
        if matches!(self.drag.read().as_ref(), Some(drag) if matches!(drag.row, Row::Folder(_))) {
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
        self.press.read().as_ref().map(|press| press.row.clone())
    }

    /// True as soon as a folder is taken hold of, before the carry itself has begun.
    pub fn pressing_folder(&self) -> bool {
        matches!(self.press.read().as_ref(), Some(press) if matches!(press.row, Row::Folder(_)))
    }

    pub fn carrying_folder(&self) -> bool {
        matches!(self.drag.read().as_ref(), Some(drag) if matches!(drag.row, Row::Folder(_)))
    }

    pub fn hover(&self, row: &Row) {
        write(self.hovered, Some(row.clone()));
    }

    pub fn unhover(&self, row: &Row) {
        if self.hovered.read().as_ref() == Some(row) {
            write(self.hovered, None);
        }
    }

    /// The label that follows the pointer while a row is carried.
    pub fn ghost(&self) -> Option<Element> {
        let drag = self.drag.read().clone()?;
        let (x, y) = (*self.pointer.read())?;
        let name = self.name_of(&drag.row)?;
        let palette = use_palette();

        Some(
            rect()
                .layer(Layer::Overlay)
                .position(
                    Position::new_global()
                        .top(y as f32 + GHOST_OFFSET)
                        .left(x as f32 + GHOST_OFFSET),
                )
                .corner_radius(radius::SM)
                .border(Border::new().width(stroke::HAIRLINE).fill(palette.hairline))
                .background(palette.raised.with_a(235))
                .padding((space::XS, space::SM, space::XS, space::SM))
                .child(label().caption().theme_color().text(name))
                .into_element(),
        )
    }

    pub fn press(&self, row: &Row, at: (f64, f64)) {
        // A fresh press stops any slide, so the rows sit where they are aimed at.
        write(self.shift, None);
        write(self.pointer, Some(at));
        write(
            self.press,
            Some(Press {
                row: row.clone(),
                at,
            }),
        );
        write(self.drag, None);
    }

    /// A row under the pointer says where the carried row would land. Only a travelled press carries.
    /// Keeps the pointer in sight, and starts a carry as soon as the press has travelled.
    pub fn track(&self, at: (f64, f64)) {
        write(self.pointer, Some(at));

        let Some(press) = self.press.read().clone() else {
            return;
        };

        if self.drag.read().is_some() || self.too_soon(at) {
            return;
        }

        write(
            self.drag,
            Some(Drag {
                row: press.row,
                drop: None,
            }),
        );
    }

    /// A row under the pointer says where the carried row would land.
    pub fn carry(&self, row: &Row, drop: Drop, at: (f64, f64)) {
        self.track(at);

        let Some(drag) = self.drag.read().clone() else {
            return;
        };
        let landed = self.settle(&drag.row, drop);

        self.waited(landed.as_ref());
        write(
            self.drag,
            Some(Drag {
                row: drag.row,
                drop: landed,
            }),
        );

        let _ = row;
    }

    /// A target that is not a row: the head of the level, or the foot of the whole tree.
    pub fn carry_past(&self, drop: Drop, at: (f64, f64)) {
        self.track(at);

        let Some(drag) = self.drag.read().clone() else {
            return;
        };
        let landed = self.settle(&drag.row, drop);

        write(
            self.drag,
            Some(Drag {
                row: drag.row,
                drop: landed,
            }),
        );
    }

    /// A closed folder under a carried row opens on its own after a moment.
    pub(crate) fn waited(&self, drop: Option<&Drop>) {
        let Some(Drop::Inside(folder)) = drop else {
            write(self.dwell, None);

            return;
        };

        if self.is_expanded(folder)
            || matches!(self.dwell.read().as_ref(), Some((one, _)) if one == folder)
        {
            return;
        }

        let token = *self.waits.read() + 1;
        write(self.waits, token);
        write(self.dwell, Some((folder.clone(), token)));

        let screen = self.clone();
        let folder = folder.clone();

        spawn_in_window(async move {
            timer(DWELL).await;

            let still = matches!(
                screen.dwell.read().as_ref(),
                Some((one, at)) if one == &folder && *at == token
            );
            let aimed = matches!(
                screen.drag.read().as_ref().and_then(|drag| drag.drop.clone()),
                Some(Drop::Inside(one)) if one == folder
            );

            if !still || !aimed || screen.is_expanded(&folder) {
                return;
            }

            screen.expand(&folder);
            write(screen.dwell, None);
        });
    }

    /// Drops the landing when the carried row cannot take it, so the marks stay honest.
    pub(crate) fn settle(&self, carried: &Row, drop: Drop) -> Option<Drop> {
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

    pub(crate) fn too_soon(&self, at: (f64, f64)) -> bool {
        let carried = self.drag.read().is_some();
        let Some(press) = self.press.read().clone() else {
            return true;
        };
        let far = (at.0 - press.at.0).abs() > DRAG_STEP || (at.1 - press.at.1).abs() > DRAG_STEP;

        !carried && !far
    }

    pub fn release(&self, row: Option<&Row>) -> Release {
        write(self.dwell, None);

        let press = take(self.press);
        let Some(drag) = take(self.drag) else {
            return match (press, row) {
                (Some(press), Some(row)) if &press.row == row => Release::Click,
                _ => Release::Elsewhere,
            };
        };
        let dropped = drag.drop.is_some();

        self.finish_drag(drag);

        if dropped {
            Release::Dropped
        } else {
            Release::Elsewhere
        }
    }

    // A pointer that lets go puts the row where the indicator sat, in one request.
    pub fn finish_drag(&self, drag: Drag) {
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
