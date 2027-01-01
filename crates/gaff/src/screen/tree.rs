use super::*;

// A name the server stores and every member reads, so it is data and not copy.
const NEW_FOLDER: &str = "New folder";
const UNTITLED: &str = "Untitled";

impl Screen {
    pub(super) fn has_row(&self, row: &Row) -> bool {
        match row {
            Row::Folder(id) => self.folders.iter().any(|folder| &folder.id == id),
            Row::Document(id) => self.documents.iter().any(|document| &document.id == id),
        }
    }

    pub fn open_document(&mut self, document: DocumentId) {
        self.reveal_document(&document);
        self.selected = Some(Row::Document(document.clone()));
        self.pending_match = None;

        if self.open.as_ref() == Some(&document) {
            self.remember_view();

            return;
        }

        if !self.tabs.contains(&document) {
            self.tabs.push(document.clone());
        }

        self.open = Some(document);
        self.remember_view();
        self.connect();
    }

    /// Drops a tab whose document is gone, and the pane with it when it showed that document.
    pub(super) fn forget_gone(&mut self) {
        let held = &self.documents;
        let before = self.tabs.len();

        self.tabs.retain(|id| held.iter().any(|one| &one.id == id));

        if let Some(id) = self.last_closed.clone()
            && !self.documents.iter().any(|one| one.id == id)
        {
            self.last_closed = None;
        }

        let open_gone = self.open.as_ref().is_some_and(|id| !self.tabs.contains(id));

        if open_gone {
            self.open = self.tabs.last().cloned();
            self.reveal_open();
            self.connect();
        }

        if self.tabs.len() != before {
            self.remember_view();
        }
    }

    /// Takes a document out of the top bar. The pane shows the tab beside it, or nothing.
    pub fn close_tab(&mut self, document: &DocumentId) {
        let Some(at) = self.tabs.iter().position(|one| one == document) else {
            return;
        };

        self.tabs.remove(at);
        self.last_closed = Some(document.clone());

        if self.open.as_ref() == Some(document) {
            self.open = self.tabs.get(at.saturating_sub(1)).cloned();
            self.reveal_open();
            self.remember_view();
            self.connect();
        }
    }

    /// Takes every tab except this one out of the top bar and shows it.
    pub fn close_other_tabs(&mut self, keep: &DocumentId) {
        if !self.tabs.contains(keep) || self.tabs.len() <= 1 {
            return;
        }

        let previous_open = self.open.clone();
        let closed: Vec<DocumentId> = self
            .tabs
            .iter()
            .filter(|document| *document != keep)
            .cloned()
            .collect();

        self.tabs.retain(|document| document == keep);
        self.last_closed = match &previous_open {
            Some(open) if open != keep => Some(open.clone()),
            _ => closed.last().cloned(),
        };

        if previous_open.as_ref() != Some(keep) {
            self.open = Some(keep.clone());
            self.reveal_open();
            self.connect();
        }

        self.remember_view();
    }

    /// Puts the last closed tab back and shows it.
    pub fn reopen_last_closed(&mut self) {
        let Some(document) = self.last_closed.take() else {
            return;
        };

        if self.has_row(&Row::Document(document.clone())) {
            self.open_document(document);
        }
    }

    pub(super) fn reveal_document(&mut self, document: &DocumentId) {
        let row = Row::Document(document.clone());

        self.reveal(&row);
        self.scroll_row = Some(row);
    }

    pub(super) fn reveal_open(&mut self) {
        if let Some(document) = self.open.clone() {
            self.reveal_document(&document);
        }
    }

    /// A document holds a room once a person has named it, and the placeholder name is no name.
    pub fn named(&self, document: &DocumentId) -> bool {
        self.name_of(&Row::Document(document.clone()))
            .is_some_and(|name| name != UNTITLED)
    }

    pub fn select(&mut self, row: &Row) {
        self.selected = Some(row.clone());
        self.remember_view();
    }

    /// Where a new row goes: under the selected folder, beside the selected document.
    pub fn create_parent(&self) -> Option<FolderId> {
        match self.selected.as_ref() {
            Some(Row::Folder(id)) => Some(id.clone()),
            Some(Row::Document(id)) => self.parent_of(&Row::Document(id.clone())),
            None => None,
        }
    }

    pub fn new_folder(&mut self, parent: Option<FolderId>) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();
        let into = parent.clone();

