use std::collections::BTreeMap;
use std::sync::Arc;

use rune::{AppHandle, Latest, TextEdit, Waker};
use rune_kit::ComboboxState;
use tokio::task::JoinHandle;

use crate::discovery;
use crate::http::connector::{Check, Field as Box, Service, Source, Step};
use crate::http::{self, Agent, Connector, Document, Folder, Model, Person, Provider};
use crate::ids::{AgentId, ConnectorId, DocumentId, FolderId, UserId};
use crate::startup::Start;
use crate::state;
use crate::sync::{self, ChatEntry, Live, Replica, Sync};
use crate::text::{self, Message};
use crate::tree::Row;

// A name the server stores and every member reads, so it is data and not copy.
const NEW_FOLDER: &str = "New folder";
const UNTITLED: &str = "Untitled";

#[derive(Clone)]
pub struct Status {
    // A debug build puts it on screen; a release build does not.
    pub address: Option<String>,
    pub detail: Option<Message>,
}

/// Where a failure belongs: the surface the person acted on, so the words stand beside it.
/// Which box of the agent form a failure belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Model,
    Key,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    Tree,
    Chat,
    Form,
}

#[derive(Clone)]
pub struct Notice {
    pub at: Where,
    pub text: String,
}

/// What a confirm does once the person agrees.
#[derive(Clone)]
pub enum Act {
    Row(Row),
    Connector(ConnectorId),
    Agent(AgentId),
}

#[derive(Clone)]
pub struct Confirm {
    pub act: Act,
    pub title: String,
    pub detail: Option<String>,
    // The word on the button, so removing a key does not read as deleting a document.
    pub verb: Message,
}

/// Which page of settings stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Agents,
    Connectors,
}

/// One connector's dialog: its name and the boxes its service asks for, as the person types them.
#[derive(Clone)]
pub struct Edit {
    pub id: ConnectorId,
    pub source: Source,
    pub service: String,
    pub steps: Vec<Step>,
    pub name: TextEdit,
    pub boxes: Vec<Filled>,
    // Whether the name box stands empty, so the line under it stands.
    pub unnamed: bool,
    pub result: Option<Check>,
    pub checking: bool,
}

/// One box of a dialog: the field it fills, and what it holds.
#[derive(Clone)]
pub struct Filled {
    pub field: Box,
    pub edit: TextEdit,
}

impl Edit {
    // A box opens under dots when it holds a secret, and plain when it holds none, so it can be
    // typed in.
    fn new(connector: &Connector, service: &Service) -> Self {
        let boxes = service
            .fields
            .iter()
            .map(|field| {
                let held = connector
                    .values
                    .get(&field.name)
                    .cloned()
                    .unwrap_or_default();
                let mut edit = TextEdit::new(&held);

                edit.set_revealed(!field.secret || held.is_empty());

                Filled {
                    field: field.clone(),
                    edit,
                }
            })
            .collect();

        Self {
            id: connector.id.clone(),
            source: connector.source,
            service: service.label.clone(),
            steps: service.steps.clone(),
            name: TextEdit::new(&connector.name),
            boxes,
            unnamed: false,
            result: None,
            checking: false,
        }
    }

    /// A step's link with the boxes filled in, or `None` when a box it names stands empty.
    pub fn link(&self, href: &str) -> Option<String> {
        http::connector::fill_link(href, &self.values())
    }

    /// What the dialog would save, in the shape the wire takes.
    pub fn values(&self) -> BTreeMap<String, String> {
        self.boxes
            .iter()
            .map(|box_of| {
                (
                    box_of.field.name.clone(),
                    box_of.edit.text.trim().to_string(),
                )
            })
            .collect()
    }
}

/// One agent as the form holds it, and the two pickers it opens.
pub struct Form {
    /// The agent this form saves, or none while it makes a new one.
    pub id: Option<AgentId>,
    pub provider: String,
    pub name: TextEdit,
    pub instructions: TextEdit,
    /// The model the person chose, by the catalog's own id for it.
    pub model: String,
    /// The level it reasons at, out of the ones its model lists. Empty sends none, so the model
    /// reasons at its own default.
    pub effort: String,
    pub key: TextEdit,
    // Whether the key's box draws its value as dots until a person asks to see it.
    pub reveal: bool,
    pub result: Option<http::agent::Check>,
    pub checking: bool,
    pub model_pick: ComboboxState,
    // Whether the effort's list stands open.
    pub effort_open: bool,
}

impl Form {
    /// A new agent, empty but for the subscription it is added under.
    fn new(provider: &str) -> Self {
        Self {
            id: None,
            provider: provider.to_string(),
            name: TextEdit::default(),
            instructions: TextEdit::default(),
            model: String::new(),
            effort: String::new(),
            key: TextEdit::default(),
            reveal: true,
            result: None,
            checking: false,
            model_pick: ComboboxState::default(),
            effort_open: false,
        }
    }

