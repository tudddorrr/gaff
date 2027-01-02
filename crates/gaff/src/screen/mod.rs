use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rune::{AppHandle, Latest, TextEdit, Waker};
use rune_kit::ComboboxState;
use tokio::task::JoinHandle;

use crate::discovery;
use crate::http::connector::{Check, Field as Box, Service, Source};
use crate::http::{self, Agent, Connector, Document, Folder, Model, Person, Provider};
use crate::ids::{AgentId, ConnectorId, DocumentId, FolderId, UserId};
use crate::startup::Start;
use crate::state;
use crate::sync::{self, ChatEntry, Claim, Live, Peer, Replica, StoredBlock, Sync};
use crate::text::{self, Message};
use crate::tree::Row;
use crate::ui::markdown::{self, Block};

mod agents;
mod code;
mod connectors;
mod editing;
mod editor;
mod find;
mod linking;
mod lists;
mod live_agent;
mod notice;
mod overlays;
mod paste;
mod photo_actions;
mod photos;
mod room;
mod search;
mod slash;
mod sync_status;
pub(crate) mod tables;
mod tree;

#[cfg(test)]
mod tests;

pub use editing::{Edit, Filled, Form, Mark};
pub use find::FindMatch;
pub use live_agent::{AgentBarView, AgentMark, AgentStep, Chosen, LiveBlock};
pub use overlays::{Act, Confirm, Field, Notice, Page, Where};
pub use photos::{
    PHOTO_CAPTION_KEY, PHOTO_EMPTY_PREFIX, PHOTO_LINK_KEY, PendingUpload, PhotoCaption, PhotoLink,
    PhotoResize, PhotoSlot, PhotoView,
};
pub use search::DocumentHit;
pub(crate) use search::match_range;
pub use sync_status::Status;
use sync_status::progress_message;
pub use tables::TableEdit;

// How deep a list item can sit. Deeper levels stop at the cap, so one document cannot grow an
// endless indent.
pub const MAX_LIST_DEPTH: u8 = 8;

use find::FindBack;

/// A link the pointer rests on, with the rectangle of its words.
#[derive(Clone)]
pub struct HoveredLink {
    pub block: String,
    pub url: String,
    pub raw: std::ops::Range<usize>,
    pub rect: [f32; 4],
}

/// The words a link carries in the prompt, and the words it keeps when the field is left empty.
pub struct LinkWords {
    pub text: TextEdit,
    // Empty when the pieces keep their own words, as a selection of several links does.
    pub hint: Option<String>,
}

/// The link a selection waits for: the words it will wrap, and the address typed for it.
pub struct Linking {
    pub url: TextEdit,
    pub words: Option<LinkWords>,
    pub pieces: Vec<Chosen>,
    // The link's left edge, top and bottom in window points.
    pub anchor: Option<(f32, f32, f32)>,
    // The block the keyboard came from and the selection it left.
    back: Option<(String, usize, usize)>,
    // The document row the picker highlights, the query it was counted against, and a target
    // that stays in the list while its title is edited.
    pub pick: usize,
    seen: String,
    pin: Option<DocumentId>,
}

/// The slash a person typed to open the block menu, and the block its menu has under the pointer.
pub struct Slash {
    // The block the slash was typed in, and where in it the slash stands.
    pub block: String,
    pub at: usize,
    pub pick: usize,
    // The query the pick was counted against, so narrowing starts again at the top.
    query: String,
}

/// The code language picker a code block opened, and the query it filters by.
pub struct CodeLanguagePick {
    pub block: String,
    pub query: TextEdit,
    pub pick: usize,
    // The query the pick was counted against, so narrowing starts again at the top.
    pub seen: String,
}

use sync_status::{DocumentSnapshot, DocumentStep, refusal, status};

/// What one load of the tree answered, so a newer answer replaces a slower older one.
pub struct Loaded {
    pub folders: Vec<Folder>,
    pub documents: Vec<Document>,
    pub people: Vec<Person>,
    pub failed: Option<http::Error>,
}

