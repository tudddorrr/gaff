use std::sync::Arc;

use freya::prelude::*;

use crate::discovery;
use crate::http::{self, Document, Folder};
use crate::ids::{DocumentId, FolderId, UserId};
use crate::startup::Start;
use crate::state;
use crate::sync::{self, Replica, Sync};
use crate::text::{self, Message};
use crate::tree::{Drag, Press, Row};
use crate::ui::{take, write};

// A name the server stores and every member reads, so it is data and not copy.
const NEW_FOLDER: &str = "New folder";
const UNTITLED: &str = "Untitled";

#[derive(Clone)]
pub struct Status {
    /// The published address, which only a debug build puts on screen.
    pub address: Option<String>,
    /// What the person needs to read, or none when the workspace is up.
    pub detail: Option<Message>,
}

#[derive(Clone)]
pub struct Confirm {
    pub row: Row,
    pub title: String,
    pub detail: Option<String>,
}

#[derive(Clone)]
pub struct Screen {
    pub start: Start,
    pub status: Status,
    /// Cleared when no server answers, or when the server has no user.
    pub base: Option<String>,
    pub user: Option<UserId>,
    pub folders: State<Vec<Folder>>,
    pub documents: State<Vec<Document>>,
    pub open: State<Option<DocumentId>>,
    pub text: State<String>,
    pub replica: State<Option<Arc<Replica>>>,
    pub session: State<Option<tokio::task::JoinHandle<()>>>,
    pub expanded: State<Vec<FolderId>>,
    pub renaming: State<Option<Row>>,
    pub fresh: State<Option<Row>>,
    pub renaming_text: State<String>,
    pub confirm: State<Option<Confirm>>,
    pub notice: State<Option<String>>,
    pub drag: State<Option<Drag>>,
    pub press: State<Option<Press>>,
    /// The row that just landed somewhere else, and how far it slid to get there.
    pub shift: State<Option<(Row, f32)>>,
    /// The row under the pointer, which is the one whose nesting is drawn.
    pub hovered: State<Option<Row>>,
    /// The row the next create belongs to.
    pub selected: State<Option<Row>>,
    /// Where the pointer is, so a carried row can show a label beside it.
    pub pointer: State<Option<(f64, f64)>>,
    /// The closed folder a carried row is waiting over, with the token of that wait.
    pub dwell: State<Option<(FolderId, u64)>>,
    pub waits: State<u64>,
}

impl Screen {
    pub(crate) fn new(start: Start) -> Self {
        let found = discovery::resolve(start.server.clone(), &start.data_dir);
        let published = found.as_ref().and_then(|server| server.user.clone());
        let user = published.or_else(|| start.user.clone());
        let reachable = found.as_ref().is_some_and(|server| server.reachable);
        let base = match (&found, &user) {
            (Some(server), Some(_)) if server.reachable => Some(server.http.clone()),
            _ => None,
        };
        let status = status(found.as_ref(), reachable, &user);

        Self {
            start,
            status,
            base,
            user,
            folders: State::create(Vec::new()),
            documents: State::create(Vec::new()),
            open: State::create(None),
            text: State::create(String::new()),
            replica: State::create(None),
            session: State::create(None),
            expanded: State::create(Vec::new()),
            renaming: State::create(None),
            fresh: State::create(None),
            renaming_text: State::create(String::new()),
            confirm: State::create(None),
            notice: State::create(None),
            drag: State::create(None),
            press: State::create(None),
            shift: State::create(None),
            hovered: State::create(None),
            selected: State::create(None),
            pointer: State::create(None),
            dwell: State::create(None),
            waits: State::create(0),
        }
    }

    // Row handlers unmount the control that fired them, so their request goes to the window scope.
    pub(crate) fn fail(&self, error: http::Error) {
        let key = match error {
            http::Error::Offline => Message::Failed,
            http::Error::Refused(code) => refusal(&code),
            http::Error::Decode => Message::Failed,
        };

        write(self.notice, Some(text::text(key).into_owned()));
    }

