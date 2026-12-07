use freya::prelude::*;
use serde::{Deserialize, Serialize};

use crate::http::{self, Document, Folder};
use crate::ids::{DocumentId, FolderId};
use crate::screen::Screen;
use crate::sync;
use crate::theme;
use crate::ui::write;

/// What a row in the tree names. A folder and a document never share an id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Row {
    Folder(FolderId),
    Document(DocumentId),
}

impl Row {
    pub fn key(&self) -> String {
        match self {
            Self::Folder(id) => id.as_str().to_string(),
            Self::Document(id) => id.as_str().to_string(),
        }
    }
}

/// A row on its way to a new place, and where it would land if the pointer let go now.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    pub row: Row,
    pub drop: Option<Drop>,
}

/// The row a pointer went down on, so a release can tell a click from a drop.
#[derive(Clone, Debug, PartialEq)]
pub struct Press {
    pub row: Row,
    pub at: (f64, f64),
}

/// The drop line: where it hangs, and how deep it sits.
#[derive(Clone, PartialEq)]
pub struct Line {
    // None draws it above the first row of the tree.
    pub under: Option<Row>,
    pub depth: usize,
}

/// What a release meant: a drop, a click on the row it started on, or nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Release {
    Dropped,
    Click,
    Elsewhere,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Drop {
    Before(Row),
    Inside(FolderId),
    After(Row),
    /// The level of the whole tree, which is where a folder goes when nothing holds it.
    Root,
}

/// One row of the tree, whatever kind it is, in the order the level holds.
#[derive(Clone)]
pub enum Child {
    Folder(Folder),
    Document(Document),
}

impl Child {
    pub fn row(&self) -> Row {
        match self {
            Self::Folder(folder) => Row::Folder(folder.id.clone()),
            Self::Document(document) => Row::Document(document.id.clone()),
        }
    }

    pub fn position(&self) -> f64 {
        match self {
            Self::Folder(folder) => folder.position,
            Self::Document(document) => document.position,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Folder(folder) => &folder.name,
            Self::Document(document) => &document.title,
        }
    }
}
fn same_kind(child: &Child, row: &Row) -> bool {
    matches!(
        (child, row),
        (Child::Folder(_), Row::Folder(_)) | (Child::Document(_), Row::Document(_))
    )
}

impl Screen {
    /// The rows of one level: folders by name, then documents in the order a drag leaves them.
    pub fn children(&self, parent: Option<&FolderId>) -> Vec<Child> {
        let folders = self.folders.read();
        let documents = self.documents.read();
        let mut block: Vec<Child> = folders
            .iter()
            .filter(|folder| folder.parent_id.as_ref() == parent)
            .map(|folder| Child::Folder(folder.clone()))
            .collect();

        // Folders keep their own order and stay above the documents of the level.
        block.sort_by(|one, other| one.position().total_cmp(&other.position()));

        let mut loose: Vec<Child> = documents
            .iter()
            .filter(|document| document.folder_id.as_ref() == parent)
            .map(|document| Child::Document(document.clone()))
            .collect();

        loose.sort_by(|one, other| one.position().total_cmp(&other.position()));
        block.extend(loose);

        block
    }

    /// Where a row let go over the header lands: the head of this level, or the level itself.
    pub fn head_of(&self, parent: Option<&FolderId>, except: Option<&Row>) -> Option<Drop> {
        let rows: Vec<Child> = self
            .children(parent)
            .into_iter()
            .filter(|child| except != Some(&child.row()))
            .collect();

        match rows
            .iter()
            .find(|child| matches!(child, Child::Document(_)))
        {
            Some(first) => Some(Drop::Before(first.row())),
            None => Some(Drop::Root),
        }
    }

    /// Where a pointer inside a row would put the carried row.
    /// How many folders hold this row.
    pub(crate) fn depth_of(&self, wanted: &Row) -> usize {
        fn walk(
            screen: &Screen,
            parent: Option<&FolderId>,
            depth: usize,
            wanted: &Row,
        ) -> Option<usize> {
            for child in screen.children(parent) {
                let row = child.row();

                if &row == wanted {
                    return Some(depth);
                }

                if let Child::Folder(folder) = &child
                    && screen.is_expanded(&folder.id)
                    && let Some(found) = walk(screen, Some(&folder.id), depth + 1, wanted)
                {
                    return Some(found);
                }
            }

            None
        }

        walk(self, None, 0, wanted).unwrap_or_default()
    }

    /// The last row a row draws: itself, or the last row of all it holds.
    pub(crate) fn foot_of(&self, row: &Row) -> Row {
        if let Row::Folder(id) = row
            && self.is_expanded(id)
            && let Some(last) = self.children(Some(id)).last()
        {
            return self.foot_of(&last.row());
        }

        row.clone()
    }