/// The request a failure came from, so Retry repeats that request.
#[derive(Clone, Debug, PartialEq)]
pub enum Retry {
    Refresh,
    NewFolder(Option<FolderId>),
    NewDocument(Option<FolderId>),
    Rename(Row, String),
    DeleteFolder(FolderId),
    DeleteDocument(DocumentId),
    TitleRename(DocumentId, String),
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
    // The last tab a person closed, so the window can put it back for the session.
    last_closed: Option<DocumentId>,
    // The document as blocks; an empty block is a blank block the room keeps too.
    pub blocks: Vec<LiveBlock>,
    // The block the caret stands in, and the block a split or a menu asked the keyboard for.
    pub focused_block: Option<String>,
    pub pending_focus: Option<String>,
    // The table cell the keyboard stands in, while the focused block is a table.
    pub table_edit: Option<TableEdit>,
    // The blocks' stretches a selection across blocks covers.
    pub chosen: Vec<Chosen>,
    // The photo blocks' fetched pictures, keyed by address, and the boxes and uploads around them.
    pub photos: HashMap<String, PhotoSlot>,
    photo_cache: rune::ImageCache,
    pub photo_link: Option<PhotoLink>,
    pub photo_caption: Option<PhotoCaption>,
    pub photo_empty: HashMap<String, TextEdit>,
    pub photo_focus: Option<String>,
    pub photo_scratch: TextEdit,
    pub selected_photo: Option<String>,
    pub photo_motion: bool,
    pub photo_prev: HashMap<String, String>,
    pub photo_scroll: Option<String>,
    pub(super) photo_scroll_offset: f32,
    pub(super) photo_scroll_armed: bool,
    photo_urls: HashMap<String, String>,
    pub photo_drop: Option<usize>,
    pub photo_resize: Option<PhotoResize>,
    pub pending_uploads: Vec<PendingUpload>,
    // The link prompt, while a selection waits for its address.
    pub linking: Option<Linking>,
    // The link the pointer rests on and the address popover it opens.
    pub link_hover: Option<HoveredLink>,
    link_press: Option<[f32; 4]>,
    link_over: bool,
    link_pop_over: bool,
    link_pop_close: Option<f64>,
    // Whether the block row or block list is hovered, so the list shows with a short hold.
    pub trigger_hover: bool,
    pub list_hover: bool,
    block_list_close: Option<f64>,
    // Whether the next cleared selection is the one the link prompt's focus caused.
    link_hold: bool,
    // The document's own name, in the field at the head of the pane.
    pub title: TextEdit,
    // The name the title field was last set from, so outside renames reach it.
    title_name: String,
    // The name a rename request already sent, so one save sends one request.
    title_sent: Option<String>,
    // The blocks the room has already been told, so a keystroke sends only its own change.
    pub synced: Vec<StoredBlock>,
    // Whether the first room state has been read, so a fresh blank block never reaches it early.
    room_loaded: bool,
    // Every settled change with the blocks, selection and caret either side.
    history_undo: Vec<DocumentStep>,
    history_redo: Vec<DocumentStep>,
    history_tracked: Option<DocumentSnapshot>,
    // The block a typed replacement landed in and whether its first character closed a word.
    pending_typing: Option<(String, bool)>,
    // The live selection's marks and copy text, kept for undo across blocks.
    pub(crate) selection_marks: Vec<rune::TextMark>,
    pub(crate) selection_text: String,
    // Keeps one selection clear from dropping a selection a list shift painted back itself.
    pub(crate) selection_hold: bool,
    pub(crate) restored_marks: Vec<rune::TextMark>,
    pub(crate) restored_text: String,
    // Whether the title's own heading was taken off the top of this document's blocks.
    stripped: bool,
    next_block: u64,
    pub chat: Vec<ChatEntry>,
    pub draft: TextEdit,
    // The words a person is looking a document up by, and where the palette stands.
    pub search: TextEdit,
    pub searching: bool,
    pub search_at: usize,
    // The in-document find bar, its query, replacement and matches, and the match in force.
    pub find_open: bool,
    pub find_query: TextEdit,
    pub find_replacement: TextEdit,
    pub find_replace_open: bool,
    pub find_matches: Vec<FindMatch>,
    pub find_at: usize,
    pub focus_find: bool,
    pub focus_find_replace: bool,
    find_seen: String,
    find_digest: u64,
    find_need_scroll: bool,
    find_back: Option<FindBack>,
    pub search_matches: Vec<http::Match>,
    pub search_load: Latest<Option<Vec<http::Match>>>,
    pending_match: Option<search::PendingMatch>,
    pub pending_scroll: Option<String>,
    pub match_space: bool,
    // The chat stands on the right until a person puts it away.
    pub chat_open: bool,
    pub people: Vec<Person>,
    // The settings screen holds the window while it is up.
    pub settings: bool,
    pub page: Page,
    // One row per agent the device holds, in server order; the first one a run uses.
    pub agents: Vec<Agent>,
    // The subscriptions an agent may be added under, so the page keeps no list of its own.
    pub providers: Vec<Provider>,
    // The catalog the form offers, read when the form opens.
    pub models: Vec<Model>,
    // Whether the last read of the catalog failed, so the form can say why it stands empty.
    pub models_unread: bool,
    // The form standing over the page, while one is open.
    pub form: Option<Form>,
    form_gen: u64,
    // One row per connector the device holds, in the order the server lists them.
    pub connectors: Vec<Connector>,
    // The services the server names, so the page draws a group and a dialog per one it is handed.
    pub services: Vec<Service>,
    // The menu Add connector opens, and the dialog that follows a choice in it.
    pub adding: bool,
    pub edit: Option<Edit>,
    edit_gen: u64,
    // Stops the sign-in wait when the dialog closes.
    edit_stop: Arc<AtomicBool>,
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
    pub scroll_row: Option<Row>,
    // How the socket to the room stands, so the pane can word it.
    pub live: Live,
    // The other people and agents in the room, and where each one's caret stands.
    pub peers: Vec<Peer>,
    // When the claim a run holds on the open document expires, in epoch milliseconds.
    pub run_until: Option<u64>,
    // The step the panel shows now, the ones waiting behind it, and when it took its place.
    pub status_shown: Option<AgentStep>,
    pub status_queue: VecDeque<AgentStep>,
    pub status_since: f64,
    // The step leaving the bar and how far the roll from it to the shown step has come.
    pub status_prev: Option<Message>,
    pub status_roll: f32,
    status_anim_started: f64,
    // How many dots the status shows right now, cycling none to three.
    pub status_dots: usize,
    // The region the wash marks now, held a moment after its step ends so the wash fades out.
    pub agent_mark: Option<AgentMark>,
    // The floating bar at the document foot and its slide into place.
    pub agent_bar_view: Option<AgentBarView>,
    // The block ranges agent runs claim while they edit.
    pub claims: Vec<Claim>,
    // The line this window last told the room its caret stood on.
    announced: Option<usize>,
    // How much room each side panel holds. A drag sets it, and the view reads it.
    pub sidebar: f32,
    pub chat_width: f32,
    // Where a panel drag began, so the pointer's travel counts from one place.
    pub grip_from: Option<f32>,
    // A closed folder a carried row rests on, and the moment it opens.
    pub dwell: Option<crate::drag::Dwell>,
    // The block list the selection menu opened, and whether a press dismissed it.
    pub menu_blocks: bool,
    pub menu_closed: bool,
    // Where the selection menu was first placed, held across a mark or link prompt.
    menu_spot: Cell<Option<(f32, f32)>>,
    // Whether the selection has settled long enough for its menu to stand.
    pub menu_ready: bool,
    menu_after: f64,
    menu_dragging: bool,
    menu_restart: bool,
    // The slash the person typed and the block its menu has under the pointer, while one stands.
    pub slash: Option<Slash>,
    // The code language picker a code block opened, while it stands.
    pub code_language: Option<CodeLanguagePick>,
    // The code block whose title field is open, and the field's own text.
    pub code_title_block: Option<String>,
    pub code_title: TextEdit,
    // The selection the menu last saw, so a new one opens the menu again.
    menu_seen: (String, usize, usize, String),
    // Whether a document just made waits for its title to take the keyboard.
    pub focus_title: bool,
    // Whether a document just opened waits for the keyboard to leave every field.
    pub open_unfocused: bool,
    handle: AppHandle<Screen>,
    waker: Waker,
    pub load: Latest<Loaded>,
    pub agent_load: Latest<Option<http::agent::Listed>>,
    pub model_load: Latest<Option<Vec<Model>>>,
    pub connector_load: Latest<Option<(Vec<Connector>, Vec<Service>)>>,
}