    pub async fn refresh(&self) {
        let Some(base) = self.base.clone() else {
            return;
        };

        let request = {
            let base = base.clone();

            async move { tokio::join!(http::folders::list(&base), http::documents::list(&base)) }
        };

        let answer = sync::ask(request).await;
        match answer {
            (Ok(folders), Ok(documents)) => {
                write(self.folders, folders);
                write(self.documents, documents);
                write(self.notice, None);
            }
            (Err(error), _) | (_, Err(error)) => self.fail(error),
        }
    }

    pub async fn load(&self) {
        self.refresh().await;
        self.reopen();
    }

    // Only the last document opens by itself, and only while it still exists.
    pub(crate) fn reopen(&self) {
        if self.open.read().is_some() {
            return;
        }

        let documents = self.documents.read();
        let last = state::last_document(&self.start.data_dir)
            .filter(|id| documents.iter().any(|document| &document.id == id))
            .or_else(|| documents.first().map(|document| document.id.clone()));

        drop(documents);

        if let Some(document) = last {
            self.open_document(document);
        }
    }

    pub fn open_document(&self, document: DocumentId) {
        state::remember(&self.start.data_dir, document.clone());
        write(self.selected, Some(Row::Document(document.clone())));
        write(self.open, Some(document));
    }

    pub fn select(&self, row: &Row) {
        write(self.selected, Some(row.clone()));
    }

    /// Where a new row goes: under the selected folder, beside the selected document.
    pub fn create_parent(&self) -> Option<FolderId> {
        match self.selected.read().as_ref() {
            Some(Row::Folder(id)) => Some(id.clone()),
            Some(Row::Document(id)) => self.parent_of(&Row::Document(id.clone())),
            None => None,
        }
    }

    pub fn new_folder(&self, parent: Option<FolderId>) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.clone();
        let into = parent.clone();