    fn edit(agent: &Agent) -> Self {
        Self {
            id: Some(agent.id.clone()),
            provider: agent.provider.clone(),
            name: TextEdit::new(&agent.name),
            instructions: TextEdit::new(agent.instructions.as_deref().unwrap_or("")),
            model: agent.model.clone(),
            effort: agent.effort.clone().unwrap_or_default(),
            key: TextEdit::default(),
            reveal: true,
            result: None,
            checking: false,
            model_pick: ComboboxState::default(),
            effort_open: false,
        }
    }
}

/// What one load of the tree answered, so a newer answer replaces a slower older one.
pub struct Loaded {
    pub folders: Vec<Folder>,
    pub documents: Vec<Document>,
    pub people: Vec<Person>,
    pub failed: Option<http::Error>,
}

pub struct Screen {
    pub start: Start,
    pub status: Status,
    // Cleared when no server answers, or when the server has no user.
    pub base: Option<String>,
    pub user: Option<UserId>,
    pub folders: Vec<Folder>,
    pub documents: Vec<Document>,
    pub open: Option<DocumentId>,
    // The documents open in the top bar, in the order they were opened.
    pub tabs: Vec<DocumentId>,
    // The pane is one editable surface, and this is the text the room holds.
    pub body: TextEdit,
    // The text the room has already been told, so a keystroke sends only its own change.
    pub synced: String,
    pub chat: Vec<ChatEntry>,
    pub draft: TextEdit,
    // The words a person is looking a document up by, and where the palette stands.
    pub search: TextEdit,
    pub searching: bool,
    pub search_at: usize,
    // The chat stands on the right until a person puts it away.
    pub chat_open: bool,
    pub people: Vec<Person>,
    // The settings screen holds the window while it is up.
    pub settings: bool,
    pub page: Page,
    // One row per agent the device holds, in the order the server lists them, so the first one is
    // the one a run uses.
    pub agents: Vec<Agent>,
    // The subscriptions an agent may be added under, so the page keeps no list of its own.
    pub providers: Vec<Provider>,
    // The catalog the form offers, read when the form opens.
    pub models: Vec<Model>,
    // Whether the last read of the catalog failed, so the form can say why it stands empty.
    pub models_unread: bool,
    // The form standing over the page, while one is open.
    pub form: Option<Form>,
    // One row per connector the device holds, in the order the server lists them.
    pub connectors: Vec<Connector>,
    // The services the server names, so the page draws a group and a dialog per one it is handed.
    pub services: Vec<Service>,
    // The menu Add connector opens, and the dialog that follows a choice in it.
    pub adding: bool,
    pub edit: Option<Edit>,
    pub replica: Option<Arc<Replica>>,
    pub session: Option<JoinHandle<()>>,
    pub expanded: Vec<FolderId>,
    pub renaming: Option<Row>,
    pub rename: TextEdit,
    pub fresh: Option<Row>,
    pub confirm: Option<Confirm>,
    pub notice: Option<Notice>,
    // Boxes of the form that cannot be sent as they stand, and what each one wants.
    pub field_error: Vec<(Field, Message)>,
    pub drag: Option<crate::tree::Drag>,
    // The row a pointer went down on, before it travelled far enough to carry it.
    pub holding: Option<Row>,
    pub selected: Option<Row>,
    // How the socket to the room stands, so the pane can word it.
    pub live: Live,
    // How much room each side panel holds. A drag sets it, and the view reads it.
    pub sidebar: f32,
    pub chat_width: f32,
    // Where a panel drag began, so the pointer's travel counts from one place.
    pub grip_from: Option<f32>,
    // A closed folder a carried row rests on, and the moment it opens.
    pub dwell: Option<crate::drag::Dwell>,
    // The document the pane took the keyboard for, so a new one takes it once.
    pub focused_on: Option<DocumentId>,
    handle: AppHandle<Screen>,
    waker: Waker,
    pub load: Latest<Loaded>,
    pub agent_load: Latest<Option<http::agent::Listed>>,
    pub model_load: Latest<Option<Vec<Model>>>,
    pub connector_load: Latest<Option<(Vec<Connector>, Vec<Service>)>>,
}