impl Screen {
    /// Notes the box of the link a plain pointer press opened, so that press leaves the caret alone.
    pub fn mark_link_press(&mut self, rect: Option<[f32; 4]>) {
        self.link_press = rect;
    }

    /// Takes the box of the link a plain pointer press opened.
    pub fn take_link_press(&mut self) -> Option<[f32; 4]> {
        self.link_press.take()
    }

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
            last_closed: None,
            blocks: vec![LiveBlock {
                id: "b0".to_string(),
                kind: Block::Text,
                raw_kind: None,
                depth: 0,
                code_language: None,
                title: None,
                edit: TextEdit::default(),
                region: None,
                owner: None,
                alt: None,
                width: None,
            }],
            focused_block: Some("b0".to_string()),
            pending_focus: None,
            table_edit: None,
            chosen: Vec::new(),
            photos: HashMap::new(),
            photo_cache: rune::ImageCache::new(waker.clone()),
            photo_link: None,
            photo_caption: None,
            photo_empty: HashMap::new(),
            photo_focus: None,
            photo_scratch: TextEdit::default(),
            selected_photo: None,
            photo_motion: false,
            photo_prev: HashMap::new(),
            photo_scroll: None,
            photo_scroll_offset: 0.0,
            photo_scroll_armed: false,
            photo_urls: HashMap::new(),
            photo_drop: None,
            photo_resize: None,
            pending_uploads: Vec::new(),
            linking: None,
            link_hover: None,
            link_press: None,
            link_over: false,
            link_pop_over: false,
            link_pop_close: None,
            link_hold: false,
            trigger_hover: false,
            list_hover: false,
            block_list_close: None,
            title: TextEdit::default(),
            title_name: String::new(),
            title_sent: None,
            synced: Vec::new(),
            room_loaded: false,
            history_undo: Vec::new(),
            history_redo: Vec::new(),
            history_tracked: None,
            pending_typing: None,
            selection_marks: Vec::new(),
            selection_text: String::new(),
            selection_hold: false,
            restored_marks: Vec::new(),
            restored_text: String::new(),
            stripped: false,
            next_block: 0,
            chat: Vec::new(),
            draft: TextEdit::default(),
            search: TextEdit::default(),
            searching: false,
            search_at: 0,
            find_open: false,
            find_query: TextEdit::default(),
            find_replacement: TextEdit::default(),
            find_replace_open: false,
            find_matches: Vec::new(),
            find_at: 0,
            focus_find: false,
            focus_find_replace: false,
            find_seen: String::new(),
            find_digest: 0,
            find_need_scroll: false,
            find_back: None,
            search_matches: Vec::new(),
            search_load: Latest::new(waker.clone()).debounce(search::SEARCH_WAIT),
            pending_match: None,
            pending_scroll: None,
            match_space: false,
            chat_open: true,
            people: Vec::new(),
            settings: false,
            page: Page::default(),
            agents: Vec::new(),
            providers: Vec::new(),
            models: Vec::new(),
            models_unread: false,
            form: None,
            form_gen: 0,
            connectors: Vec::new(),
            services: Vec::new(),
            adding: false,
            edit: None,
            edit_gen: 0,
            edit_stop: Arc::new(AtomicBool::new(false)),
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
            scroll_row: None,
            live: Live::Idle,
            peers: Vec::new(),
            run_until: None,
            status_shown: None,
            status_queue: VecDeque::new(),
            status_since: 0.0,
            status_prev: None,
            status_roll: 1.0,
            status_anim_started: 0.0,
            status_dots: 3,
            agent_mark: None,
            agent_bar_view: None,
            claims: Vec::new(),
            announced: None,
            sidebar: crate::theme::SIDEBAR,
            chat_width: crate::theme::CHAT,
            grip_from: None,
            dwell: None,
            menu_blocks: false,
            menu_closed: false,
            menu_spot: Cell::new(None),
            menu_ready: false,
            menu_after: 0.0,
            menu_dragging: false,
            menu_restart: false,
            slash: None,
            code_language: None,
            code_title_block: None,
            code_title: TextEdit::default(),
            menu_seen: (String::new(), 0, 0, String::new()),
            focus_title: false,
            open_unfocused: false,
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