    /// One past the last row of the carried kind, so an appended row goes to its own end.
    pub(crate) fn foot(&self, moved: &Row, parent: Option<&FolderId>) -> f64 {
        let last = self
            .children(parent)
            .into_iter()
            .filter(|child| same_kind(child, moved))
            .map(|child| child.position())
            .reduce(f64::max);

        last.unwrap_or(0.) + 1.
    }

    /// The last folder of the level a folder sits in, which is what a document lands under.
    pub(crate) fn below_folders(&self, folder: &Row) -> Drop {
        let parent = self.parent_of(folder);
        let rows = self.children(parent.as_ref());
        let last = rows
            .iter()
            .rev()
            .find(|child| matches!(child, Child::Folder(_)))
            .map(Child::row);

        match last {
            Some(last) => Drop::After(last),
            None => Drop::Before(folder.clone()),
        }
    }

    /// The row drawn just above this one, whatever its level.
    pub(crate) fn previous_row(&self, wanted: &Row) -> Option<Row> {
        fn walk(
            screen: &Screen,
            parent: Option<&FolderId>,
            previous: &mut Option<Row>,
            wanted: &Row,
        ) -> Option<Option<Row>> {
            for child in screen.children(parent) {
                let row = child.row();

                if &row == wanted {
                    return Some(previous.clone());
                }

                *previous = Some(row.clone());

                if let Child::Folder(folder) = &child
                    && screen.is_expanded(&folder.id)
                    && let Some(found) = walk(screen, Some(&folder.id), previous, wanted)
                {
                    return Some(found);
                }
            }

            None
        }

        let mut previous = None;

        walk(self, None, &mut previous, wanted).unwrap_or(None)
    }

    /// True when the row belongs to the folder a carried row would land in.
    pub fn in_branch(&self, row: &Row) -> bool {
        let Some(Drop::Inside(folder)) =
            self.drag.read().as_ref().and_then(|drag| drag.drop.clone())
        else {
            return false;
        };
        let branch = self.folders_under(&folder);

        match row {
            Row::Folder(id) => branch.contains(id),
            Row::Document(id) => {
                let parent = self
                    .documents
                    .read()
                    .iter()
                    .find(|document| &document.id == id)
                    .and_then(|document| document.folder_id.clone());

                parent.is_some_and(|parent| branch.contains(&parent))
            }
        }
    }

    /// The rows the drop branch paints, in the order they are drawn.
    pub fn branch_rows(&self) -> Vec<Row> {
        fn walk(screen: &Screen, parent: Option<&FolderId>, out: &mut Vec<Row>) {
            for child in screen.children(parent) {
                let row = child.row();

                if screen.in_branch(&row) {
                    out.push(row.clone());
                }

                if let Child::Folder(folder) = &child
                    && screen.is_expanded(&folder.id)
                {
                    walk(screen, Some(&folder.id), out);
                }
            }
        }

        let mut rows = Vec::new();

        walk(self, None, &mut rows);

        rows
    }

    pub fn parent_of(&self, row: &Row) -> Option<FolderId> {
        match row {
            Row::Folder(id) => self
                .folders
                .read()
                .iter()
                .find(|folder| &folder.id == id)
                .and_then(|folder| folder.parent_id.clone()),
            Row::Document(id) => self
                .documents
                .read()
                .iter()
                .find(|document| &document.id == id)
                .and_then(|document| document.folder_id.clone()),
        }
    }

    pub fn name_of(&self, row: &Row) -> Option<String> {
        match row {
            Row::Folder(id) => self
                .folders
                .read()
                .iter()
                .find(|folder| &folder.id == id)
                .map(|folder| folder.name.clone()),
            Row::Document(id) => self
                .documents
                .read()
                .iter()
                .find(|document| &document.id == id)
                .map(|document| document.title.clone()),
        }
    }

    /// Where a row sits among the rows on screen, counting from the top of the tree.
    pub(crate) fn index_of(&self, row: &Row) -> Option<usize> {
        let mut seen = 0;

        self.walk(None, &mut seen, row)
    }

    pub(crate) fn walk(
        &self,
        parent: Option<&FolderId>,
        seen: &mut usize,
        looking: &Row,
    ) -> Option<usize> {
        for child in self.children(parent) {
            if &child.row() == looking {
                return Some(*seen);
            }

            *seen += 1;

            if let Child::Folder(folder) = &child
                && self.is_expanded(&folder.id)
                && let Some(found) = self.walk(Some(&folder.id), seen, looking)
            {
                return Some(found);
            }
        }

        None
    }

