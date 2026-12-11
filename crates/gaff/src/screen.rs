use std::sync::Arc;

use freya::prelude::*;

use crate::discovery;
use crate::http::{self, Document, Folder, Person, Profile};
use crate::ids::{DocumentId, FolderId, UserId};
use crate::startup::Start;
use crate::state;
use crate::sync::{self, ChatEntry, Live, Replica, Sync};
use crate::text::{self, Message};
use crate::tree::{Drag, Press, Row};
use crate::ui::{take, write};

// A name the server stores and every member reads, so it is data and not copy.
const NEW_FOLDER: &str = "New folder";
const UNTITLED: &str = "Untitled";

#[derive(Clone)]
pub struct Status {
    // A debug build puts it on screen; a release build does not.
    pub address: Option<String>,
    pub detail: Option<Message>,
}

/// One page of the settings screen. The rail lists them in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Agents,
    Appearance,
}

impl Section {
    pub const ALL: [Section; 2] = [Section::Agents, Section::Appearance];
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
    // Cleared when no server answers, or when the server has no user.
    pub base: Option<String>,
    pub user: Option<UserId>,
    pub folders: State<Vec<Folder>>,
    pub documents: State<Vec<Document>>,
    pub open: State<Option<DocumentId>>,
    pub text: State<String>,
    // The window shows the rendered text until a person asks to write in it.
    pub edit: State<bool>,
    pub chat: State<Vec<ChatEntry>>,
    pub draft: State<String>,
    pub people: State<Vec<Person>>,
    pub profile: State<Option<Profile>>,
    // The settings screen holds the window while a section is named.
    pub settings: State<Option<Section>>,
    pub opens_in_editor: State<bool>,
    pub agent_name: State<String>,
    pub agent_instructions: State<String>,
    pub agent_model: State<String>,
    pub agent_base: State<String>,
    pub agent_key: State<String>,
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
    // The row that just landed somewhere else, and how far it slid to get there.
    pub shift: State<Option<(Row, f32)>>,
    // The row whose nesting is drawn.
    pub hovered: State<Option<Row>>,
    pub selected: State<Option<Row>>,
    // How the socket to the room stands, so the pane can word it.
    pub live: State<Live>,
    pub pointer: State<Option<(f64, f64)>>,
    // The second field is the token of that wait.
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
            edit: State::create(false),
            chat: State::create(Vec::new()),
            draft: State::create(String::new()),
            people: State::create(Vec::new()),
            profile: State::create(None),
            settings: State::create(None),
            opens_in_editor: State::create(false),
            agent_name: State::create(String::new()),
            agent_instructions: State::create(String::new()),
            agent_model: State::create(String::new()),
            agent_base: State::create(String::new()),
            agent_key: State::create(String::new()),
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
            live: State::create(Live::Open),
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
        self.load_people().await;
        self.reopen();
    }

    // The switcher names the view it switches to, so the pane answers with that view.
    pub fn show_edit(&self, edit: bool) {
        write(self.edit, edit);
    }

    // A chat line names its writer, and the name comes from the server's list of people.
    pub fn person_name(&self, author: &UserId) -> Option<String> {
        self.people
            .read()
            .iter()
            .find(|person| &person.id == author)
            .map(|person| person.display_name.clone())
    }

    async fn load_people(&self) {
        let Some(base) = self.base.clone() else {
            return;
        };

        if let Ok(people) = sync::ask(async move { http::users::list(&base).await }).await {
            write(self.people, people);
        }
    }

    pub fn open_settings(&self) {
        write(self.settings, Some(Section::Agents));

        let screen = self.clone();

        spawn_in_window(async move { screen.fill_profile().await });
    }

    pub fn close_settings(&self) {
        write(self.settings, None);
    }

    pub fn show_section(&self, section: Section) {
        write(self.settings, Some(section));

        if section != Section::Agents || self.profile.read().is_some() {
            return;
        }

        let screen = self.clone();

        spawn_in_window(async move { screen.fill_profile().await });
    }

    // The appearance choice decides the view the window opens on, and it applies here and now.
    pub fn set_opens_in_editor(&self, edit: bool) {
        write(self.opens_in_editor, edit);
        write(self.edit, edit);
        self.remember_view();
    }

    async fn fill_profile(&self) {
        let Some(base) = self.base.clone() else {
            return;
        };

        let found = sync::ask(async move { http::agent::get(&base).await }).await;

        match found {
            Ok(profile) => {
                write(self.agent_name, profile.display_name.clone());
                write(
                    self.agent_instructions,
                    profile.instructions.clone().unwrap_or_default(),
                );
                write(self.agent_model, profile.model.clone());
                write(
                    self.agent_base,
                    profile.base_url.clone().unwrap_or_default(),
                );
                // The key never leaves the server, so its box opens blank.
                write(self.agent_key, String::new());
                write(self.profile, Some(profile));
            }
            Err(error) => self.fail(error),
        }
    }

    pub fn save_agent(&self) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.clone();
        let typed = self.agent_name.read().trim().to_string();
        // An empty name box leaves the name the server holds, so the form never sends a blank.
        let display_name = match typed.is_empty() {
            true => self
                .profile
                .read()
                .as_ref()
                .map(|profile| profile.display_name.clone())
                .unwrap_or_default(),
            false => typed,
        };
        let instructions = self.agent_instructions.read().trim().to_string();
        let model = self.agent_model.read().trim().to_string();
        let address = self.agent_base.read().trim().to_string();
        let key = self.agent_key.read().trim().to_string();

        spawn_in_window(async move {
            let saved = sync::ask(async move {
                http::agent::save(
                    &base,
                    &display_name,
                    (!instructions.is_empty()).then_some(instructions.as_str()),
                    &model,
                    (!address.is_empty()).then_some(address.as_str()),
                    (!key.is_empty()).then_some(key.as_str()),
                )
                .await
            })
            .await;

            match saved {
                Ok(profile) => write(screen.profile, Some(profile)),
                Err(error) => screen.fail(error),
            }
        });
    }

    /// Sends the draft and leaves the rest to the run, which answers in the chat.
    pub fn send(&self) {
        let draft = self.draft.read().trim().to_string();
        let Some(base) = self.base.clone() else {
            return;
        };
        let Some(document) = self.open.read().clone() else {
            return;
        };

        if draft.is_empty() {
            return;
        }

        let screen = self.clone();

        spawn_in_window(async move {
            let asked =
                sync::ask(async move { http::documents::ask(&base, &document, &draft).await })
                    .await;

            match asked {
                Ok(()) => write(screen.draft, String::new()),
                Err(error) => screen.fail(error),
            }
        });
    }

    // Only the last document opens by itself, and only while it still exists.
    pub(crate) fn reopen(&self) {
        if self.open.read().is_some() {
            return;
        }

        let saved = state::load(&self.start.data_dir);

        write(self.opens_in_editor, saved.opens_in_editor);

        let documents = self.documents.read();
        let last = saved
            .document
            .clone()
            .filter(|id| documents.iter().any(|document| &document.id == id))
            .or_else(|| documents.first().map(|document| document.id.clone()));

        drop(documents);

        if let Some(document) = last {
            self.open_document(document);
        }

        // The window opens on the view the person chose, and the switcher takes it from there.
        if saved.opens_in_editor {
            write(self.edit, true);
        }

        self.restore(&saved);
        // The open document saved the view before the restored folders and row went back in.
        self.remember_view();
    }

    // A row or a folder the server no longer holds is dropped, so a stale file never hides the tree.
    fn restore(&self, saved: &state::View) {
        let folders = self.folders.read();
        let kept = saved
            .expanded
            .iter()
            .filter(|id| folders.iter().any(|folder| &folder.id == *id))
            .cloned()
            .collect();

        drop(folders);
        write(self.expanded, kept);

        let Some(row) = saved.selected.clone().filter(|row| self.has_row(row)) else {
            return;
        };

        write(self.selected, Some(row));
    }

    fn has_row(&self, row: &Row) -> bool {
        match row {
            Row::Folder(id) => self.folders.read().iter().any(|folder| &folder.id == id),
            Row::Document(id) => self
                .documents
                .read()
                .iter()
                .any(|document| &document.id == id),
        }
    }

    pub fn open_document(&self, document: DocumentId) {
        write(self.selected, Some(Row::Document(document.clone())));
        write(self.open, Some(document));
        self.remember_view();
    }

    /// A document holds a room once a person has named it, and the placeholder name is no name.
    pub fn named(&self, document: &DocumentId) -> bool {
        self.name_of(&Row::Document(document.clone()))
            .is_some_and(|name| name != UNTITLED)
    }

    pub fn select(&self, row: &Row) {
        write(self.selected, Some(row.clone()));
        self.remember_view();
    }

    pub fn remember_view(&self) {
        let view = state::View {
            document: self.open.read().clone(),
            expanded: self.expanded.read().clone(),
            selected: self.selected.read().clone(),
            opens_in_editor: *self.opens_in_editor.read(),
        };

        state::save(&self.start.data_dir, &view);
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
            write(self.chat, Vec::new());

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
        let mut watched = replica.watched();

        write(self.replica, Some(Arc::clone(&replica)));
        write(self.text, replica.text());
        write(self.chat, replica.chat());
        write(self.live, replica.live());
        write(
            self.session,
            Some(sync::runtime().spawn(async move {
                let _ = session.run().await;
            })),
        );

        loop {
            tokio::select! {
                changed = changes.changed() => {
                    if changed.is_err() {
                        return;
                    }

                    write(self.text, replica.text());
                    write(self.chat, replica.chat());
                }
                moved = watched.changed() => {
                    if moved.is_err() {
                        return;
                    }

                    write(self.live, *watched.borrow());
                }
            }
        }
    }
}

// The server names a refusal, and the words for it live in `crate::text`.
fn refusal(code: &str) -> Message {
    match code {
        "folder_cycle" => Message::FolderCycle,
        "agent_busy" => Message::AgentBusy,
        "agent_not_set_up" => Message::AgentNotSetUp,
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