    /// Records a failure and the surface it happened on, with no request to repeat.
    pub fn fail_at(&mut self, at: Where, error: http::Error) {
        self.fail_notice(at, error, None);
    }

    pub(super) fn fail_request(&mut self, retry: Retry, error: http::Error) {
        self.fail_notice(Where::Tree, error, Some(retry));
    }

    fn fail_notice(&mut self, at: Where, error: http::Error, retry: Option<Retry>) {
        let key = match error {
            http::Error::Offline => Message::Failed,
            http::Error::Refused(code) => refusal(&code),
            http::Error::Decode => Message::Failed,
        };

        self.notice = Some(Notice::failure(at, text::text(key).into_owned(), retry));
    }

    /// The tree's own failure: a row that could not be made, named, moved or removed.
    pub fn fail(&mut self, error: http::Error) {
        self.fail_request(Retry::Refresh, error);
    }

    pub(super) fn dismiss_notice(&mut self, retry: &Retry) {
        if self
            .notice
            .as_ref()
            .and_then(|notice| notice.retry.as_ref())
            == Some(retry)
        {
            self.notice = None;
        }
    }

    pub fn retry_notice(&mut self) {
        let Some(retry) = self.notice.take().and_then(|notice| notice.retry) else {
            return;
        };

        match retry {
            Retry::Refresh => self.refresh(),
            Retry::NewFolder(parent) => self.new_folder(parent),
            Retry::NewDocument(folder) => self.new_document(folder),
            Retry::Rename(row, name) => self.send_rename(row, name, true),
            Retry::DeleteFolder(id) => self.delete_folder(id),
            Retry::DeleteDocument(id) => self.delete_document(id),
            Retry::TitleRename(id, name) => {
                if self.open.as_ref() == Some(&id) {
                    self.send_title_rename(id, name);
                }
            }
        }
    }