        sync::runtime().spawn(async move {
            let created =
                sync::ask(
                    async move { http::folders::create(&base, NEW_FOLDER, into.as_ref()).await },
                )
                .await;

            screen.update_if(move |s, _| {
                match created {
                    Ok(folder) => {
                        if let Some(parent) = &parent {
                            s.expand(parent);
                        }

                        let row = Row::Folder(folder.id.clone());

                        s.folders.push(folder);
                        s.fresh = Some(row.clone());
                        s.start_rename(&row);
                        s.dismiss_notice(&Retry::NewFolder(parent.clone()));
                        s.refresh();
                    }
                    Err(error) => s.fail_request(Retry::NewFolder(parent), error),
                }

                true
            });
        });
    }

    pub fn new_document(&mut self, folder: Option<FolderId>) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();
        let into = folder.clone();

        sync::runtime().spawn(async move {
            let created =
                sync::ask(
                    async move { http::documents::create(&base, UNTITLED, into.as_ref()).await },
                )
                .await;

            screen.update_if(move |s, _| {
                match created {
                    Ok(document) => {
                        if let Some(folder) = &folder {
                            s.expand(folder);
                        }

                        s.open_document(document.id.clone());
                        s.fresh = Some(Row::Document(document.id.clone()));
                        // A document's placeholder name is taken by the first keystroke.
                        s.focus_title = true;
                        s.dismiss_notice(&Retry::NewDocument(folder.clone()));
                        s.refresh();
                    }
                    Err(error) => s.fail_request(Retry::NewDocument(folder), error),
                }

                true
            });
        });
    }

    // The field opens on the name, all of it taken, so the first keystroke replaces it.
    pub fn start_rename(&mut self, row: &Row) {
        if !self.has_row(row) || self.renaming.as_ref() == Some(row) {
            return;
        }

        let name = self.name_of(row).unwrap_or_default();

        self.rename = TextEdit::new(&name);
        self.rename.anchor = 0;
        self.rename.focus = name.len();
        self.rename.focused = true;
        self.pending_focus = None;
        self.renaming = Some(row.clone());
    }

    pub fn cancel_rename(&mut self) {
        let Some(row) = self.renaming.take() else {
            return;
        };

        self.rename = TextEdit::default();
        let Some(fresh) = self.fresh.take().filter(|fresh| *fresh == row) else {
            return;
        };

        // The row was never named, so it was never wanted.
        match fresh {
            Row::Folder(id) => self.delete_folder(id),
            Row::Document(id) => self.delete_document(id),
        }
    }

    pub fn commit_rename(&mut self) {
        let Some(row) = self.renaming.take() else {
            return;
        };
        let name = self.rename.text.trim().to_string();

        self.rename = TextEdit::default();

        if name.is_empty() {
            return;
        }

        if self.base.is_none() {
            return;
        }

        // A row renamed here is no longer fresh, so Escape later leaves it where it is.
        self.fresh = None;
        self.send_rename(row, name, false);
    }

    pub(super) fn send_rename(&mut self, row: Row, name: String, retried: bool) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();
        let typed = name.clone();
        let retry = Retry::Rename(row.clone(), name);

        sync::runtime().spawn(async move {
            let result = sync::ask(async move {
                match &row {
                    Row::Folder(id) => http::folders::rename(&base, id, &typed).await.map(|_| ()),
                    Row::Document(id) => {
                        http::documents::rename(&base, id, &typed).await.map(|_| ())
                    }
                }
            })
            .await;

            screen.update_if(move |s, _| {
                match result {
                    Ok(()) => {
                        s.dismiss_notice(&retry);
                        s.refresh();
                    }
                    Err(error) => {
                        let stale = matches!(
                            &error,
                            http::Error::Refused(code) if code.starts_with("no_such_")
                        );

                        if retried && stale {
                            s.dismiss_notice(&retry);
                            s.refresh();
                        } else {
                            s.fail_request(retry, error);
                        }
                    }
                }

                true
            });
        });
    }

    pub fn ask_delete(&mut self, row: Row, title: String, detail: Option<String>) {
        self.confirm = Some(Confirm {
            act: Act::Row(row),
            title,
            detail,
            verb: Message::Delete,
        });
    }

    pub fn cancel_confirm(&mut self) {
        self.confirm = None;
    }

    pub fn act_confirmed(&mut self) {
        let Some(confirm) = self.confirm.take() else {
            return;
        };

        match &confirm.act {
            Act::Agent(id) => self.delete_agent(id.clone()),
            Act::Connector(id) => {
                if self.edit.as_ref().is_some_and(|edit| edit.id == *id) {
                    self.close_edit();
                }

                self.delete_connector(id.clone());
            }
            Act::Row(Row::Folder(id)) => self.delete_folder(id.clone()),
            Act::Row(Row::Document(id)) => self.delete_document(id.clone()),
        }
    }

    pub fn delete_folder(&mut self, id: FolderId) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();
        let retry = Retry::DeleteFolder(id.clone());

        sync::runtime().spawn(async move {
            let removed = sync::ask(async move { http::folders::delete(&base, &id).await }).await;

            screen.update_if(move |s, _| {
                match removed {
                    Ok(()) => {
                        s.dismiss_notice(&retry);
                        s.refresh();
                    }
                    Err(error) => s.fail_request(retry, error),
                }

                true
            });
        });
    }

    pub fn delete_document(&mut self, id: DocumentId) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let retry = Retry::DeleteDocument(id.clone());

        self.tabs.retain(|one| one != &id);

        if self.last_closed.as_ref() == Some(&id) {
            self.last_closed = None;
        }

        if self.open.as_ref() == Some(&id) {
            self.open = self.tabs.last().cloned();
            self.reveal_open();
            self.remember_view();
            self.connect();
        }

        let screen = self.handle();

        sync::runtime().spawn(async move {
            let removed = sync::ask(async move { http::documents::delete(&base, &id).await }).await;

            screen.update_if(move |s, _| {
                match removed {
                    Ok(()) => {
                        s.dismiss_notice(&retry);
                        s.refresh();
                    }
                    Err(error) => s.fail_request(retry, error),
                }

                true
            });
        });
    }
}