        spawn_in_window(async move {
            let created =
                sync::ask(
                    async move { http::folders::create(&base, NEW_FOLDER, into.as_ref()).await },
                )
                .await;

            match created {
                Ok(folder) => {
                    if let Some(parent) = &parent {
                        screen.expand(parent);
                    }

                    write(screen.fresh, Some(Row::Folder(folder.id.clone())));
                    screen.start_rename(&Row::Folder(folder.id));
                    screen.refresh().await;
                }
                Err(error) => screen.fail(error),
            }
        });
    }

    pub fn new_document(&self, folder: Option<FolderId>) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.clone();
        let into = folder.clone();

        spawn_in_window(async move {
            let created =
                sync::ask(
                    async move { http::documents::create(&base, UNTITLED, into.as_ref()).await },
                )
                .await;

            match created {
                Ok(document) => {
                    if let Some(folder) = &folder {
                        screen.expand(folder);
                    }

                    screen.open_document(document.id.clone());
                    write(screen.fresh, Some(Row::Document(document.id.clone())));
                    screen.start_rename(&Row::Document(document.id));
                    screen.refresh().await;
                }
                Err(error) => screen.fail(error),
            }
        });
    }

    // The field opens empty with the current name as its hint, so typing replaces it.
    pub fn start_rename(&self, row: &Row) {
        if self.renaming.read().as_ref() == Some(row) {
            return;
        }

        write(self.renaming_text, String::new());
        write(self.renaming, Some(row.clone()));
    }

    pub fn cancel_rename(&self) {
        let Some(row) = take(self.renaming) else {
            return;
        };

        write(self.renaming_text, String::new());
        let Some(fresh) = take(self.fresh).filter(|fresh| *fresh == row) else {
            return;
        };

        // The row was never named, so it was never wanted.
        match fresh {
            Row::Folder(id) => self.delete_folder(id),
            Row::Document(id) => {
                if self.open.read().as_ref() == Some(&id) {
                    write(self.open, None);
                }

                self.delete_document(id);
            }
        }
    }

    pub fn commit_rename(&self) {
        let Some(row) = take(self.renaming) else {
            return;
        };
        let name = self.renaming_text.read().trim().to_string();

        if name.is_empty() {
            return;
        }

        let Some(base) = self.base.clone() else {
            return;
        };
        let fresh = take(self.fresh).filter(|fresh| *fresh == row);
        let screen = self.clone();
        let typed = name.clone();

        spawn_in_window(async move {
            let result = sync::ask(async move {
                match &row {
                    Row::Folder(id) => http::folders::rename(&base, id, &typed).await.map(|_| ()),
                    Row::Document(id) => {
                        http::documents::rename(&base, id, &typed).await.map(|_| ())
                    }
                }
            })
            .await;

            match result {
                Ok(()) => {
                    if matches!(fresh, Some(Row::Document(_))) {
                        screen.head(&name);
                    }

                    screen.refresh().await
                }
                Err(error) => screen.fail(error),
            }
        });
    }

    // A document made in this window opens with its own name as a heading.
    pub(crate) fn head(&self, name: &str) {
        let Some(replica) = self.replica.read().clone() else {
            return;
        };

        if !replica.text().is_empty() {
            return;
        }

        let heading = format!("# {name}\n\n");

        replica.set_text(&heading);
        write(self.text, heading);
    }

    pub fn ask_delete(&self, row: Row, title: String, detail: Option<String>) {
        write(self.confirm, Some(Confirm { row, title, detail }));
    }

    pub fn cancel_delete(&self) {
        write(self.confirm, None);
    }

    pub fn delete_confirmed(&self) {
        let Some(confirm) = take(self.confirm) else {
            return;
        };

        match &confirm.row {
            Row::Folder(id) => {
                let open = self.open.read().clone();
                let gone = open.is_some_and(|document| {
                    self.documents_in(id).contains(&Row::Document(document))
                });

                if gone {
                    write(self.open, None);
                }

                self.delete_folder(id.clone());
            }
            Row::Document(id) => {
                if self.open.read().as_ref() == Some(id) {
                    write(self.open, None);
                }

                self.delete_document(id.clone());
            }
        }
    }

    pub(crate) fn delete_folder(&self, id: FolderId) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.clone();

        spawn_in_window(async move {
            let removed = sync::ask(async move { http::folders::delete(&base, &id).await }).await;

            match removed {
                Ok(()) => screen.refresh().await,
                Err(error) => screen.fail(error),
            }
        });
    }

    pub(crate) fn delete_document(&self, id: DocumentId) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.clone();

        spawn_in_window(async move {
            let removed = sync::ask(async move { http::documents::delete(&base, &id).await }).await;

            match removed {
                Ok(()) => screen.refresh().await,
                Err(error) => screen.fail(error),
            }
        });
    }

    // Ports change when the server restarts, so the sync task owns the retry loop.
    pub async fn connect(&self, document: Option<DocumentId>) {
        if let Some(previous) = take(self.session) {
            previous.abort();
        }

        let Some(document) = document else {
            write(self.replica, None);
            write(self.text, String::new());

            return;
        };

        let Some(user) = self.user.clone() else {
            return;
        };
        let session = Sync::open(
            self.start.server.clone(),
            &self.start.data_dir,
            document,
            &user,
        );
        let replica = session.replica();
        let mut changes = replica.changed();

        write(self.replica, Some(Arc::clone(&replica)));
        write(self.text, replica.text());
        write(
            self.session,
            Some(sync::runtime().spawn(async move {
                let _ = session.run().await;
            })),
        );

        while changes.changed().await.is_ok() {
            write(self.text, replica.text());
        }
    }
}

// The server names a refusal, and the words for it live in `crate::text`.
fn refusal(code: &str) -> Message {
    match code {
        "folder_cycle" => Message::FolderCycle,
        "no_such_folder" | "no_such_document" => Message::Missing,
        _ => Message::Failed,
    }
}

fn status(found: Option<&discovery::Server>, reachable: bool, user: &Option<UserId>) -> Status {
    match found {
        Some(server) if reachable && user.is_none() => Status {
            address: Some(server.http.clone()),
            detail: Some(Message::NotSetUp),
        },
        Some(server) if reachable => Status {
            address: Some(server.http.clone()),
            detail: None,
        },
        Some(server) => Status {
            address: Some(server.http.clone()),
            detail: Some(Message::NotAvailable),
        },
        None => Status {
            address: None,
            detail: Some(Message::NotAvailable),
        },
    }
}