    /// Asks for the tree again; a newer ask replaces a slower older one.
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
                Some(error) => self.fail_request(Retry::Refresh, error),
                None => {
                    self.folders = loaded.folders;
                    self.documents = loaded.documents;
                    self.people = loaded.people;
                    self.dismiss_notice(&Retry::Refresh);
                    self.follow_title();
                    // A document the server no longer holds takes its tab with it.
                    self.forget_gone();
                    self.reopen();
                }
            }

            changed = true;
        }

        if let Some(found) = self.search_load.take() {
            self.search_matches = found.unwrap_or_default();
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
        self.reveal_open();
        // The open document saved the view before the restored folders and row went back in.
        self.remember_view();
    }

    // A row or a folder the server no longer holds is dropped, so a stale file never hides the tree.
    pub(super) fn restore(&mut self, saved: &state::View) {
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

    pub fn remember_view(&self) {
        let view = state::View {
            document: self.open.clone(),
            expanded: self.expanded.clone(),
            selected: self.selected.clone(),
        };

        state::save(&self.start.data_dir, &view);
    }

    /// Tells the room which block the caret stands in, so the other windows can draw it.
    pub fn announce(&mut self) {
        let Some(replica) = self.replica.clone() else {
            return;
        };
        let Some(index) = self
            .focused_block
            .as_ref()
            .and_then(|id| self.blocks.iter().position(|block| &block.id == id))
        else {
            return;
        };

        if self.announced == Some(index) {
            return;
        }

        let name = self
            .user
            .as_ref()
            .and_then(|user| self.person_name(user))
            .unwrap_or_default();

        self.announced = Some(index);
        replica.announce(&name, index);
    }

    /// Keeps the caret inside the text its block holds.
    pub fn settle_caret(&mut self) {
        if let Some(block) = self.focused_mut() {
            let len = block.edit.text.len();

            if block.edit.focus > len {
                block.edit.set_caret(len);
            }
        }
    }
}