impl Screen {
    pub fn new(start: Start, handle: AppHandle<Screen>, waker: Waker) -> Self {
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
            folders: Vec::new(),
            documents: Vec::new(),
            open: None,
            tabs: Vec::new(),
            body: TextEdit::default(),
            synced: String::new(),
            chat: Vec::new(),
            draft: TextEdit::default(),
            search: TextEdit::default(),
            searching: false,
            search_at: 0,
            chat_open: true,
            people: Vec::new(),
            settings: false,
            page: Page::default(),
            agents: Vec::new(),
            providers: Vec::new(),
            models: Vec::new(),
            models_unread: false,
            form: None,
            connectors: Vec::new(),
            services: Vec::new(),
            adding: false,
            edit: None,
            replica: None,
            session: None,
            expanded: Vec::new(),
            renaming: None,
            rename: TextEdit::default(),
            fresh: None,
            confirm: None,
            notice: None,
            field_error: Vec::new(),
            drag: None,
            holding: None,
            selected: None,
            live: Live::Idle,
            sidebar: crate::theme::SIDEBAR,
            chat_width: crate::theme::CHAT,
            grip_from: None,
            dwell: None,
            focused_on: None,
            load: Latest::new(waker.clone()),
            agent_load: Latest::new(waker.clone()),
            model_load: Latest::new(waker.clone()),
            connector_load: Latest::new(waker.clone()),
            waker,
            handle,
        }
    }

    /// The window's own handle, for work that lands later than it started.
    pub fn handle(&self) -> AppHandle<Screen> {
        self.handle.clone()
    }

    /// Words a failure for the surface it happened on, which is the one the person was using.
    pub fn fail_at(&mut self, at: Where, error: http::Error) {
        let key = match error {
            http::Error::Offline => Message::Failed,
            http::Error::Refused(code) => refusal(&code),
            http::Error::Decode => Message::Failed,
        };

        self.notice = Some(Notice {
            at,
            text: text::text(key).into_owned(),
        });
    }

    /// The tree's own failure: a row that could not be made, named, moved or removed.
    pub fn fail(&mut self, error: http::Error) {
        self.fail_at(Where::Tree, error);
    }

    /// Asks for the tree again. A newer ask replaces a slower older one, so a stale answer never
    /// lands after a newer one.
    pub fn refresh(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };

        self.load.request(base, |base| {
            let (folders, documents, people) = sync::runtime().block_on(async {
                tokio::join!(
                    http::folders::list(&base),
                    http::documents::list(&base),
                    http::users::list(&base),
                )
            });
            let (folders, documents, failed) = match (folders, documents) {
                (Ok(folders), Ok(documents)) => (folders, documents, None),
                (Err(error), _) => (Vec::new(), Vec::new(), Some(error)),
                (_, Err(error)) => (Vec::new(), Vec::new(), Some(error)),
            };

            Loaded {
                folders,
                documents,
                people: people.unwrap_or_default(),
                failed,
            }
        });
    }

    /// Applies the newest tree answer, if one arrived. Returns whether the window changed.
    pub fn received(&mut self) -> bool {
        let mut changed = false;

        if let Some(loaded) = self.load.take() {
            match loaded.failed {
                Some(error) => self.fail(error),
                None => {
                    self.folders = loaded.folders;
                    self.documents = loaded.documents;
                    self.people = loaded.people;
                    self.notice = None;
                    // A document the server no longer holds takes its tab with it, whether it
                    // went by a delete here, a folder above it, or another device.
                    self.forget_gone();
                    self.reopen();
                }
            }

            changed = true;
        }

        if let Some(listed) = self.agent_load.take() {
            self.fill_agents(listed);
            changed = true;
        }

        if let Some(models) = self.model_load.take() {
            self.models_unread = models.is_none();
            // A read that failed keeps the catalog the form already offers.
            if let Some(models) = models {
                self.models = models;
            }

            changed = true;
        }

        if let Some(connectors) = self.connector_load.take() {
            self.fill_connectors(connectors);
            changed = true;
        }

        changed
    }

    /// The first boot fills the tree and both settings pages, so the window opens with them.
    pub fn first_run(&mut self) {
        self.refresh();
        self.load_agents();
        self.load_connectors();
    }

    /// A field the person edits clears the words about it, so the line never outlives the fix.
    pub fn clear_field_error(&mut self, which: Field) {
        self.field_error.retain(|(at, _)| *at != which);
    }

    /// The words a box is owed, if it is one the form could not send.
    pub fn error(&self, which: Field) -> Option<Message> {
        self.field_error
            .iter()
            .find(|(at, _)| *at == which)
            .map(|(_, message)| message.clone())
    }

    // The switcher names the view it switches to, so the pane answers with that view.
    // A chat line names its writer, and the name comes from the server's list of people.
    pub fn person_name(&self, author: &UserId) -> Option<String> {
        self.people
            .iter()
            .find(|person| &person.id == author)
            .map(|person| person.display_name.clone())
    }

    pub fn open_settings(&mut self) {
        self.settings = true;

        if self.agents.is_empty() {
            self.load_agents();
        }

        self.load_connectors();
    }

    pub fn close_settings(&mut self) {
        self.settings = false;
        self.page = Page::default();
    }

    /// Which page of settings stands. The rail names it, and the body follows.
    pub fn show_page(&mut self, page: Page) {
        self.page = page;
        // The menu holds rows of the page that opened it, so a page change puts it away.
        self.adding = false;
    }

    fn load_connectors(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };

        self.connector_load.request(base, |base| {
            sync::runtime().block_on(async { http::connector::list(&base).await.ok() })
        });
    }

    fn fill_connectors(&mut self, loaded: Option<(Vec<Connector>, Vec<Service>)>) {
        let Some((connectors, services)) = loaded else {
            return;
        };

        // The page holds no dialog for a service this build does not know, so its rows stay out.
        self.services = services
            .into_iter()
            .filter(|service| service.id != Source::Other)
            .collect();
        self.connectors = connectors
            .into_iter()
            .filter(|connector| connector.source != Source::Other)
            .collect();
    }

    /// The services a row may be added for: the ones the server sends.
    pub fn services(&self) -> &[Service] {
        &self.services
    }

    /// The rows of one service, in the order the server listed them.
    pub fn connectors_of(&self, service: &Source) -> Vec<&Connector> {
        self.connectors
            .iter()
            .filter(|connector| connector.source == *service)
            .collect()
    }

    /// Opens the menu that names the services a row can be added for.
    pub fn start_adding(&mut self) {
        self.adding = true;
    }

    pub fn stop_adding(&mut self) {
        self.adding = false;
    }

    pub fn toggle_adding(&mut self) {
        self.adding = !self.adding;
    }

    /// Adds a row of the service the person chose, then opens its dialog, so the boxes stand at
    /// once.
    pub fn add_connector(&mut self, source: Source) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();

        self.adding = false;

        sync::runtime().spawn(async move {
            let created =
                sync::ask(async move { http::connector::create(&base, source).await }).await;

            screen.update_if(|s, _| {
                match created {
                    Ok(connector) => {
                        let id = connector.id.clone();

                        s.connectors.push(connector);
                        s.open_edit(&id);
                    }
                    Err(error) => s.fail_at(Where::Form, error),
                }

                true
            });
        });
    }

    pub fn open_edit(&mut self, id: &ConnectorId) {
        let Some(connector) = self.connectors.iter().find(|one| &one.id == id) else {
            return;
        };
        let Some(service) = self
            .services
            .iter()
            .find(|service| service.id == connector.source)
        else {
            return;
        };

        self.edit = Some(Edit::new(connector, service));
    }

    /// A step's link, from the open dialog and the boxes as they stand.
    pub fn link(&self, href: &str) -> Option<String> {
        self.edit.as_ref().and_then(|edit| edit.link(href))
    }

    /// Says which box stands empty before a service's page can open.
    pub fn need_api_key(&mut self) {
        self.notice = Some(Notice {
            at: Where::Form,
            text: text::text(Message::NeedApiKey).into_owned(),
        });
    }

    pub fn cancel_edit(&mut self) {
        // A row whose dialog is called off without a name was never wanted, so it goes.
        if let Some(edit) = self.edit.take()
            && edit.name.text.trim().is_empty()
            && self
                .connectors
                .iter()
                .any(|one| one.id == edit.id && one.name.is_empty())
        {
            self.delete_connector(edit.id);
        }
    }

    pub fn save_edit(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let Some(edit) = self.edit.clone() else {
            return;
        };
        let name = edit.name.text.trim().to_string();

        // The name is what a person calls the account, so the row cannot stand without one.
        if name.is_empty() {
            if let Some(open) = self.edit.as_mut() {
                open.unnamed = true;
            }

            return;
        }

        let values = edit.values();
        let id = edit.id.clone();
        let screen = self.handle();

        sync::runtime().spawn(async move {
            let saved =
                sync::ask(async move { http::connector::save(&base, &id, &name, &values).await })
                    .await;

            screen.update_if(|s, _| {
                match saved {
                    Ok(connector) => {
                        s.edit = None;

                        match s.connectors.iter_mut().find(|one| one.id == connector.id) {
                            Some(held) => *held = connector,
                            None => s.connectors.push(connector),
                        }
                    }
                    Err(error) => s.fail_at(Where::Form, error),
                }

                true
            });
        });
    }

    /// Asks the service whether the boxes answer, before anything is saved.
    pub fn check_edit(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let Some(edit) = self.edit.clone() else {
            return;
        };

        if let Some(open) = self.edit.as_mut() {
            open.checking = true;
            open.result = None;
        }

        let values = edit.values();
        let id = edit.id.clone();
        let screen = self.handle();

        sync::runtime().spawn(async move {
            let answer =
                sync::ask(async move { http::connector::test(&base, &id, &values).await }).await;

            screen.update_if(move |s, _| {
                if let Some(open) = s.edit.as_mut() {
                    open.checking = false;
                    open.result = Some(answer);
                }

                true
            });
        });
    }

    /// Asks before a key goes, because a pasted token is not something a person keeps a copy of.
    pub fn ask_remove_connector(&mut self, id: ConnectorId) {
        let Some(connector) = self.connectors.iter().find(|one| one.id == id) else {
            return;
        };
        // A row added and not yet named still has to be removable, so it goes by its service.
        let name = match connector.name.trim() {
            "" => self
                .services
                .iter()
                .find(|service| service.id == connector.source)
                .map(|service| service.label.clone())
                .unwrap_or_else(|| text::text(Message::Trello).into_owned()),
            typed => typed.to_string(),
        };
        let title = text::text(Message::RemoveConnectorTitle { name }).into_owned();

        self.confirm = Some(Confirm {
            act: Act::Connector(id),
            title,
            detail: None,
            verb: Message::Remove,
        });
    }

    fn delete_connector(&mut self, id: ConnectorId) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();
        let gone_id = id.clone();

        sync::runtime().spawn(async move {
            let gone =
                sync::ask(async move { http::connector::remove(&base, &gone_id).await }).await;

            screen.update_if(move |s, _| {
                match gone {
                    Ok(()) => s.connectors.retain(|one| one.id != id),
                    Err(error) => s.fail_at(Where::Form, error),
                }

                true
            });
        });
    }

    fn load_agents(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };

        self.agent_load.request(base, |base| {
            sync::runtime().block_on(async { http::agent::list(&base).await.ok() })
        });
    }

    fn fill_agents(&mut self, listed: Option<http::agent::Listed>) {
        let Some(listed) = listed else {
            return;
        };

        self.agents = listed.agents;
        self.providers = listed.providers;
    }

    /// Reads the catalog when a form opens, so the window never waits on it at boot.
    fn load_models(&mut self, provider: &str) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let provider = provider.to_string();

        self.model_load.request(base, move |base| {
            sync::runtime().block_on(async { http::agent::models(&base, &provider).await.ok() })
        });
    }

    /// Opens the form for a new agent under the subscription a person chose.
    pub fn start_agent(&mut self, provider: &str) {
        self.adding = false;
        self.field_error.clear();
        self.form = Some(Form::new(provider));
        self.load_models(provider);
    }

    /// Opens one agent as the form that edits it, with the key it holds under dots.
    pub fn open_agent(&mut self, id: &AgentId) {
        let Some(agent) = self.agents.iter().find(|one| &one.id == id) else {
            return;
        };
        let form = Form::edit(agent);
        let provider = form.provider.clone();

        self.field_error.clear();
        self.form = Some(form);
        self.load_models(&provider);
        self.load_key(id.clone());
    }

    // A key the device holds comes back only for this page, and only while the box stands empty.
    fn load_key(&mut self, id: AgentId) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();

        let asked = id.clone();

        sync::runtime().spawn(async move {
            let key = sync::ask(async move { http::agent::device_key(&base, &asked).await }).await;

            screen.update_if(move |s, _| {
                let Ok(key) = key else {
                    return false;
                };
                let Some(form) = s.form.as_mut() else {
                    return false;
                };

                // A key that lands after the person typed one of their own never replaces it.
                if form.id.as_ref() != Some(&id) || !form.key.text.is_empty() {
                    return false;
                }

                form.reveal = key.is_empty();
                form.key = TextEdit::new(&key);
                form.key.set_revealed(form.reveal);

                true
            });
        });
    }

    pub fn close_form(&mut self) {
        self.form = None;
        self.field_error.clear();
    }

    /// The efforts the chosen model reasons at, empty when the catalog lists none.
    pub fn efforts(&self) -> Vec<String> {
        let Some(form) = self.form.as_ref() else {
            return Vec::new();
        };

        self.models
            .iter()
            .find(|model| model.id == form.model)
            .map(|model| model.efforts.clone())
            .unwrap_or_default()
    }

    // The catalog lists the levels a model takes, not the one it takes by default. So a chosen
    // model opens on no level and the run sends none.
    pub fn pick_model(&mut self, id: &str) {
        if let Some(form) = self.form.as_mut() {
            form.model = id.to_string();
            form.effort = String::new();
            form.effort_open = false;
            form.result = None;
        }

        self.clear_field_error(Field::Model);
    }

    /// The level the person pressed, or none for the model's own default.
    pub fn pick_effort(&mut self, level: Option<String>) {
        if let Some(form) = self.form.as_mut() {
            form.effort = level.unwrap_or_default();
            form.effort_open = false;
            form.result = None;
        }
    }

    pub fn open_effort(&mut self, open: bool) {
        if let Some(form) = self.form.as_mut() {
            form.effort_open = open;
        }
    }

    /// The model's name as a person reads it, or the id when the catalog no longer lists it.
    pub fn model_name(&self, id: &str) -> String {
        self.models
            .iter()
            .find(|model| model.id == id)
            .map(|model| model.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    /// What the row under an agent shows: the model it runs, then the effort it runs it at.
    pub fn agent_meta(&self, agent: &Agent) -> String {
        text::text(Message::AgentMeta {
            model: self.model_name(&agent.model),
            effort: agent.effort.clone(),
        })
        .into_owned()
    }

    /// The subscriptions a row may be added under: the ones the server sends.
    pub fn providers(&self) -> &[Provider] {
        &self.providers
    }

    pub fn provider_name(&self, id: &str) -> String {
        self.providers
            .iter()
            .find(|provider| provider.id == id)
            .map(|provider| provider.name.clone())
            .unwrap_or_default()
    }

    /// The page a person makes a key on, for the link under the key's box.
    pub fn console(&self, id: &str) -> Option<String> {
        self.providers
            .iter()
            .find(|provider| provider.id == id)
            .map(|provider| provider.console.clone())
    }

    /// The rows of one subscription, in the order the server listed them.
    pub fn agents_of(&self, provider: &str) -> Vec<&Agent> {
        self.agents
            .iter()
            .filter(|agent| agent.provider == provider)
            .collect()
    }

    /// The agent a run uses: the first in the list, which needs its model and its key.
    pub fn agent_ready(&self) -> bool {
        self.agents
            .first()
            .is_some_and(|agent| agent.has_key && !agent.model.trim().is_empty())
    }

    /// The name the chat colours, which is the first agent's.
    pub fn agent_name(&self) -> Option<String> {
        self.agents.first().map(|agent| agent.name.clone())
    }

    // Whether the agent this form edits already holds a key, so a blank box stands for it.
    fn holds_key(&self, id: &Option<AgentId>) -> bool {
        id.as_ref()
            .is_some_and(|id| self.agents.iter().any(|one| &one.id == id && one.has_key))
    }

    /// Asks the gateway whether it accepts the model and the key, before anything is saved.
    pub fn check_agent(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let Some(form) = self.form.as_ref() else {
            return;
        };
        let provider = form.provider.clone();
        let model = form.model.clone();
        let key = form.key.text.trim().to_string();
        let id = form.id.clone();
        let holds = key.is_empty() && self.holds_key(&id);

        self.field_error.clear();

        if model.is_empty() {
            self.field_error.push((Field::Model, Message::Required));

            return;
        }

        if key.is_empty() && !holds {
            self.field_error.push((Field::Key, Message::Required));

            return;
        }

        if let Some(form) = self.form.as_mut() {
            form.checking = true;
            form.result = None;
        }

        let screen = self.handle();

        sync::runtime().spawn(async move {
            let key = (!key.is_empty()).then_some(key);
            let answer = sync::ask(async move {
                http::agent::test(&base, id.as_ref(), &provider, &model, key.as_deref()).await
            })
            .await;

            screen.update_if(move |s, _| {
                if let Some(form) = s.form.as_mut() {
                    form.checking = false;
                    form.result = Some(answer);
                }

                true
            });
        });
    }

    pub fn save_agent(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let Some(form) = self.form.as_ref() else {
            return;
        };

        self.field_error.clear();

        let name = form.name.text.trim().to_string();
        let instructions = form.instructions.text.trim().to_string();
        let model = form.model.clone();
        // A level its model no longer lists goes, so the run never sends one the model cannot take.
        let effort = self
            .efforts()
            .into_iter()
            .find(|level| *level == form.effort);
        let provider = form.provider.clone();
        let key = form.key.text.trim().to_string();
        let id = form.id.clone();
        let holds = key.is_empty() && self.holds_key(&id);

        // A run needs a name, a model and a key, so the form shows what stands missing and sends
        // nothing until it stands.
        for (field, missing) in [
            (Field::Name, name.is_empty()),
            (Field::Model, model.is_empty()),
            (Field::Key, key.is_empty() && !holds),
        ] {
            if missing {
                self.field_error.push((field, Message::Required));
            }
        }

        if !self.field_error.is_empty() {
            return;
        }

        let screen = self.handle();

        sync::runtime().spawn(async move {
            let saved = sync::ask(async move {
                let form = http::agent::Form {
                    provider: &provider,
                    name: &name,
                    model: &model,
                    effort: effort.as_deref(),
                    instructions: (!instructions.is_empty()).then_some(instructions.as_str()),
                    key: (!key.is_empty()).then_some(key.as_str()),
                };

                match &id {
                    Some(id) => http::agent::save(&base, id, &form).await,
                    None => http::agent::create(&base, &form).await,
                }
            })
            .await;

            screen.update_if(|s, _| {
                match saved {
                    Ok(agent) => {
                        s.form = None;
                        s.field_error.clear();

                        match s.agents.iter_mut().find(|one| one.id == agent.id) {
                            Some(held) => *held = agent,
                            None => s.agents.push(agent),
                        }
                    }
                    Err(error) => s.fail_at(Where::Form, error),
                }

                true
            });
        });
    }

    /// Asks before an agent goes, because the key it holds is not something a person keeps a copy of.
    pub fn ask_remove_agent(&mut self, id: AgentId) {
        let Some(agent) = self.agents.iter().find(|one| one.id == id) else {
            return;
        };
        let title = text::text(Message::RemoveAgentTitle {
            name: agent.name.clone(),
        })
        .into_owned();

        self.confirm = Some(Confirm {
            act: Act::Agent(id),
            title,
            detail: None,
            verb: Message::Remove,
        });
    }

    fn delete_agent(&mut self, id: AgentId) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();
        let gone_id = id.clone();

        sync::runtime().spawn(async move {
            let gone = sync::ask(async move { http::agent::remove(&base, &gone_id).await }).await;

            screen.update_if(move |s, _| {
                match gone {
                    Ok(()) => {
                        s.agents.retain(|one| one.id != id);

                        if s.form
                            .as_ref()
                            .is_some_and(|form| form.id.as_ref() == Some(&id))
                        {
                            s.close_form();
                        }
                    }
                    Err(error) => s.fail_at(Where::Form, error),
                }

                true
            });
        });
    }

    /// Sends the draft and leaves the rest to the run, which answers in the chat.
    pub fn send(&mut self) {
        let draft = self.draft.text.trim().to_string();
        let Some(base) = self.base.clone() else {
            return;
        };
        let Some(document) = self.open.clone() else {
            return;
        };

        if draft.is_empty() || !self.agent_ready() {
            return;
        }

        self.draft = TextEdit::default();
        let screen = self.handle();

        sync::runtime().spawn(async move {
            let asked =
                sync::ask(async move { http::documents::ask(&base, &document, &draft).await })
                    .await;

            if let Err(error) = asked {
                screen.update_if(|s, _| {
                    s.fail_at(Where::Chat, error);

                    true
                });
            }
        });
    }

    // Only the last document opens by itself, and only while it still exists.
    pub fn reopen(&mut self) {
        if self.open.is_some() {
            return;
        }

        let saved = state::load(&self.start.data_dir);
        let last = saved
            .document
            .clone()
            .filter(|id| self.documents.iter().any(|document| &document.id == id))
            .or_else(|| self.documents.first().map(|document| document.id.clone()));

        if let Some(document) = last {
            self.open_document(document);
        }

        self.restore(&saved);
        // The open document saved the view before the restored folders and row went back in.
        self.remember_view();
    }

    // A row or a folder the server no longer holds is dropped, so a stale file never hides the tree.
    fn restore(&mut self, saved: &state::View) {
        self.expanded = saved
            .expanded
            .iter()
            .filter(|id| self.folders.iter().any(|folder| &folder.id == *id))
            .cloned()
            .collect();

        match saved.selected.clone().filter(|row| self.has_row(row)) {
            Some(row) => self.selected = Some(row),
            None => self.selected = None,
        }
    }

    fn has_row(&self, row: &Row) -> bool {
        match row {
            Row::Folder(id) => self.folders.iter().any(|folder| &folder.id == id),
            Row::Document(id) => self.documents.iter().any(|document| &document.id == id),
        }
    }

    pub fn open_document(&mut self, document: DocumentId) {
        self.selected = Some(Row::Document(document.clone()));

        if !self.tabs.contains(&document) {
            self.tabs.push(document.clone());
        }

        self.open = Some(document);
        self.remember_view();
        self.connect();
    }

    /// Drops a tab whose document is gone, and the pane with it when it showed that document.
    fn forget_gone(&mut self) {
        let held = &self.documents;
        let before = self.tabs.len();

        self.tabs.retain(|id| held.iter().any(|one| &one.id == id));

        let open_gone = self.open.as_ref().is_some_and(|id| !self.tabs.contains(id));

        if open_gone {
            self.open = self.tabs.last().cloned();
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

        if self.open.as_ref() != Some(document) {
            return;
        }

        self.open = self.tabs.get(at.saturating_sub(1)).cloned();
        self.remember_view();
        self.connect();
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

    pub fn remember_view(&self) {
        let view = state::View {
            document: self.open.clone(),
            expanded: self.expanded.clone(),
            selected: self.selected.clone(),
        };

        state::save(&self.start.data_dir, &view);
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

                        s.fresh = Some(Row::Folder(folder.id.clone()));
                        s.start_rename(&Row::Folder(folder.id));
                        s.refresh();
                    }
                    Err(error) => s.fail(error),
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
                        s.start_rename(&Row::Document(document.id));
                        s.refresh();
                    }
                    Err(error) => s.fail(error),
                }

                true
            });
        });
    }

    // The field opens on the name, all of it taken, so the first keystroke replaces it.
    pub fn start_rename(&mut self, row: &Row) {
        if self.renaming.as_ref() == Some(row) {
            return;
        }

        let name = self.name_of(row).unwrap_or_default();

        self.rename = TextEdit::new(&name);
        self.rename.anchor = 0;
        self.rename.focus = name.len();
        self.rename.focused = true;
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
            Row::Document(id) => {
                if self.open.as_ref() == Some(&id) {
                    self.open = None;
                }

                self.delete_document(id);
            }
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

        let Some(base) = self.base.clone() else {
            return;
        };
        let fresh = self.fresh.take().filter(|fresh| *fresh == row);
        let screen = self.handle();
        let typed = name.clone();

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
                        if matches!(fresh, Some(Row::Document(_))) {
                            s.head(&name);
                        }

                        s.refresh();
                    }
                    Err(error) => s.fail(error),
                }

                true
            });
        });
    }

    // A document made in this window opens with its own name as a heading.
    pub fn head(&mut self, name: &str) {
        let Some(replica) = self.replica.clone() else {
            return;
        };

        if !replica.text().is_empty() {
            return;
        }

        let heading = format!("# {name}\n\n");

        replica.set_text(&heading);
        self.body = TextEdit::new(&heading);
        self.synced = heading;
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
                    self.edit = None;
                }

                self.delete_connector(id.clone());
            }
            Act::Row(Row::Folder(id)) => {
                let gone = self.open.clone().is_some_and(|document| {
                    self.documents_in(id).contains(&Row::Document(document))
                });

                if gone {
                    self.open = None;
                }

                self.delete_folder(id.clone());
            }
            Act::Row(Row::Document(id)) => {
                if self.open.as_ref() == Some(id) {
                    self.open = None;
                }

                self.delete_document(id.clone());
            }
        }
    }

    pub fn delete_folder(&mut self, id: FolderId) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();

        sync::runtime().spawn(async move {
            let removed = sync::ask(async move { http::folders::delete(&base, &id).await }).await;

            screen.update_if(|s, _| {
                match removed {
                    Ok(()) => s.refresh(),
                    Err(error) => s.fail(error),
                }

                true
            });
        });
    }

    pub fn delete_document(&mut self, id: DocumentId) {
        let Some(base) = self.base.clone() else {
            return;
        };

        self.tabs.retain(|one| one != &id);

        if self.open.as_ref() == Some(&id) {
            self.open = self.tabs.last().cloned();
            self.connect();
        }

        let screen = self.handle();

        sync::runtime().spawn(async move {
            let removed = sync::ask(async move { http::documents::delete(&base, &id).await }).await;

            screen.update_if(|s, _| {
                match removed {
                    Ok(()) => s.refresh(),
                    Err(error) => s.fail(error),
                }

                true
            });
        });
    }

    // Ports change when the server restarts, so the sync task owns the retry loop.
    pub fn connect(&mut self) {
        if let Some(previous) = self.session.take() {
            previous.abort();
        }

        let Some(document) = self.open.clone() else {
            self.replica = None;
            self.body = TextEdit::default();
            self.synced = String::new();
            self.chat.clear();
            self.live = Live::Idle;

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
            self.waker.clone(),
        );
        let replica = session.replica();

        self.synced = replica.text();
        self.body = TextEdit::new(&self.synced);
        self.chat = replica.chat();
        self.live = replica.live();
        self.replica = Some(Arc::clone(&replica));
        self.session = Some(sync::runtime().spawn(async move {
            let _ = session.run().await;
        }));
    }

    /// Takes what the room holds now, and says how the socket stands. The room writes into its
    /// replica from another thread, so the window reads it here, once a frame.
    pub fn take_room(&mut self, replica: &Replica) -> bool {
        let live = replica.live();
        let changed = live != self.live;

        self.live = live;

        changed | self.caught_up(replica)
    }

    /// Takes what the room holds now, leaving the caret where the person had it.
    fn caught_up(&mut self, replica: &Replica) -> bool {
        let next = replica.text();
        let mut changed = false;

        if next != self.synced {
            let held = self.body.focus;
            self.body.replace_text(&next);
            self.body.set_caret(held.min(next.len()));
            self.synced = next;
            changed = true;
        }

        let chat = replica.chat();

        if chat != self.chat {
            self.chat = chat;
            changed = true;
        }

        changed
    }

    /// Tells the room what the pane holds, as one small change.
    pub fn pushed(&mut self) -> bool {
        let Some(replica) = self.replica.clone() else {
            return false;
        };

        if self.body.text == self.synced {
            return false;
        }

        replica.set_text(&self.body.text);
        self.synced = self.body.text.clone();

        true
    }
}

// The server names a refusal, and the words for it live in `crate::text`.
fn refusal(code: &str) -> Message {
    match code {
        "folder_cycle" => Message::FolderCycle,
        "no_such_agent" => Message::NoAgent,
        "unknown_provider" => Message::Failed,
        "agent_busy" => Message::AgentBusy,
        "agent_not_set_up" => Message::AgentNotSetUp,
        "no_such_document" => Message::NoDocument,
        "no_such_folder" => Message::NoFolder,
        "no_such_connector" => Message::NoConnector,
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