    pub(crate) fn place_locally(&self, row: &Row, parent: Option<FolderId>, position: f64) {
        match row {
            Row::Folder(id) => {
                let mut folders = self.folders.read().clone();

                for folder in folders.iter_mut().filter(|folder| &folder.id == id) {
                    folder.parent_id = parent.clone();
                    folder.position = position;
                }

                write(self.folders, folders);
            }
            Row::Document(id) => {
                let mut documents = self.documents.read().clone();

                for document in documents.iter_mut().filter(|document| &document.id == id) {
                    document.folder_id = parent.clone();
                    document.position = position;
                }

                write(self.documents, documents);
            }
        }
    }

    pub(crate) fn place_before(&self, siblings: &[Child], target: &Row) -> Option<f64> {
        // Folders and documents keep separate sequences, so only the same kind counts.
        let line: Vec<&Child> = siblings
            .iter()
            .filter(|child| same_kind(child, target))
            .collect();
        let at = line.iter().position(|child| &child.row() == target)?;
        let next = line.get(at)?.position();

        Some(
            match at.checked_sub(1).map(|before| line[before].position()) {
                Some(previous) => (previous + next) / 2.,
                None => next - 1.,
            },
        )
    }

    pub(crate) fn place_after(&self, siblings: &[Child], target: &Row) -> Option<f64> {
        let line: Vec<&Child> = siblings
            .iter()
            .filter(|child| same_kind(child, target))
            .collect();
        let at = line.iter().position(|child| &child.row() == target)?;
        let previous = line.get(at)?.position();

        Some(match line.get(at + 1).map(|child| child.position()) {
            Some(next) => (previous + next) / 2.,
            None => previous + 1.,
        })
    }

    pub fn place(&self, row: &Row, parent: Option<FolderId>, position: f64) {
        // The tree takes the new place at once, so a second carry reads the order the person sees.
        let before = self.index_of(row);
        self.place_locally(row, parent.clone(), position);

        if let Some(before) = before
            && let Some(after) = self.index_of(row)
            && before != after
        {
            let slide = (before as f32 - after as f32) * theme::ROW_HEIGHT;
            write(self.shift, Some((row.clone(), slide)));
        }

        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.clone();
        let row = row.clone();

        spawn_in_window(async move {
            let result = sync::ask(async move {
                match &row {
                    Row::Folder(id) => http::folders::place(&base, id, parent, position)
                        .await
                        .map(|_| ()),
                    Row::Document(id) => http::documents::place(&base, id, parent, position)
                        .await
                        .map(|_| ()),
                }
            })
            .await;

            match result {
                Ok(()) => screen.refresh().await,
                Err(error) => screen.fail(error),
            }
        });
    }

    pub fn folders_under(&self, folder: &FolderId) -> Vec<FolderId> {
        let folders = self.folders.read();
        let mut ids = vec![folder.clone()];
        let mut grew = true;

        while grew {
            grew = false;

            for one in folders.iter() {
                let Some(parent) = &one.parent_id else {
                    continue;
                };

                if ids.contains(parent) && !ids.contains(&one.id) {
                    ids.push(one.id.clone());
                    grew = true;
                }
            }
        }

        ids
    }

    pub fn documents_under(&self, folder: &FolderId) -> usize {
        self.documents_in(folder).len()
    }

    pub(crate) fn documents_in(&self, folder: &FolderId) -> Vec<Row> {
        let ids = self.folders_under(folder);
        let documents = self.documents.read();

        documents
            .iter()
            .filter(|document| {
                document
                    .folder_id
                    .as_ref()
                    .is_some_and(|folder| ids.contains(folder))
            })
            .map(|document| Row::Document(document.id.clone()))
            .collect()
    }

    pub fn expand(&self, folder: &FolderId) {
        let mut expanded = self.expanded.read().clone();

        if expanded.contains(folder) {
            return;
        }

        expanded.push(folder.clone());
        write(self.expanded, expanded);
        self.remember_view();
    }

    pub fn toggle(&self, folder: &FolderId) {
        if !self.is_expanded(folder) {
            self.expand(folder);

            return;
        }

        let mut expanded = self.expanded.read().clone();
        expanded.retain(|one| one != folder);
        write(self.expanded, expanded);
        self.remember_view();
    }

    /// Every folder closed, so the whole tree reads at one level.
    pub fn collapse_all(&self) {
        write(self.expanded, Vec::new());
        self.remember_view();
    }

    pub fn is_expanded(&self, folder: &FolderId) -> bool {
        self.expanded.read().contains(folder)
    }
}
