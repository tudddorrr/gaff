use std::cell::Cell;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rune::{AppHandle, Latest, TextEdit, Waker};
use rune_kit::ComboboxState;
use tokio::task::JoinHandle;

use crate::discovery;
use crate::http::connector::{Check, Field as Box, Service, Source, Step};
use crate::http::{self, Agent, Connector, Document, Folder, Model, Person, Provider};
use crate::ids::{AgentId, ConnectorId, DocumentId, FolderId, UserId};
use crate::startup::Start;
use crate::state;
use crate::sync::{self, ChatEntry, Claim, Live, Peer, Place, Replica, StoredBlock, Sync};
use crate::text::{self, Message};
use crate::tree::Row;
use crate::ui::markdown::{self, Block};

/// A mark the selection menu puts on a selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    Link,
    Clear,
}

impl Mark {
    // Every mark, in the order the menu draws them.
    pub const ALL: [Mark; 7] = [
        Mark::Bold,
        Mark::Italic,
        Mark::Underline,
        Mark::Code,
        Mark::Link,
        Mark::Strike,
        Mark::Clear,
    ];

    /// The markdown that opens and closes around the words, for the marks that wrap.
    pub fn wrap(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Mark::Bold => ("**", "**"),
            Mark::Italic => ("*", "*"),
            Mark::Underline => ("<u>", "</u>"),
            Mark::Strike => ("~~", "~~"),
            Mark::Code => ("`", "`"),
            Mark::Link | Mark::Clear => return None,
        })
    }

    /// The chord that puts the mark on, when it has one.
    pub fn spec(self) -> Option<&'static str> {
        match self {
            Mark::Bold => Some("mod+b"),
            Mark::Italic => Some("mod+i"),
            Mark::Underline => Some("mod+u"),
            Mark::Strike => Some("mod+shift+s"),
            Mark::Code => Some("mod+e"),
            Mark::Link | Mark::Clear => None,
        }
    }

    pub fn chord(self) -> Option<rune::Chord> {
        Some(
            self.spec()?
                .parse()
                .expect("a chord this app writes parses"),
        )
    }
}

/// A link the pointer rests on, with the rectangle of its words, so a small popover can name
/// its address and offer to edit it.
#[derive(Clone)]
pub struct HoveredLink {
    pub block: String,
    pub url: String,
    pub raw: std::ops::Range<usize>,
    pub rect: [f32; 4],
}

/// The link a selection waits for: the words it will wrap, and the address typed for it.
pub struct Linking {
    pub url: TextEdit,
    pub pieces: Vec<Chosen>,
    // Where the link mark stood when it was pressed, in window points, so the address box stands
    // under it.
    pub anchor: Option<(f32, f32)>,
    // The words of the link a hover card opened the prompt from, so the prompt takes the card's
    // place.
    pub from_hover: Option<[f32; 4]>,
    // The block the keyboard came from, with the selection it left, when the menu opened the
    // prompt from a field selection rather than from a selection across blocks.
    back: Option<(String, usize, usize)>,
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

/// The floating agent bar, with its slide progress from 0 below the window foot to 1 in place.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentBarView {
    name: String,
    step: Message,
    progress: f32,
    from: f32,
    target: f32,
    started: f64,
}

fn ease_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

// Slides the bar in while an agent is present, and out again once it leaves.
fn tick_bar(bar: &mut Option<AgentBarView>, live: Option<(String, Message)>, seconds: f64) -> bool {
    let mut changed = false;

    match live {
        Some((name, step)) => match bar.as_mut() {
            None => {
                *bar = Some(AgentBarView {
                    name,
                    step,
                    progress: 0.0,
                    from: 0.0,
                    target: 1.0,
                    started: seconds,
                });
                changed = true;
            }
            Some(view) => {
                if view.target < 1.0 {
                    view.from = view.progress;
                    view.started = seconds;
                    view.target = 1.0;
                    changed = true;
                }

                if view.name != name || view.step != step {
                    view.name = name;
                    view.step = step;
                    changed = true;
                }
            }
        },
        None => {
            if let Some(view) = bar.as_mut()
                && view.target > 0.0
            {
                view.from = view.progress;
                view.started = seconds;
                view.target = 0.0;
                changed = true;
            }
        }
    }

    if let Some(view) = bar.as_mut() {
        let t = ((seconds - view.started) / BAR_SLIDE).clamp(0.0, 1.0);
        let progress = (view.from + (view.target - view.from) * ease_out(t) as f32).clamp(0.0, 1.0);

        if (progress - view.progress).abs() > 0.0005 {
            view.progress = progress;
            changed = true;
        }

        if view.target <= 0.0 && (t >= 1.0 || view.progress <= 0.0005) {
            *bar = None;
            changed = true;
        }
    }

    changed
}

/// The region a write step marks, kept after the step ends to hold and then fade away.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentMark {
    line: usize,
    region: Option<String>,
    hold_until: Option<f64>,
    fade_from: Option<f64>,
    opacity: f32,
}

// Moves the mark with the active write step, or holds it half a second and fades it over
// the fade time before clearing it.
fn tick_mark(
    mark: &mut Option<AgentMark>,
    active: Option<(usize, Option<String>)>,
    seconds: f64,
) -> bool {
    if let Some((line, region)) = active {
        let same = mark.as_ref().is_some_and(|held| {
            held.line == line
                && held.region == region
                && held.hold_until.is_none()
                && held.fade_from.is_none()
                && held.opacity == 1.0
        });

        if same {
            return false;
        }

        *mark = Some(AgentMark {
            line,
            region,
            hold_until: None,
            fade_from: None,
            opacity: 1.0,
        });

        return true;
    }

    let Some(held) = mark.as_mut() else {
        return false;
    };

    if let Some(from) = held.fade_from {
        let left = 1.0 - ((seconds - from) / MARK_FADE).clamp(0.0, 1.0);
        let opacity = left as f32;

        if opacity <= 0.0 || seconds >= from + MARK_FADE {
            *mark = None;

            return true;
        }

        if (opacity - held.opacity).abs() > 0.001 {
            held.opacity = opacity;

            return true;
        }

        return false;
    }

    match held.hold_until {
        None => {
            held.hold_until = Some(seconds + MARK_LINGER);
            false
        }
        Some(until) if seconds < until => false,
        Some(_) => {
            held.hold_until = None;
            held.fade_from = Some(seconds);
            held.opacity = 1.0;
            true
        }
    }
}

/// One block as the pane edits it: its kind, an id that survives edits, and its own text field.
/// A kind this build does not draw keeps its room name in `raw_kind`, so pushing it back does
/// not turn it into text.
#[derive(Clone)]
pub struct LiveBlock {
    pub id: String,
    pub kind: Block,
    pub raw_kind: Option<String>,
    pub edit: TextEdit,
    pub region: Option<String>,
    pub owner: Option<String>,
    pub alt: Option<String>,
}

impl LiveBlock {
    fn from_stored(stored: &StoredBlock) -> LiveBlock {
        let kind = Block::from_name(&stored.kind).unwrap_or(Block::Text);

        LiveBlock {
            id: stored.id.clone(),
            kind,
            raw_kind: match Block::from_name(&stored.kind) {
                Some(_) => None,
                None => Some(stored.kind.clone()),
            },
            edit: match Block::from_name(&stored.kind) {
                Some(Block::Heading(_)) if stored.text.is_empty() => TextEdit::new(" "),
                _ => TextEdit::new(&stored.text),
            },
            region: stored.region.clone(),
            owner: stored.owner.clone(),
            alt: stored.alt.clone(),
        }
    }

    fn stored(&self) -> StoredBlock {
        StoredBlock {
            id: self.id.clone(),
            kind: self
                .raw_kind
                .clone()
                .unwrap_or_else(|| self.kind.name().to_string()),
            text: self.edit.text.clone(),
            region: self.region.clone(),
            owner: self.owner.clone(),
            alt: self.alt.clone(),
        }
    }
}

/// One block's stretch of its own text that a selection across blocks covers, in the block's
/// bytes. A selection made in the read text is kept this way, so the menus can shape and mark
/// every block it touches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub block: String,
    pub from: usize,
    pub to: usize,
}

/// One document as it stood before or after an operation across blocks, so undo can put back
/// every block the operation took.
#[derive(Clone)]
struct DocumentSnapshot {
    blocks: Vec<LiveBlock>,
    focus: Option<(String, usize)>,
    chosen: Vec<Chosen>,
    marks: Vec<rune::TextMark>,
    text: String,
}

struct DocumentStep {
    before: DocumentSnapshot,
    after: DocumentSnapshot,
    // The block a typing run lands in, and whether the run has closed at a word boundary.
    typing: Option<String>,
    closed: bool,
}

// A name the server stores and every member reads, so it is data and not copy.
const NEW_FOLDER: &str = "New folder";
const UNTITLED: &str = "Untitled";

// A selection menu waits this long after a selection settles, so extending a selection or typing
// does not flicker the menu in and out.
const MENU_DELAY: Duration = Duration::from_millis(220);

// How long the block list stays up after the pointer leaves it and its row, so a move between
// the two does not drop it in the gap.
const BLOCK_LIST_HOLD: Duration = Duration::from_millis(120);

// How long a hovered link's popover stays after the pointer leaves the link, so it can be reached.
const LINK_HOVER_HOLD: Duration = Duration::from_millis(140);
// How long one reported step stands in the panel before the next takes its place, so a step
// that lasts a blink still reads as a step.
const STATUS_HOLD: f64 = 0.65;
// How long the bar's step text rolls from the old step to the new one.
const STATUS_ROLL: f64 = 0.42;
// How long the wash holds after its step ends, then how long it fades over.
const MARK_LINGER: f64 = 0.5;
const MARK_FADE: f64 = 0.35;
// How long the agent bar takes to slide up from the window foot, or back down.
const BAR_SLIDE: f64 = 0.28;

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
    // The document as blocks, each with a field of its own. An empty block exists only here,
    // while the caret is in it: it never reaches the room.
    pub blocks: Vec<LiveBlock>,
    // The block the caret stands in, and the block a split or a menu asked the keyboard for.
    pub focused_block: Option<String>,
    pub pending_focus: Option<String>,
    // The blocks' stretches a selection across blocks covers. Empty while the selection is one
    // block's own.
    pub chosen: Vec<Chosen>,
    // The link prompt, while a selection waits for its address.
    pub linking: Option<Linking>,
    // The link the pointer rests on, and the little address popover it opens, which stays while
    // the pointer is on the link or on the popover itself.
    pub link_hover: Option<HoveredLink>,
    link_over: bool,
    link_pop_over: bool,
    link_pop_close: Option<f64>,
    // Whether the pointer rests on the block row or on the block list card, so the list shows
    // only while one of them is hovered, with a short hold so moving between them keeps it up.
    pub trigger_hover: bool,
    pub list_hover: bool,
    block_list_close: Option<f64>,
    // Whether the next cleared selection must be ignored because it is the one the link prompt's
    // focus took away, so the formatting menu stays on its snapshot after Cancel.
    link_hold: bool,
    // The document's own name, in the field at the head of the pane.
    pub title: TextEdit,
    // The name the title field was last set from, so a rename from the tree or another device
    // reaches it unless the person is typing.
    title_name: String,
    // The name a rename request already asked the server for, so one save sends one request and
    // a failed one waits for the person to name the document again.
    title_sent: Option<String>,
    // The blocks the room has already been told, so a keystroke sends only its own change.
    pub synced: Vec<StoredBlock>,
    // One document history: every settled change, with the blocks, selection and caret either
    // side, so Cmd+Z and Cmd+Shift+Z walk the whole session in one stack.
    history_undo: Vec<DocumentStep>,
    history_redo: Vec<DocumentStep>,
    history_tracked: Option<DocumentSnapshot>,
    // The block a typed replacement landed in and whether its first character closed a word.
    pending_typing: Option<(String, bool)>,
    // The live selection's marks and copy text, kept so undo can put the selection back when
    // it spans more than one block.
    pub(crate) selection_marks: Vec<rune::TextMark>,
    pub(crate) selection_text: String,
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
    // The other people and agents in the room, and where each one's caret stands.
    pub peers: Vec<Peer>,
    // When the claim a run holds on the open document expires, in epoch milliseconds.
    pub run_until: Option<u64>,
    // The step the panel shows now, the ones waiting behind it, and when this one took its
    // place. A step that flashes past in the room still stands its hold here.
    pub status_shown: Option<(String, Option<Place>, Option<usize>)>,
    pub status_queue: VecDeque<(String, Option<Place>, Option<usize>)>,
    pub status_since: f64,
    // The step leaving the bar and how far the roll from it to the shown step has come.
    pub status_prev: Option<Message>,
    pub status_roll: f32,
    status_anim_started: f64,
    // How many dots the thinking step shows right now, cycling one to three.
    pub thinking_dots: usize,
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
    // The document the pane took the keyboard for, so a new one takes it once.
    pub focused_on: Option<DocumentId>,
    // The block list the selection menu opened, and whether a press put the menu away until the
    // selection changes again.
    pub menu_blocks: bool,
    pub menu_closed: bool,
    // Where the selection menu was first placed for the current selection. A mark makes the
    // words wider, and the menu stays where it stood until the selection changes. The spot also
    // keeps the menu drawn while the link prompt holds the keyboard and the selection has gone.
    menu_spot: Cell<Option<(f32, f32)>>,
    // Whether the selection has settled long enough for its menu to stand, when it may stand,
    // and whether a drag is still making the selection or just let go of it.
    pub menu_ready: bool,
    menu_after: f64,
    menu_dragging: bool,
    menu_restart: bool,
    // The slash the person typed and the block its menu has under the pointer, while one stands.
    pub slash: Option<Slash>,
    // The selection the menu last saw, so a new one opens the menu again.
    menu_seen: (String, usize, usize, String),
    // Whether a document just made waits for its title to take the keyboard.
    pub focus_title: bool,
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
            blocks: vec![LiveBlock {
                id: "b0".to_string(),
                kind: Block::Text,
                raw_kind: None,
                edit: TextEdit::default(),
                region: None,
                owner: None,
                alt: None,
            }],
            focused_block: Some("b0".to_string()),
            pending_focus: None,
            chosen: Vec::new(),
            linking: None,
            link_hover: None,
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
            history_undo: Vec::new(),
            history_redo: Vec::new(),
            history_tracked: None,
            pending_typing: None,
            selection_marks: Vec::new(),
            selection_text: String::new(),
            restored_marks: Vec::new(),
            restored_text: String::new(),
            stripped: false,
            next_block: 0,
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
            peers: Vec::new(),
            run_until: None,
            status_shown: None,
            status_queue: VecDeque::new(),
            status_since: 0.0,
            status_prev: None,
            status_roll: 1.0,
            status_anim_started: 0.0,
            thinking_dots: 3,
            agent_mark: None,
            agent_bar_view: None,
            claims: Vec::new(),
            announced: None,
            sidebar: crate::theme::SIDEBAR,
            chat_width: crate::theme::CHAT,
            grip_from: None,
            dwell: None,
            focused_on: None,
            menu_blocks: false,
            menu_closed: false,
            menu_spot: Cell::new(None),
            menu_ready: false,
            menu_after: 0.0,
            menu_dragging: false,
            menu_restart: false,
            slash: None,
            menu_seen: (String::new(), 0, 0, String::new()),
            focus_title: false,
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
                    self.follow_title();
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

    /// The agent working in the room and the step it is on, when a run stands in the room.
    /// An unknown step reads as thinking, since the run is there either way.
    pub fn agent_progress(&self) -> Option<(String, Message)> {
        let peer = self.agent_peer()?;

        Some((
            self.peer_name(peer),
            progress_message(peer.code(), peer.place.as_ref()),
        ))
    }

    /// The step the panel shows, held from the queue `tick_status` keeps. None before the
    /// first tick of a run.
    pub fn agent_status(&self) -> Option<Message> {
        self.status_shown
            .as_ref()
            .map(|(code, place, _)| progress_message(code, place.as_ref()))
    }

    /// Whether the wash marks this block. Every block of the region being written takes the
    /// mark, so the wash covers the whole region as it grows.
    pub fn agent_marks_block(&self, index: usize) -> bool {
        let Some(mark) = &self.agent_mark else {
            return false;
        };

        match &mark.region {
            Some(region) => self
                .blocks
                .get(index)
                .is_some_and(|block| block.region.as_deref() == Some(region.as_str())),
            None => index == mark.line,
        }
    }

    // The region the shown step marks, or none when the shown step changes no block.
    fn active_mark(&self) -> Option<(usize, Option<String>)> {
        let (code, line) = match &self.status_shown {
            Some((code, _, line)) => (code.as_str(), *line),
            None => {
                let peer = self.agent_peer()?;

                (peer.code(), peer.block)
            }
        };
        let line = match code {
            "insert_markdown" | "replace_region" | "delete_region" | "edit_block" => line?,
            _ => return None,
        };
        let region = self.blocks.get(line).and_then(|block| block.region.clone());

        Some((line, region))
    }

    /// How long to wait before the mark changes again, when it is holding or fading.
    pub fn mark_wake(&self, seconds: f64) -> Option<Duration> {
        let mark = self.agent_mark.as_ref()?;

        if mark.fade_from.is_some() {
            return Some(Duration::from_millis(16));
        }

        let until = mark.hold_until?;

        (until > seconds).then(|| Duration::from_secs_f64(until - seconds))
    }

    pub fn agent_mark_opacity(&self) -> f32 {
        self.agent_mark.as_ref().map_or(1.0, |mark| mark.opacity)
    }

    /// Whether a queued step still waits for its hold to end.
    pub fn status_pending(&self) -> bool {
        !self.status_queue.is_empty()
    }

    fn shown_message(&self) -> Option<Message> {
        self.status_shown
            .as_ref()
            .map(|(code, place, _)| progress_message(code, place.as_ref()))
    }

    pub fn status_roll_wake(&self) -> Option<Duration> {
        let rolling = self.status_prev.is_some() && self.status_roll < 1.0;

        rolling.then(|| Duration::from_millis(16))
    }

    /// Takes every step that arrived since the last tick into the panel's queue, and advances
    /// the shown step once its hold ends. Returns whether the shown step changed.
    pub fn tick_status(&mut self, seconds: f64) -> bool {
        // Every agent state that arrived since the last tick, in order. A step overwritten
        // before this tick still arrives here, so none is skipped.
        let before = self.shown_message();
        let arrived: Vec<Peer> = self
            .replica
            .as_ref()
            .map(|replica| replica.take_steps())
            .unwrap_or_default();

        if self.agent_peer().is_none() && arrived.is_empty() {
            let mut changed = false;

            if self.status_shown.is_some() || !self.status_queue.is_empty() {
                self.status_shown = None;
                self.status_queue.clear();
                self.status_prev = None;
                self.status_roll = 1.0;
                changed = true;
            }

            let active = self.active_mark();
            let live_bar = self.live_bar();

            changed |= tick_mark(&mut self.agent_mark, active, seconds);
            changed |= tick_bar(&mut self.agent_bar_view, live_bar, seconds);

            return changed;
        }

        let mut items: Vec<(String, Option<Place>, Option<usize>)> = arrived
            .iter()
            .map(|peer| match peer.progress.as_deref() {
                Some(code) if !code.is_empty() => {
                    (code.to_string(), peer.place.clone(), peer.block)
                }
                _ => ("thinking".to_string(), None, None),
            })
            .collect();

        if items.is_empty()
            && self.status_shown.is_none()
            && let Some(peer) = self.agent_peer()
        {
            items.push(match peer.progress.as_deref() {
                Some(code) if !code.is_empty() => {
                    (code.to_string(), peer.place.clone(), peer.block)
                }
                _ => ("thinking".to_string(), None, None),
            });
        }

        let mut changed = false;

        for next in items {
            match &self.status_shown {
                None => {
                    self.status_shown = Some(next);
                    self.status_since = seconds;
                    changed = true;
                }
                Some(shown) => {
                    if *shown != next && self.status_queue.back() != Some(&next) {
                        self.status_queue.push_back(next);
                    }
                }
            }
        }

        if self.status_shown.is_some()
            && seconds - self.status_since >= STATUS_HOLD
            && let Some(advance) = self.status_queue.pop_front()
        {
            self.status_shown = Some(advance);
            self.status_since = seconds;
            changed = true;
        }

        let after = self.shown_message();

        if after == Some(Message::AgentThinking) {
            let dots = ((seconds / 0.35).floor() as usize) % 4;

            if self.thinking_dots != dots {
                self.thinking_dots = dots;
                changed = true;
            }
        }

        if before != after {
            if after.is_some() && before.is_some() {
                self.status_prev = before;
                self.status_anim_started = seconds;
                self.status_roll = 0.0;
            } else {
                self.status_prev = None;
                self.status_roll = 1.0;
            }

            changed = true;
        } else if after.is_some() && self.status_prev.is_some() {
            let t = ((seconds - self.status_anim_started) / STATUS_ROLL).clamp(0.0, 1.0);
            let roll = ease_out(t) as f32;

            if (roll - self.status_roll).abs() > 0.0005 {
                self.status_roll = roll;
                changed = true;
            }

            if t >= 1.0 {
                self.status_prev = None;
                self.status_roll = 1.0;
                changed = true;
            }
        }

        let active = self.active_mark();
        changed |= tick_mark(&mut self.agent_mark, active, seconds);

        let live_bar = self.live_bar();
        changed |= tick_bar(&mut self.agent_bar_view, live_bar, seconds);

        changed
    }

    /// The agent name, step, and slide progress of the bottom bar. The bar stays through its
    /// slide down after the agent leaves, with the last step it held.
    pub fn agent_bar(&self) -> Option<(String, Message, f32)> {
        let view = self.agent_bar_view.as_ref()?;

        Some((
            view.name.clone(),
            self.display_step(&view.step),
            view.progress,
        ))
    }

    pub fn agent_status_prev(&self) -> Option<Message> {
        self.status_prev
            .as_ref()
            .map(|step| self.display_step(step))
    }

    fn display_step(&self, step: &Message) -> Message {
        match step {
            Message::AgentThinking => Message::AgentThinkingWith {
                dots: self.thinking_dots,
            },
            other => other.clone(),
        }
    }

    pub fn thinking_wake(&self, seconds: f64) -> Option<Duration> {
        (self.shown_message() == Some(Message::AgentThinking)).then(|| {
            let left = 0.35 - (seconds % 0.35);
            Duration::from_secs_f64(left.max(0.01))
        })
    }

    fn live_bar(&self) -> Option<(String, Message)> {
        let (name, live) = self.agent_progress()?;

        Some((name, self.agent_status().unwrap_or(live)))
    }

    /// How long to wait before the bar's slide advances again.
    pub fn bar_wake(&self) -> Option<Duration> {
        let view = self.agent_bar_view.as_ref()?;
        let moving = (view.progress - view.target).abs() > 0.0005
            || (view.target <= 0.0 && view.progress > 0.0);

        moving.then(|| Duration::from_millis(16))
    }

    /// Whether an agent run currently claims this block.
    pub fn block_locked(&self, index: usize) -> bool {
        let Some(block) = self.blocks.get(index) else {
            return false;
        };

        self.claims
            .iter()
            .any(|claim| claim.blocks.iter().any(|id| id == &block.id))
    }

    fn agent_peer(&self) -> Option<&Peer> {
        self.peers.iter().find(|peer| peer.agent)
    }

    fn peer_name(&self, peer: &Peer) -> String {
        match peer.name.trim() {
            "" => text::text(Message::Someone).into_owned(),
            name => name.to_string(),
        }
    }

    /// The subscription of the first agent, whose mark the bottom bar shows.
    pub fn agent_provider(&self) -> String {
        self.agents
            .first()
            .map(|agent| agent.provider.clone())
            .unwrap_or_default()
    }

    /// Whether a run holds this document, so a second ask waits instead of being refused.
    pub fn agent_busy(&self) -> bool {
        self.run_until.is_some_and(|until| until > now_ms())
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

        if draft.is_empty() || !self.agent_ready() || self.agent_busy() {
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
                        // The name a document is made with is a placeholder, so the first
                        // keystroke takes it, as a row's own name field does.
                        s.focus_title = true;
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
        // A row renamed here is no longer fresh, so Escape later leaves it where it is.
        self.fresh = None;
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
                    Ok(()) => s.refresh(),
                    Err(error) => s.fail(error),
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
            self.blocks.clear();
            self.history_undo.clear();
            self.history_redo.clear();
            self.history_tracked = None;
            self.pending_typing = None;
            self.selection_marks.clear();
            self.selection_text.clear();
            self.restored_marks.clear();
            self.restored_text.clear();
            self.focused_block = None;
            self.pending_focus = None;
            self.chosen.clear();
            self.synced = Vec::new();
            self.chat.clear();
            self.live = Live::Idle;
            self.peers.clear();
            self.run_until = None;
            self.status_shown = None;
            self.status_queue.clear();
            self.status_prev = None;
            self.status_roll = 1.0;
            self.agent_mark = None;
            self.agent_bar_view = None;
            self.claims.clear();
            self.announced = None;
            self.title = TextEdit::default();
            self.title_name.clear();
            self.title_sent = None;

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

        self.synced = replica.blocks();
        self.blocks = self.synced.iter().map(LiveBlock::from_stored).collect();
        self.history_undo.clear();
        self.history_redo.clear();
        self.history_tracked = None;
        self.pending_typing = None;
        self.selection_marks.clear();
        self.selection_text.clear();
        self.restored_marks.clear();
        self.restored_text.clear();

        if self.blocks.is_empty() {
            let fresh = self.fresh_block();

            self.blocks.push(fresh);
        }

        self.stripped = false;
        self.chosen.clear();
        self.linking = None;
        self.link_hover = None;
        self.link_over = false;
        self.link_pop_over = false;
        self.link_pop_close = None;
        self.link_hold = false;
        self.trigger_hover = false;
        self.list_hover = false;
        self.block_list_close = None;
        self.focused_block = self.blocks.first().map(|block| block.id.clone());
        self.pending_focus = self.focused_block.clone();
        self.chat = replica.chat();
        self.live = replica.live();
        self.peers = replica.peers();
        self.run_until = replica.run_until();
        self.claims = replica.claims();
        self.status_shown = None;
        self.status_queue.clear();
        self.status_prev = None;
        self.status_roll = 1.0;
        self.agent_mark = None;
        self.agent_bar_view = None;
        self.announced = None;
        self.title_name = self
            .open
            .clone()
            .and_then(|id| self.name_of(&Row::Document(id)))
            .unwrap_or_default();
        self.title_sent = None;
        self.title = TextEdit::new(&self.title_name);
        self.history_tracked = Some(self.document_snapshot());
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
        let stored = replica.blocks();
        let mut changed = false;

        if stored != self.synced {
            let focused = self.focused_block.clone();
            let focused_at = focused
                .as_ref()
                .and_then(|id| self.blocks.iter().position(|block| &block.id == id));
            let mut next_blocks: Vec<LiveBlock> = Vec::with_capacity(stored.len() + 1);

            for want in &stored {
                match self.blocks.iter().find(|block| block.id == want.id) {
                    Some(old) => {
                        let mut block = old.clone();

                        block.kind = Block::from_name(&want.kind).unwrap_or(Block::Text);
                        block.raw_kind = match Block::from_name(&want.kind) {
                            Some(_) => None,
                            None => Some(want.kind.clone()),
                        };
                        block.region = want.region.clone();
                        block.owner = want.owner.clone();
                        block.alt = want.alt.clone();

                        if block.edit.text != want.text {
                            let held = block.edit.focus;

                            block.edit.replace_text(want.text.clone());
                            block.edit.set_caret(held.min(want.text.len()));
                        }

                        next_blocks.push(block);
                    }
                    None => next_blocks.push(LiveBlock::from_stored(want)),
                }
            }

            // The block the caret stands in may hold no words yet, so the room has never held it.
            // It stays, at the place it stood. The placeholder a fresh connection starts with is
            // no such block: the room's blocks take its place.
            if !self.synced.is_empty()
                && let Some(id) = &focused
                && !stored.iter().any(|block| &block.id == id)
                && let Some(old) = self.blocks.iter().find(|block| &block.id == id).cloned()
                && old.edit.text.trim().is_empty()
            {
                let at = focused_at
                    .unwrap_or(next_blocks.len())
                    .min(next_blocks.len());

                next_blocks.insert(at, old);
            }

            if next_blocks.is_empty() {
                let fresh = self.fresh_block();

                next_blocks.push(fresh);
            }

            self.blocks = next_blocks;
            self.synced = stored;
            changed = true;

            // The heading that repeats the document's own name comes off the top once, because
            // the title now says it. A sync that lands in parts decides only once the first block
            // is settled, or the heading arrives before the line under it and the check is spent.
            if !self.stripped && !self.blocks.is_empty() && !self.title_name.trim().is_empty() {
                let first = &self.blocks[0];
                let repeats = first.kind.name().starts_with("heading")
                    && first.edit.text.trim() == self.title_name.trim();

                if repeats {
                    let removed = self.blocks.remove(0);
                    let next = match self.blocks.first() {
                        Some(block) => block.id.clone(),
                        None => {
                            let fresh = self.fresh_block();
                            let id = fresh.id.clone();

                            self.blocks.push(fresh);

                            id
                        }
                    };

                    if self.focused_block.as_deref() == Some(removed.id.as_str()) {
                        self.focused_block = Some(next.clone());
                    }

                    if self.pending_focus.as_deref() == Some(removed.id.as_str()) {
                        self.pending_focus = Some(next.clone());
                    }

                    self.stripped = true;
                    changed = true;
                } else {
                    self.stripped = true;
                }
            }

            // A focused block the room does not hold, or one the strip took away, hands the
            // keyboard to the first block that is left.
            let present =
                |blocks: &[LiveBlock], id: &str| blocks.iter().any(|block| block.id == id);

            if let Some(id) = self.focused_block.clone()
                && !present(&self.blocks, &id)
            {
                let next = self.blocks.first().map(|block| block.id.clone());

                self.focused_block = next;
                self.pending_focus = self.focused_block.clone();
            } else if let Some(id) = self.pending_focus.clone()
                && !present(&self.blocks, &id)
            {
                self.pending_focus = self.focused_block.clone();
            }
        }

        let chat = replica.chat();

        if chat != self.chat {
            self.chat = chat;
            changed = true;
        }

        let peers = replica.peers();

        if peers != self.peers {
            self.peers = peers;
            changed = true;
        }

        let run_until = replica.run_until();

        if run_until != self.run_until {
            self.run_until = run_until;
            changed = true;
        }

        let claims = replica.claims();

        if claims != self.claims {
            self.claims = claims;
            changed = true;
        }

        changed
    }

    /// Tells the room what the pane holds, as one small change. A block with no words is not told:
    /// it exists only while the caret is in it.
    pub fn pushed(&mut self) -> bool {
        let Some(replica) = self.replica.clone() else {
            return false;
        };

        let next = self.committed();

        if next == self.synced {
            return false;
        }

        replica.set_blocks(&next);
        self.synced = next;

        true
    }

    /// The blocks as the room holds them: every block that holds words.
    pub fn committed(&self) -> Vec<StoredBlock> {
        self.blocks
            .iter()
            .filter(|block| !block.edit.text.trim().is_empty())
            .map(LiveBlock::stored)
            .collect()
    }

    /// Keeps the block kinds honest: a mark typed at the head of a block's text turns it into that
    /// block, and an empty block the caret does not stand in leaves the pane, so an empty block
    /// exists only while the caret is in it.
    pub fn settle_blocks(&mut self) -> bool {
        let mut changed = false;

        // A heading with no words holds one space, concealed, so its line measures at the
        // heading's size. The space comes off when a word lands after it.
        if let Some(focused) = self.focused_block.clone()
            && let Some(index) = self.blocks.iter().position(|block| block.id == focused)
        {
            let block = &mut self.blocks[index];
            let text = block.edit.text.clone();

            if block.kind.name().starts_with("heading") && text.is_empty() {
                let caret = block.edit.focus;

                block.edit.amend_text(" ");
                block.edit.set_caret(caret.max(1));
                changed = true;
            } else if block.kind.name().starts_with("heading")
                && text.starts_with(' ')
                && text.len() > 1
                && !text[1..].trim().is_empty()
            {
                let caret = block.edit.focus.saturating_sub(1);

                block.edit.amend_text(text[1..].to_string());
                block.edit.set_caret(caret);
                changed = true;
            }
        }

        if let Some(focused) = self.focused_block.clone()
            && let Some(index) = self.blocks.iter().position(|block| block.id == focused)
        {
            let (kind, text, caret, selection) = {
                let block = &self.blocks[index];

                (
                    block.kind,
                    block.edit.text.clone(),
                    block.edit.focus,
                    block.edit.anchor == block.edit.focus,
                )
            };

            if selection
                && let Some((next_kind, rest, stripped)) = markdown::remark_block(kind, &text)
            {
                let block = &mut self.blocks[index];

                block.kind = next_kind;
                block.raw_kind = None;
                block.edit.amend_text(rest);
                block.edit.set_caret(caret.saturating_sub(stripped));
                changed = true;
            }
        }

        let focused = self.focused_block.clone();
        let before = self.blocks.len();

        // An empty block exists only while the caret stands in it; a document keeps one empty
        // block to stand on when it has nothing else.
        self.blocks.retain(|block| {
            focused.as_deref() == Some(block.id.as_str()) || !block.edit.text.trim().is_empty()
        });

        if self.blocks.len() != before {
            changed = true;
        }

        if self.blocks.is_empty() {
            let fresh = self.fresh_block();

            self.blocks.push(fresh);
            changed = true;
        }

        changed
    }

    fn fresh_block(&mut self) -> LiveBlock {
        LiveBlock {
            id: self.new_block_id(),
            kind: Block::Text,
            raw_kind: None,
            edit: TextEdit::default(),
            region: None,
            owner: None,
            alt: None,
        }
    }

    fn new_block_id(&mut self) -> String {
        self.next_block += 1;

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |span| span.as_nanos());

        format!("b{nanos:x}-{}", self.next_block)
    }

    /// The block the caret stands in.
    pub fn focused(&self) -> Option<&LiveBlock> {
        let id = self.focused_block.as_ref()?;

        self.blocks
            .iter()
            .find(|block| &block.id == id)
            .or_else(|| self.blocks.first())
    }

    fn focused_mut(&mut self) -> Option<&mut LiveBlock> {
        let id = self.focused_block.clone()?;
        let at = self
            .blocks
            .iter()
            .position(|block| block.id == id)
            .unwrap_or(0);

        self.blocks.get_mut(at)
    }

    /// The field a block's editor binds to.
    pub fn edit_mut(&mut self, id: &str) -> &mut TextEdit {
        if self.blocks.is_empty() {
            let fresh = self.fresh_block();

            self.blocks.push(fresh);
        }

        let at = self
            .blocks
            .iter()
            .position(|block| block.id == id)
            .unwrap_or(0);

        &mut self.blocks[at].edit
    }

    /// The element key the block's field carries.
    pub fn block_key(id: &str) -> String {
        format!("block-{id}")
    }

    pub fn focused_key(&self) -> Option<String> {
        self.focused().map(|block| Self::block_key(&block.id))
    }

    pub fn first_block_key(&self) -> String {
        match self.blocks.first() {
            Some(block) => Self::block_key(&block.id),
            None => "editor".to_string(),
        }
    }

    /// Lets only this block keep the focus flag its field mirrors, so a block the keyboard left
    /// draws as read text and no earlier field takes the keyboard back.
    pub fn only_block_focus(&mut self, id: &str) {
        for block in &mut self.blocks {
            if block.id != id {
                block.edit.focused = false;
            }
        }
    }

    /// Puts the keyboard in one block at a byte offset, which is where a press landed on its
    /// read text.
    pub fn edit_block_at(&mut self, id: &str, at: usize) {
        self.focus_block(id, at);
    }

    /// Puts the keyboard in one block, at one caret place in it.
    pub fn focus_block(&mut self, id: &str, caret: usize) {
        if let Some(block) = self.blocks.iter_mut().find(|block| block.id == id) {
            block.edit.set_caret(caret.min(block.edit.text.len()));
        }

        self.focused_block = Some(id.to_string());
        self.pending_focus = Some(id.to_string());
    }

    /// Whether the caret's block sits inside a code block.
    pub fn in_code_block(&self) -> bool {
        self.focused()
            .is_some_and(|block| block.kind == Block::Code)
    }

    // The blocks a selection covers: every block a selection in the read text touches, else the
    // block the keyboard stands in.
    fn selected_blocks(&self) -> Vec<String> {
        if !self.chosen.is_empty() {
            let mut ids = Vec::new();

            for piece in &self.chosen {
                if !ids.contains(&piece.block) {
                    ids.push(piece.block.clone());
                }
            }

            return ids;
        }

        self.focused_block.iter().cloned().collect()
    }

    /// The kind every selected block has, or none when the selection takes in more than one kind.
    pub fn selection_kind(&self) -> Option<Block> {
        let mut kinds = self.selected_blocks().into_iter().filter_map(|id| {
            self.blocks
                .iter()
                .find(|block| block.id == id)
                .map(|block| block.kind)
        });
        let first = kinds.next()?;

        kinds.all(|kind| kind == first).then_some(first)
    }

    /// The kind of the first block the selection touches, so a menu draws its icon beside
    /// Multiple types.
    pub fn selection_lead(&self) -> Block {
        self.selected_blocks()
            .first()
            .and_then(|id| self.blocks.iter().find(|block| &block.id == id))
            .map_or(Block::Text, |block| block.kind)
    }

    /// The element key of the bullet or numbered list the block sits in, when it sits in one.
    pub fn list_key(&self, id: &str) -> Option<String> {
        let index = self.blocks.iter().position(|block| block.id == id)?;
        let kind = self.blocks[index].kind;

        if !matches!(kind, Block::Bullet | Block::Numbered) {
            return None;
        }

        let mut start = index;

        while start > 0 && self.blocks[start - 1].kind == kind {
            start -= 1;
        }

        Some(format!("list-{}", self.blocks[start].id))
    }

    /// Whether the block is the only item of its list.
    pub fn list_single(&self, id: &str) -> bool {
        let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
            return false;
        };
        let kind = self.blocks[index].kind;

        if !matches!(kind, Block::Bullet | Block::Numbered) {
            return false;
        }

        let before = index
            .checked_sub(1)
            .is_some_and(|at| self.blocks[at].kind == kind);
        let after = self
            .blocks
            .get(index + 1)
            .is_some_and(|block| block.kind == kind);

        !before && !after
    }

    fn document_snapshot(&self) -> DocumentSnapshot {
        let focus = match &self.focused_block {
            Some(id) => self
                .blocks
                .iter()
                .find(|block| &block.id == id)
                .map(|block| (id.clone(), block.edit.focus)),
            None => self.blocks.iter().find_map(|block| {
                self.chosen
                    .iter()
                    .find(|piece| piece.block == block.id)
                    .map(|piece| (block.id.clone(), piece.from))
            }),
        }
        .or_else(|| {
            self.blocks
                .first()
                .map(|block| (block.id.clone(), block.edit.focus))
        });

        DocumentSnapshot {
            blocks: self.blocks.clone(),
            focus,
            chosen: self.chosen.clone(),
            marks: self.selection_marks.clone(),
            text: self.selection_text.clone(),
        }
    }

    fn typing_extension(
        previous: &DocumentSnapshot,
        current: &DocumentSnapshot,
    ) -> Option<(String, String)> {
        let focused = current.focus.as_ref()?.0.clone();

        if previous.blocks.len() != current.blocks.len() || previous.blocks.is_empty() {
            return None;
        }

        let mut appended = None;

        for (then, now) in previous.blocks.iter().zip(&current.blocks) {
            if then.id != now.id
                || then.kind != now.kind
                || then.raw_kind != now.raw_kind
                || then.region != now.region
                || then.owner != now.owner
                || then.alt != now.alt
            {
                return None;
            }

            if then.id == focused {
                let rest = now.edit.text.strip_prefix(&then.edit.text)?;

                if rest.is_empty() {
                    return None;
                }

                appended = Some(rest.to_string());
            } else if then.edit.text != now.edit.text {
                return None;
            }
        }

        appended.map(|suffix| (focused, suffix))
    }

    fn push_history_step(
        &mut self,
        previous: DocumentSnapshot,
        current: DocumentSnapshot,
        hint: Option<(String, bool)>,
    ) {
        let extension = Self::typing_extension(&previous, &current);
        let mut typing = None;
        let mut closed = true;

        if let Some((block, suffix)) = extension {
            typing = Some(block.clone());
            closed = suffix.chars().any(char::is_whitespace);

            if let Some(last) = self.history_undo.last_mut()
                && last.typing.as_deref() == Some(block.as_str())
                && !last.closed
            {
                last.after = current;
                last.closed = closed;

                return;
            }
        } else if let Some((block, hint_closed)) = hint {
            typing = Some(block);
            closed = hint_closed;
        }

        self.history_undo.push(DocumentStep {
            before: previous,
            after: current,
            typing,
            closed,
        });
        self.history_redo.clear();
    }

    /// Records the change the frame made into the one history, coalescing a typing run until a
    /// space or line end closes it.
    pub(crate) fn sync_history(&mut self) {
        let current = self.document_snapshot();
        let Some(previous) = self.history_tracked.clone() else {
            self.history_tracked = Some(current);

            return;
        };

        if Self::committed_digest(&previous.blocks) != Self::committed_digest(&current.blocks) {
            let hint = self.pending_typing.take();

            self.push_history_step(previous, current.clone(), hint);
        } else {
            self.pending_typing = None;
        }

        self.history_tracked = Some(current);
    }

    /// The marks an undone selection paints itself when it cannot be set through the runtime.
    pub fn restored_marks(&self) -> &[rune::TextMark] {
        &self.restored_marks
    }

    /// Drops the document's own selection state, including one undo put back without the runtime.
    pub fn clear_selection(&mut self) {
        self.chosen.clear();
        self.selection_marks.clear();
        self.selection_text.clear();
        self.restored_marks.clear();
        self.restored_text.clear();
    }

    /// The copied words of an undone selection the runtime does not hold.
    pub fn restored_copy(&self) -> &str {
        &self.restored_text
    }

    fn visible_span(&self, block: &LiveBlock, kit: &rune_kit::Kit) -> (usize, usize) {
        let read = markdown::block_read(block.kind, &block.edit.text, kit);

        (
            read.raw_at(&block.edit.text, 0),
            read.raw_end(&block.edit.text, read.shown.len()),
        )
    }

    fn restore_selection(&self, chosen: &[Chosen], tx: &mut rune::Tx) -> bool {
        let kit = crate::theme::kit(true);
        let covers = |block: &LiveBlock, piece: &Chosen| {
            let (from, to) = self.visible_span(block, &kit);

            from < to && piece.from <= from && piece.to >= to
        };

        let all = !self.blocks.is_empty()
            && self.blocks.iter().all(|block| {
                chosen
                    .iter()
                    .find(|piece| piece.block == block.id)
                    .is_some_and(|piece| covers(block, piece))
            });

        if all {
            tx.select_all_text("blocks");

            return true;
        }

        if let Some(first) = self
            .blocks
            .iter()
            .find(|block| chosen.iter().any(|piece| piece.block == block.id))
            && let Some(key) = self.list_key(&first.id)
        {
            let list: Vec<&LiveBlock> = self
                .blocks
                .iter()
                .filter(|block| self.list_key(&block.id).as_deref() == Some(key.as_str()))
                .collect();
            let all_list = !list.is_empty()
                && list.iter().all(|block| {
                    chosen
                        .iter()
                        .find(|piece| piece.block == block.id)
                        .is_some_and(|piece| covers(block, piece))
                })
                && chosen.iter().all(|piece| {
                    self.blocks
                        .iter()
                        .find(|block| block.id == piece.block)
                        .is_some_and(|block| {
                            self.list_key(&block.id).as_deref() == Some(key.as_str())
                        })
                });

            if all_list {
                tx.select_all_text(key);

                return true;
            }
        }

        if let [piece] = chosen
            && let Some(block) = self.blocks.iter().find(|block| block.id == piece.block)
        {
            let read = markdown::block_read(block.kind, &block.edit.text, &kit);
            let range = read.shown_range(piece.from..piece.to);

            if range.start < range.end {
                tx.select_text(format!("read-{}", block.id), range);

                return true;
            }
        }

        false
    }

    fn block_digest(block: &LiveBlock) -> String {
        format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            block.id,
            block.kind.name(),
            block.raw_kind,
            block.edit.text,
            block.region,
            block.owner,
            block.alt
        )
    }

    fn committed_digest(blocks: &[LiveBlock]) -> Vec<String> {
        blocks
            .iter()
            .filter(|block| !block.edit.text.trim().is_empty())
            .map(Self::block_digest)
            .collect()
    }

    fn refresh_restored_marks(&mut self) {
        if self.restored_marks.is_empty() {
            return;
        }

        let kit = crate::theme::kit(true);
        let paths: Vec<String> = self
            .restored_marks
            .iter()
            .map(|mark| mark.path().to_string())
            .collect();
        let mut next = Vec::new();

        for (index, piece) in self.chosen.iter().enumerate() {
            let key = format!("read-{}", piece.block);
            let Some(path) = paths
                .iter()
                .find(|path| path.split('/').any(|segment| segment == key))
                .or_else(|| paths.get(index))
                .cloned()
            else {
                continue;
            };
            let Some(block) = self.blocks.iter().find(|block| block.id == piece.block) else {
                continue;
            };
            let read = markdown::block_read(block.kind, &block.edit.text, &kit);
            let range = read.shown_range(piece.from..piece.to);
            let Some(text) = read.shown.get(range.clone()) else {
                continue;
            };

            next.push(rune::TextMark::new(path, range, text.to_string()));
        }

        self.restored_marks = next;
    }

    fn restore_snapshot(&mut self, snapshot: DocumentSnapshot, tx: &mut rune::Tx) {
        self.blocks = snapshot.blocks;
        self.linking = None;
        self.menu_closed = false;
        self.menu_ready = false;
        self.menu_spot.set(None);

        for block in &mut self.blocks {
            block.edit.focused = false;
        }

        if !snapshot.chosen.is_empty() {
            self.chosen = snapshot.chosen.clone();
            self.selection_marks = snapshot.marks.clone();
            self.selection_text = snapshot.text.clone();
            self.restored_marks.clear();
            self.restored_text.clear();
            self.focused_block = None;
            self.pending_focus = None;
            tx.blur();

            if !self.restore_selection(&snapshot.chosen, tx) {
                self.restored_marks = snapshot.marks;
                self.restored_text = snapshot.text;
            }

            self.menu_seen = (String::new(), 0, 0, String::new());

            return;
        }

        self.chosen.clear();
        self.selection_marks.clear();
        self.selection_text.clear();
        self.restored_marks.clear();
        self.restored_text.clear();

        let target = snapshot
            .focus
            .filter(|(id, _)| self.blocks.iter().any(|block| &block.id == id))
            .or_else(|| {
                self.blocks
                    .first()
                    .map(|block| (block.id.clone(), block.edit.focus))
            });

        match target {
            Some((id, _)) => {
                self.focused_block = Some(id.clone());
                self.pending_focus = Some(id.clone());
                self.only_block_focus(&id);
            }
            None => {
                self.focused_block = None;
                self.pending_focus = None;
            }
        }

        self.menu_seen = self.selection_signature();
        tx.clear_text_selection();
    }

    /// Undoes the newest recorded change, putting back its words, blocks, caret and selection.
    pub fn undo_document(&mut self, tx: &mut rune::Tx) -> bool {
        let Some(step) = self.history_undo.pop() else {
            return false;
        };

        self.restore_snapshot(step.before.clone(), tx);
        self.history_tracked = Some(step.before.clone());
        self.pending_typing = None;
        self.history_redo.push(step);

        true
    }

    /// Redoes the newest undone change.
    pub fn redo_document(&mut self, tx: &mut rune::Tx) -> bool {
        let Some(step) = self.history_redo.pop() else {
            return false;
        };

        self.restore_snapshot(step.after.clone(), tx);
        self.history_tracked = Some(step.after.clone());
        self.pending_typing = None;
        self.history_undo.push(step);

        true
    }

    /// Removes the text a selection across blocks covers, or replaces it with `insert`, and
    /// leaves the caret at the join. Answers whether it changed anything.
    pub fn replace_selection(&mut self, insert: &str, tx: &mut rune::Tx) -> bool {
        if self.chosen.is_empty() {
            return false;
        }

        self.selection_marks.clear();
        self.selection_text.clear();
        self.restored_marks.clear();
        self.restored_text.clear();
        let chosen = std::mem::take(&mut self.chosen);
        let kit = crate::theme::kit(true);
        let mut by_block: Vec<(String, Vec<(usize, usize)>)> = Vec::new();

        for piece in chosen {
            if let Some((_, ranges)) = by_block.iter_mut().find(|(id, _)| *id == piece.block) {
                ranges.push((piece.from, piece.to));
            } else {
                by_block.push((piece.block, vec![(piece.from, piece.to)]));
            }
        }

        let Some(first_index) = self
            .blocks
            .iter()
            .position(|block| by_block.iter().any(|(id, _)| *id == block.id))
        else {
            tx.clear_text_selection();

            return false;
        };

        let first_id = self.blocks[first_index].id.clone();
        let mut next_blocks = Vec::with_capacity(self.blocks.len());
        let mut first_kept = false;
        let mut caret = 0;
        let mut before_first: Option<String> = None;
        let mut after_first: Option<(String, usize)> = None;

        for (index, mut block) in self.blocks.drain(..).enumerate() {
            let Some((_, ranges)) = by_block.iter().find(|(id, _)| *id == block.id) else {
                if index < first_index {
                    before_first = Some(block.id.clone());
                } else if after_first.is_none() {
                    let read = markdown::block_read(block.kind, &block.edit.text, &kit);
                    let at = read.raw_at(&block.edit.text, 0);

                    after_first = Some((block.id.clone(), at));
                }

                next_blocks.push(block);
                continue;
            };

            let text = block.edit.text.clone();
            let len = text.len();
            let mut ranges: Vec<(usize, usize)> = ranges
                .iter()
                .map(|(from, to)| ((*from).min(len), (*to).min(len)))
                .filter(|(from, to)| from < to)
                .collect();

            ranges.sort_by_key(|(from, _)| *from);
            let mut merged: Vec<(usize, usize)> = Vec::new();

            for (from, to) in ranges {
                match merged.last_mut() {
                    Some(last) if from <= last.1 => last.1 = last.1.max(to),
                    _ => merged.push((from, to)),
                }
            }

            if merged.is_empty() {
                if index < first_index {
                    before_first = Some(block.id.clone());
                } else if index > first_index && after_first.is_none() {
                    let read = markdown::block_read(block.kind, &block.edit.text, &kit);
                    let at = read.raw_at(&block.edit.text, 0);

                    after_first = Some((block.id.clone(), at));
                }

                next_blocks.push(block);
                continue;
            }

            let read = markdown::block_read(block.kind, &text, &kit);
            let whole_from = read.raw_at(&text, 0);
            let whole_to = read.raw_end(&text, read.shown.len());
            let covers_all = whole_from < whole_to
                && merged.first().is_some_and(|(from, _)| *from <= whole_from)
                && merged.last().is_some_and(|(_, to)| *to >= whole_to);
            let is_first = index == first_index;

            if is_first && !insert.is_empty() {
                let at = merged.first().map_or(0, |(from, _)| *from);
                let (next, at) = match covers_all {
                    true => (insert.to_string(), insert.len()),
                    false => {
                        let mut next = text;

                        for (from, to) in merged.iter().rev() {
                            next.replace_range(*from..*to, "");
                        }

                        let at = at.min(next.len());

                        next.insert_str(at, insert);
                        (next, at + insert.len())
                    }
                };

                block.edit.amend_text(next);
                block.edit.set_selection(at, at);
                caret = at;
                first_kept = true;
                next_blocks.push(block);
                continue;
            }

            if covers_all {
                continue;
            }

            let mut next = text;

            for (from, to) in merged.iter().rev() {
                next.replace_range(*from..*to, "");
            }

            let at = merged.first().map_or(0, |(from, _)| *from);

            if is_first {
                block.edit.amend_text(next);
                block.edit.set_selection(at, at);
                caret = at;
                first_kept = true;
                next_blocks.push(block);
                continue;
            }

            // The words left after a selection that ends mid-block belong to the same line as
            // the words it left before it began, so they join the kept first block.
            if first_kept {
                if let Some(kept) = next_blocks.iter_mut().find(|block| block.id == first_id) {
                    let mut joined = kept.edit.text.clone();

                    joined.push_str(&next);
                    kept.edit.amend_text(joined);
                    kept.edit.set_selection(caret, caret);
                }

                continue;
            }

            block.edit.amend_text(next);
            let at = at.min(block.edit.text.len());

            block.edit.set_caret(at);

            if index > first_index && after_first.is_none() {
                after_first = Some((block.id.clone(), at));
            }

            next_blocks.push(block);
        }

        self.blocks = next_blocks;

        let target = match first_kept {
            true => Some((first_id, caret)),
            false => match after_first {
                Some((id, at)) => Some((id, at)),
                None => before_first.map(|id| {
                    let len = self
                        .blocks
                        .iter()
                        .find(|block| block.id == id)
                        .map_or(0, |block| block.edit.text.len());

                    (id, len)
                }),
            },
        };

        if self.blocks.is_empty() {
            let fresh = self.fresh_block();

            self.blocks.push(fresh);
        }

        let (id, at) = match target {
            Some((id, at)) if self.blocks.iter().any(|block| block.id == id) => (id, at),
            _ => {
                let block = &self.blocks[0];

                (block.id.clone(), block.edit.text.len())
            }
        };

        self.focus_block(&id, at);
        self.only_block_focus(&id);
        self.menu_closed = true;
        self.menu_ready = false;
        self.menu_spot.set(None);
        self.menu_seen = self.selection_signature();
        tx.clear_text_selection();
        self.pending_typing =
            (!insert.is_empty()).then(|| (id.clone(), insert.chars().any(char::is_whitespace)));

        true
    }

    /// Gives every block the selection touches the kind a menu chose.
    pub fn set_block(&mut self, block: Block) {
        for id in self.selected_blocks() {
            if let Some(current) = self.blocks.iter_mut().find(|block| block.id == id) {
                current.kind = block;
                current.raw_kind = None;
            }
        }

        self.refresh_restored_marks();
    }

    /// Wraps the selection in a mark, or takes the mark off when it already closes around it.
    pub fn toggle_mark(&mut self, mark: Mark) {
        let Some((open, close)) = mark.wrap() else {
            return;
        };

        if !self.chosen.is_empty() {
            self.toggle_chosen_mark(open, close);

            return;
        }

        let Some(block) = self.focused_mut() else {
            return;
        };
        let (a, b) = (
            block.edit.anchor.min(block.edit.focus),
            block.edit.anchor.max(block.edit.focus),
        );
        let (next, from, to) = markdown::toggle_mark(&block.edit.text, a, b, open, close);

        if next == block.edit.text {
            return;
        }

        block.edit.amend_text(next);
        block.edit.set_selection(from, to);
        // A mark the menu put on is not a new selection: keep the menu standing where it is.
        self.menu_seen = self.selection_signature();
    }

    // A mark on a selection across blocks adds to every block that lacks it when some lack it,
    // and comes off every block when all carry it. Each block's stretch shifts with the mark it
    // gains or loses, so the next press reads its place right.
    fn toggle_chosen_mark(&mut self, open: &str, close: &str) {
        let all = self.chosen.iter().all(|piece| {
            self.blocks
                .iter()
                .find(|block| block.id == piece.block)
                .is_some_and(|block| {
                    markdown::carries_mark(&block.edit.text, piece.from, piece.to, open, close)
                })
        });

        for index in 0..self.chosen.len() {
            let piece = self.chosen[index].clone();
            let Some(at) = self.blocks.iter().position(|block| block.id == piece.block) else {
                continue;
            };
            let block = &mut self.blocks[at];
            let is = markdown::carries_mark(&block.edit.text, piece.from, piece.to, open, close);

            if is != all {
                continue;
            }

            let (next, _, _) =
                markdown::toggle_mark(&block.edit.text, piece.from, piece.to, open, close);

            if next == block.edit.text {
                continue;
            }

            let shift = open.chars().count();
            let piece = &mut self.chosen[index];

            block.edit.amend_text(next);

            if is {
                piece.from = piece.from.saturating_sub(shift);
                piece.to = piece.to.saturating_sub(shift);
            } else {
                piece.from += shift;
                piece.to += shift;
            }
        }

        self.refresh_restored_marks();
        // A mark the menu put on is not a new selection: keep the menu standing where it is.
        self.menu_seen = self.selection_signature();
    }

    // Whether the words at `a..b` are the label of a markdown link, with the link's own range and
    // its address.
    fn link_at(text: &str, a: usize, b: usize) -> Option<(usize, usize, String)> {
        if a == 0 || b > text.len() || !text[..a].ends_with('[') || !text[b..].starts_with("](") {
            return None;
        }

        let close = text[b + 2..].find(')')?;
        let url = text[b + 2..b + 2 + close].to_string();

        Some((a - 1, b + 2 + close + 1, url))
    }

    // Whether the bytes `a..b` lie in a markdown link: its whole label, part of that label, or
    // the whole link.
    fn in_link(text: &str, a: usize, b: usize) -> bool {
        if b > text.len() || a >= b || Self::link_at(text, a, b).is_some() {
            return true;
        }

        if text[a..b].starts_with('[') && text[a..b].contains("](") && text[a..b].ends_with(')') {
            return true;
        }

        if let Some(open) = text[..a].rfind('[') {
            return !text[open..a].contains(']') && text[b..].contains("](");
        }

        false
    }

    /// Whether the selection already carries this mark, which the menu draws as pressed. A link
    /// selection carries Link when the words sit in a markdown link.
    pub fn marked(&self, mark: Mark) -> bool {
        if mark == Mark::Link {
            let inside = |text: &str, a: usize, b: usize| Self::in_link(text, a, b);

            if !self.chosen.is_empty() {
                return self.chosen.iter().all(|piece| {
                    self.blocks
                        .iter()
                        .find(|block| block.id == piece.block)
                        .is_some_and(|block| inside(&block.edit.text, piece.from, piece.to))
                });
            }

            let Some(block) = self.focused() else {
                return false;
            };
            let (a, b) = (
                block.edit.anchor.min(block.edit.focus),
                block.edit.anchor.max(block.edit.focus),
            );

            return inside(&block.edit.text, a, b);
        }

        let Some((open, close)) = mark.wrap() else {
            return false;
        };

        if !self.chosen.is_empty() {
            return self.chosen.iter().all(|piece| {
                self.blocks
                    .iter()
                    .find(|block| block.id == piece.block)
                    .is_some_and(|block| {
                        markdown::carries_mark(&block.edit.text, piece.from, piece.to, open, close)
                    })
            });
        }

        let Some(block) = self.focused() else {
            return false;
        };
        let (a, b) = (
            block.edit.anchor.min(block.edit.focus),
            block.edit.anchor.max(block.edit.focus),
        );

        markdown::carries_mark(&block.edit.text, a, b, open, close)
    }

    /// Takes every mark off the selection, in the field or across the blocks it covers.
    pub fn clear_formatting(&mut self) {
        if self.chosen.is_empty() {
            let Some(block) = self.focused_mut() else {
                return;
            };
            let (a, b) = (
                block.edit.anchor.min(block.edit.focus),
                block.edit.anchor.max(block.edit.focus),
            );
            let (next, from, to) = markdown::clear_marks(&block.edit.text, a, b);

            if next == block.edit.text {
                return;
            }

            block.edit.amend_text(next);
            block.edit.set_selection(from, to);
            self.menu_seen = self.selection_signature();

            return;
        }

        for index in 0..self.chosen.len() {
            let piece = self.chosen[index].clone();
            let Some(block) = self.blocks.iter_mut().find(|block| block.id == piece.block) else {
                continue;
            };
            let (next, from, to) = markdown::clear_marks(&block.edit.text, piece.from, piece.to);

            if next == block.edit.text {
                continue;
            }

            block.edit.amend_text(next);
            self.chosen[index].from = from;
            self.chosen[index].to = to;
        }

        self.refresh_restored_marks();
        self.menu_seen = self.selection_signature();
    }

    /// Opens the link prompt for the words the selection covers, under `anchor` when given.
    /// Answers whether it opened.
    pub fn start_link(&mut self, anchor: Option<(f32, f32)>) -> bool {
        let pieces = match self.chosen.is_empty() {
            true => {
                let Some(id) = self.focused_block.clone() else {
                    return false;
                };
                let Some(block) = self.focused() else {
                    return false;
                };
                let (a, b) = (
                    block.edit.anchor.min(block.edit.focus),
                    block.edit.anchor.max(block.edit.focus),
                );

                if a == b {
                    return false;
                }

                vec![Chosen {
                    block: id,
                    from: a,
                    to: b,
                }]
            }
            false => self.chosen.clone(),
        };

        let back = match self.chosen.is_empty() {
            true => pieces
                .first()
                .map(|piece| (piece.block.clone(), piece.from, piece.to)),
            false => None,
        };
        let mut url = TextEdit::default();

        // The menu keeps drawing the selection it opened from while the prompt holds the
        // keyboard and the runtime selection has gone.
        self.chosen = pieces.clone();

        // Words that already are a link's label give the prompt that link to edit.
        let pieces: Vec<Chosen> = pieces
            .into_iter()
            .map(|mut piece| {
                if let Some(block) = self.blocks.iter().find(|block| block.id == piece.block)
                    && let Some((from, to, at)) =
                        Self::link_at(&block.edit.text, piece.from, piece.to)
                {
                    piece.from = from;
                    piece.to = to;

                    if url.text.is_empty() {
                        url = TextEdit::new(at);
                    }
                }

                piece
            })
            .collect();

        self.linking = Some(Linking {
            url,
            pieces,
            anchor,
            from_hover: None,
            back,
        });
        self.pending_focus = None;
        self.focused_block = None;

        true
    }

    /// Gives the linked words their address and closes the prompt. A line with no address leaves
    /// the words as they were.
    pub fn apply_link(&mut self) {
        let Some(linking) = self.linking.take() else {
            return;
        };
        let url = linking.url.text.trim().to_string();

        if url.is_empty() {
            self.drop_link_prompt(linking);

            return;
        }

        let mut back = None;

        for piece in linking.pieces.iter().rev() {
            let Some(block) = self.blocks.iter_mut().find(|block| block.id == piece.block) else {
                continue;
            };
            let len = block.edit.text.len();
            let (a, b) = (piece.from.min(len), piece.to.min(len));

            if a >= b {
                continue;
            }

            let text = block.edit.text.clone();
            let mut next = String::with_capacity(text.len() + url.len() + 4);
            // A piece that is already a whole link keeps its label and takes the new address.
            let label = match text[a..b].strip_prefix('[').and_then(|one| {
                let close = one.find("](")?;

                Some(one[..close].to_string())
            }) {
                Some(label) => label,
                None => text[a..b].to_string(),
            };

            next.push_str(&text[..a]);
            next.push('[');
            next.push_str(&label);
            next.push_str("](");
            next.push_str(&url);
            next.push(')');
            next.push_str(&text[b..]);
            block.edit.amend_text(next);
            block.edit.set_selection(a + 1, a + 1 + label.len());

            if linking
                .back
                .as_ref()
                .is_some_and(|(id, ..)| id == &piece.block)
            {
                back = Some(piece.block.clone());
            }
        }

        self.chosen.clear();
        self.restored_marks.clear();
        self.restored_text.clear();

        if let Some(id) = back {
            self.focused_block = Some(id.clone());
            self.pending_focus = Some(id);
        }

        self.menu_closed = true;
        self.menu_seen = self.selection_signature();
    }

    /// Closes the link prompt without touching the words and leaves the formatting menu open.
    pub fn cancel_link(&mut self) {
        let Some(linking) = self.linking.take() else {
            return;
        };

        self.drop_link_prompt(linking);
    }

    // The prompt goes and the formatting menu stays. A selection in a field returns to the
    // field's own selection; a selection across blocks is kept as the menu's snapshot.
    fn drop_link_prompt(&mut self, linking: Linking) {
        if let Some((id, a, b)) = linking.back {
            if let Some(block) = self.blocks.iter_mut().find(|block| block.id == id) {
                let len = block.edit.text.len();

                block.edit.set_selection(a.min(len), b.min(len));
            }

            self.chosen.clear();
            self.focused_block = Some(id.clone());
            self.pending_focus = Some(id);
        } else {
            self.link_hold = true;
        }

        self.menu_seen = self.selection_signature();
    }

    /// The focused block when it holds a block and no words yet: the block a placeholder names.
    pub fn empty_block(&self) -> Option<Block> {
        let block = self.focused()?;

        if block.edit.anchor != block.edit.focus {
            return None;
        }

        match block.kind {
            Block::Text | Block::Image | Block::Video => None,
            _ => block.edit.text.trim().is_empty().then_some(block.kind),
        }
    }

    /// Backspace in an empty block takes the block off and leaves a text block behind. Answers
    /// whether the key was consumed.
    pub fn drop_empty_block(&mut self) -> bool {
        if self.empty_block().is_none() {
            return false;
        }

        if let Some(block) = self.focused_mut() {
            block.kind = Block::Text;
            block.raw_kind = None;
            block.edit.amend_text("");
            block.edit.set_caret(0);
        }

        true
    }

    /// Enter splits the focused block at the caret: what follows starts a new block under it, a
    /// list item continuing its list and everything else starting as text.
    pub fn split_block(&mut self, id: &str) {
        let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
            return;
        };
        let (a, b, right_kind) = {
            let block = &self.blocks[index];
            let a = block.edit.anchor.min(block.edit.focus);
            let b = block.edit.anchor.max(block.edit.focus);
            let kind = match block.kind {
                Block::Bullet => Block::Bullet,
                Block::Numbered => Block::Numbered,
                _ => Block::Text,
            };

            (a, b, kind)
        };
        let text = self.blocks[index].edit.text.clone();
        let left = text[..a].to_string();
        let right = text[b..].to_string();

        self.blocks[index].edit.amend_text(left.clone());
        self.blocks[index].edit.set_caret(left.len());

        let new_id = self.new_block_id();
        let mut edit = TextEdit::new(&right);

        edit.set_caret(0);
        self.blocks.insert(
            index + 1,
            LiveBlock {
                id: new_id.clone(),
                kind: right_kind,
                raw_kind: None,
                edit,
                region: None,
                owner: None,
                alt: None,
            },
        );
        self.focused_block = Some(new_id.clone());
        self.pending_focus = Some(new_id);
    }

    /// Backspace at the head of a block joins it to the one above and puts the caret at the join.
    /// After a kind that cannot join, it only steps up into that block's end.
    pub fn backspace_at_start(&mut self, id: &str) -> bool {
        let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
            return false;
        };

        if index == 0 {
            return false;
        }

        let block = &self.blocks[index];

        if block.edit.anchor != block.edit.focus || block.edit.focus != 0 {
            return false;
        }

        let previous = &self.blocks[index - 1];

        match previous.kind {
            Block::Code | Block::Table | Block::Image | Block::Video => {
                let end = previous.edit.text.len();
                let previous_id = previous.id.clone();

                self.focus_block(&previous_id, end);

                true
            }
            _ => {
                let joined_at = self.blocks[index - 1].edit.text.len();
                let tail = self.blocks[index].edit.text.clone();
                let mut head = self.blocks[index - 1].edit.text.clone();

                head.push_str(&tail);
                self.blocks[index - 1].edit.amend_text(head);
                self.blocks.remove(index);

                let previous_id = self.blocks[index - 1].id.clone();

                self.focus_block(&previous_id, joined_at);

                true
            }
        }
    }

    /// Whether the caret stands on the first line of its block.
    pub fn caret_first_line(&self, id: &str) -> bool {
        self.blocks
            .iter()
            .find(|block| block.id == id)
            .is_some_and(|block| {
                !block.edit.text[..block.edit.focus.min(block.edit.text.len())].contains('\n')
            })
    }

    /// Whether the caret stands on the last line of its block.
    pub fn caret_last_line(&self, id: &str) -> bool {
        self.blocks
            .iter()
            .find(|block| block.id == id)
            .is_some_and(|block| {
                !block.edit.text[block.edit.focus.min(block.edit.text.len())..].contains('\n')
            })
    }

    /// Moves the caret to the block above or below, keeping the column it stood in.
    pub fn move_focus(&mut self, id: &str, by: isize) -> bool {
        let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
            return false;
        };
        let target = index as isize + by;

        if target < 0 || target as usize >= self.blocks.len() {
            return false;
        }

        let target = target as usize;
        let column = {
            let text = &self.blocks[index].edit.text;
            let at = self.blocks[index].edit.focus.min(text.len());
            let start = text[..at].rfind('\n').map_or(0, |found| found + 1);

            at - start
        };
        let (line_start, line_end) = {
            let text = &self.blocks[target].edit.text;

            match by {
                -1 => {
                    let start = text.rfind('\n').map_or(0, |found| found + 1);

                    (start, text.len())
                }
                _ => {
                    let end = text.find('\n').unwrap_or(text.len());

                    (0, end)
                }
            }
        };
        let caret = (line_start + column).min(line_end);
        let target_id = self.blocks[target].id.clone();

        self.focus_block(&target_id, caret);

        true
    }

    /// Whether the slash menu opens in this block: no selection, a block that takes words, and a
    /// caret at the head of its text or after a space.
    pub fn slash_opens(&self, id: &str) -> bool {
        let Some(block) = self.blocks.iter().find(|block| block.id == id) else {
            return false;
        };

        if block.edit.anchor != block.edit.focus {
            return false;
        }

        match block.kind {
            Block::Code | Block::Table | Block::Image | Block::Video => return false,
            _ => {}
        }

        let head = &block.edit.text[..block.edit.focus.min(block.edit.text.len())];

        head.trim().is_empty() || head.ends_with(' ')
    }

    /// Opens the slash menu in one block at its caret.
    pub fn open_slash(&mut self, id: &str) {
        let at = self
            .blocks
            .iter()
            .find(|block| block.id == id)
            .map_or(0, |block| block.edit.focus);

        self.slash = Some(Slash {
            block: id.to_string(),
            at,
            pick: 0,
            query: String::new(),
        });
    }

    /// What was typed after the slash, while the menu stands.
    pub fn slash_query(&self) -> &str {
        let Some(slash) = &self.slash else {
            return "";
        };
        let Some(block) = self.blocks.iter().find(|block| block.id == slash.block) else {
            return "";
        };
        let text = block.edit.text.as_str();
        let at = block.edit.focus.min(text.len());

        if at <= slash.at || slash.at >= text.len() {
            return "";
        }

        &text[slash.at + 1..at]
    }

    /// Moves the menu's pick by one row, wrapping at both ends.
    pub fn slash_step(&mut self, by: isize) {
        let Some(slash) = &self.slash else {
            return;
        };
        let count = crate::ui::blocks::hits(self.slash_query()).len();
        let block = slash.block.clone();
        let pick = slash.pick;

        if count == 0 {
            return;
        }

        let next = (pick as isize + by).rem_euclid(count as isize) as usize;

        self.slash = Some(Slash {
            block,
            at: slash.at,
            pick: next,
            query: slash.query.clone(),
        });
    }

    /// Applies the block the menu has under the pointer, and takes the typed slash with it.
    pub fn slash_pick(&mut self) {
        let Some(slash) = &self.slash else {
            return;
        };
        let found = crate::ui::blocks::hits(self.slash_query());
        let pick = slash.pick.min(found.len().saturating_sub(1));

        if let Some(block) = found.get(pick).copied() {
            self.slash_take(block);
        }
    }

    /// Replaces the typed slash and its query with the block a person chose.
    pub fn slash_take(&mut self, block: Block) {
        let Some(slash) = self.slash.take() else {
            return;
        };
        let Some(index) = self.blocks.iter().position(|found| found.id == slash.block) else {
            return;
        };
        let block_now = &mut self.blocks[index];
        let caret = block_now.edit.focus.min(block_now.edit.text.len());

        if slash.at > caret || !block_now.edit.text[slash.at..].starts_with('/') {
            return;
        }

        let mut without = String::with_capacity(block_now.edit.text.len());

        without.push_str(&block_now.edit.text[..slash.at]);
        without.push_str(&block_now.edit.text[caret..]);
        block_now.edit.amend_text(without);
        block_now.kind = block;
        block_now.raw_kind = None;
        block_now.edit.set_caret(slash.at);
    }

    // What the selection menu keys on to tell one selection from the next.
    fn selection_signature(&self) -> (String, usize, usize, String) {
        let focused = self.focused();
        let chosen = self
            .chosen
            .iter()
            .map(|piece| format!("{}:{}:{}", piece.block, piece.from, piece.to))
            .collect::<Vec<_>>()
            .join("|");

        (
            focused.map_or(String::new(), |block| block.id.clone()),
            focused.map_or(0, |block| block.edit.anchor),
            focused.map_or(0, |block| block.edit.focus),
            chosen,
        )
    }

    // Whether any text is taken, in a field or across the read text.
    fn has_selection(&self) -> bool {
        !self.chosen.is_empty()
            || self.focused_block.as_ref().is_some_and(|id| {
                self.blocks
                    .iter()
                    .any(|block| &block.id == id && block.edit.anchor != block.edit.focus)
            })
    }

    /// Notes the pointer over the block row (`trigger`) or the block list card (`list`). The list
    /// stands while either is hovered.
    pub fn set_menu_hover(&mut self, trigger: Option<bool>, list: Option<bool>) {
        if let Some(inside) = trigger {
            self.trigger_hover = inside;
        }

        if let Some(inside) = list {
            self.list_hover = inside;
        }

        if self.trigger_hover || self.list_hover {
            self.menu_blocks = true;
            self.block_list_close = None;
        }
    }

    /// Hides the block list once neither it nor its row is hovered. Answers whether the view must
    /// redraw.
    pub fn settle_block_list(&mut self, seconds: f64, tx: &mut rune::Tx) -> bool {
        if !self.menu_blocks {
            self.block_list_close = None;

            return false;
        }

        if self.trigger_hover || self.list_hover {
            self.block_list_close = None;

            return false;
        }

        match self.block_list_close {
            Some(at) if seconds >= at => {
                self.menu_blocks = false;
                self.block_list_close = None;

                true
            }
            Some(at) => {
                tx.wake_after(Duration::from_secs_f64((at - seconds).max(0.0)));

                false
            }
            None => {
                self.block_list_close = Some(seconds + BLOCK_LIST_HOLD.as_secs_f64());
                tx.wake_after(BLOCK_LIST_HOLD);

                false
            }
        }
    }

    /// Notes the pointer resting on a link, which opens its address popover.
    pub fn hover_link(&mut self, link: HoveredLink) {
        if self.linking.is_some() {
            return;
        }

        self.link_hover = Some(link);
        self.link_over = true;
        self.link_pop_close = None;
    }

    /// Notes the pointer leaving the link whose words belong to `block`.
    pub fn leave_link(&mut self, block: &str) {
        if self
            .link_hover
            .as_ref()
            .is_some_and(|hover| hover.block == block)
        {
            self.link_over = false;
        }
    }

    /// Notes the pointer over the link address popover.
    pub fn set_link_pop_hover(&mut self, inside: bool) {
        self.link_pop_over = inside;

        if inside {
            self.link_pop_close = None;
        }
    }

    /// Hides the link address popover once neither the link nor the popover is hovered. Answers
    /// whether the view must redraw.
    pub fn settle_link_popover(&mut self, seconds: f64, tx: &mut rune::Tx) -> bool {
        if self.link_hover.is_none() {
            self.link_pop_close = None;
            self.link_pop_over = false;

            return false;
        }

        if self.linking.is_some() {
            self.link_hover = None;
            self.link_over = false;
            self.link_pop_over = false;
            self.link_pop_close = None;

            return true;
        }

        if self.link_over || self.link_pop_over {
            self.link_pop_close = None;

            return false;
        }

        match self.link_pop_close {
            Some(at) if seconds >= at => {
                self.link_hover = None;
                self.link_pop_over = false;
                self.link_pop_close = None;

                true
            }
            Some(at) => {
                tx.wake_after(Duration::from_secs_f64((at - seconds).max(0.0)));

                false
            }
            None => {
                self.link_pop_close = Some(seconds + LINK_HOVER_HOLD.as_secs_f64());
                tx.wake_after(LINK_HOVER_HOLD);

                false
            }
        }
    }

    /// Takes the link off the words the pointer rests on, keeping its label.
    pub fn delete_hovered_link(&mut self) -> bool {
        let Some(hover) = self.link_hover.take() else {
            return false;
        };

        self.link_over = false;
        self.link_pop_over = false;
        self.link_pop_close = None;

        let Some(block) = self.blocks.iter_mut().find(|block| block.id == hover.block) else {
            return false;
        };
        let text = block.edit.text.clone();
        let len = text.len();
        let (a, b) = (hover.raw.start.min(len), hover.raw.end.min(len));

        if a >= b {
            return false;
        }

        let Some(label) = text[a..b].strip_prefix('[').and_then(|one| {
            let close = one.find("](")?;

            Some(one[..close].to_string())
        }) else {
            return false;
        };

        let mut next = String::with_capacity(len - (b - a) + label.len());

        next.push_str(&text[..a]);
        next.push_str(&label);
        next.push_str(&text[b..]);
        block.edit.amend_text(next);

        let len = block.edit.text.len();
        let (anchor, focus) = (block.edit.anchor.min(len), block.edit.focus.min(len));

        block.edit.set_selection(anchor, focus);
        self.chosen.clear();
        self.menu_closed = true;
        self.menu_seen = self.selection_signature();

        true
    }

    /// Opens the link prompt for the link the pointer rests on, at `anchor`.
    pub fn edit_hovered_link(&mut self, anchor: Option<(f32, f32)>) -> bool {
        let Some(hover) = self.link_hover.take() else {
            return false;
        };

        self.link_over = false;
        self.link_pop_over = false;
        self.link_pop_close = None;
        self.chosen.clear();
        self.pending_focus = None;
        self.focused_block = None;
        self.menu_closed = true;
        let from_hover = Some(hover.rect);
        let _ = anchor;

        self.linking = Some(Linking {
            url: TextEdit::new(&hover.url),
            pieces: vec![Chosen {
                block: hover.block,
                from: hover.raw.start,
                to: hover.raw.end,
            }],
            anchor,
            from_hover,
            back: None,
        });

        true
    }

    /// Whether the next selection clear is the one left over from closing the link prompt.
    pub fn take_link_hold(&mut self) -> bool {
        std::mem::take(&mut self.link_hold)
    }

    /// Where the selection menu stands for the current selection, once it has been placed.
    pub fn menu_spot(&self) -> Option<(f32, f32)> {
        self.menu_spot.get()
    }

    /// Pins the selection menu at `(x, y)` for the current selection, so a mark that widens the
    /// words does not push the menu along.
    pub fn pin_menu(&self, x: f32, y: f32) {
        self.menu_spot.set(Some((x, y)));
    }

    /// Notes whether a press is still dragging the selection, so the menu waits for the release
    /// and then for its short delay.
    pub fn selection_dragged(&mut self, dragging: bool) {
        if dragging {
            self.menu_dragging = true;
        } else if self.menu_dragging {
            self.menu_dragging = false;
            self.menu_restart = true;
        }
    }

    /// Closes the slash when what was typed stops being a query, reopens the selection menu
    /// when a selection is new, and lets it stand once the selection has settled.
    pub fn settle_menus(&mut self, seconds: f64, tx: &mut rune::Tx) -> bool {
        let query = self.slash_query().to_string();

        if let Some(slash) = self.slash.as_mut()
            && slash.query != query
        {
            slash.query = query;
            slash.pick = 0;
        }

        if let Some(slash) = &self.slash {
            let gone = match self.blocks.iter().find(|block| block.id == slash.block) {
                Some(block) => {
                    let at = block.edit.focus.min(block.edit.text.len());

                    at <= slash.at
                        || slash.at >= block.edit.text.len()
                        || !block.edit.text[slash.at..].starts_with('/')
                        || self.slash_query().contains('\n')
                }
                None => true,
            };

            if gone {
                self.slash = None;
            }
        }

        let mut changed = false;

        // The link prompt keeps the formatting menu standing where it opened it.
        if self.linking.is_some() {
            return changed;
        }

        let now = self.selection_signature();

        if now != self.menu_seen {
            self.menu_seen = now;
            self.menu_closed = false;
            self.menu_blocks = false;
            self.trigger_hover = false;
            self.list_hover = false;
            self.block_list_close = None;
            self.menu_spot.set(None);
            self.menu_after = seconds + MENU_DELAY.as_secs_f64();

            if self.menu_ready {
                self.menu_ready = false;
                changed = true;
            }
        }

        if self.menu_dragging {
            self.menu_restart = false;
            self.menu_after = seconds + MENU_DELAY.as_secs_f64();

            if self.menu_ready {
                self.menu_ready = false;
                changed = true;
            }

            tx.wake_after(MENU_DELAY);

            return changed;
        }

        if self.menu_restart {
            self.menu_restart = false;
            self.menu_after = seconds + MENU_DELAY.as_secs_f64();

            if self.menu_ready {
                self.menu_ready = false;
                changed = true;
            }
        }

        if !self.has_selection() {
            return changed;
        }

        let ready = seconds >= self.menu_after;

        if ready != self.menu_ready {
            self.menu_ready = ready;
            changed = true;
        }

        if !ready {
            let left = (self.menu_after - seconds).max(0.0);
            tx.wake_after(Duration::from_secs_f64(left));
        }

        changed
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

    // The title takes a name the row came back with, unless the person is typing in it.
    fn follow_title(&mut self) {
        let held = self
            .open
            .clone()
            .and_then(|id| self.name_of(&Row::Document(id)));

        if let Some(name) = held
            && self.title.text == self.title_name
            && name != self.title_name
        {
            // A name that lands while the field holds the keyboard keeps it, and the whole name
            // stays taken, so the next keystroke replaces it.
            let typing = self.title.focused;

            self.title = TextEdit::new(&name);
            self.title.focused = typing;
            self.title_name = name;
            self.title_sent = None;

            if typing {
                let len = self.title.text.len();

                self.title.set_selection(0, len);
            }
        }
    }

    /// Saves the title's name, which is the name the tree, the tab and the search read. Called
    /// when the keyboard leaves the title field, and on Enter.
    pub fn commit_title(&mut self) {
        let Some(id) = self.open.clone() else {
            return;
        };

        if self.title.text.trim().is_empty() {
            // A document always has a name, so an emptied title goes back to the one it had.
            self.title = TextEdit::new(&self.title_name);

            return;
        }

        let name = self.title.text.trim().to_string();

        if name == self.title_name || self.title_sent.as_deref() == Some(name.as_str()) {
            return;
        }

        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();
        let typed = name.clone();

        self.title_sent = Some(name.clone());

        sync::runtime().spawn(async move {
            let result =
                sync::ask(async move { http::documents::rename(&base, &id, &typed).await }).await;

            screen.update_if(move |s, _| {
                // A slower answer for a name the person already changed again is dropped.
                if s.title_sent.as_deref() != Some(name.as_str()) {
                    return false;
                }

                match result {
                    Ok(_) => {
                        s.title_name = name;
                        s.title_sent = None;
                        s.fresh = None;
                        s.refresh();
                    }
                    Err(error) => {
                        s.fail(error);
                    }
                }

                true
            });
        });
    }

    /// Escape in the title takes back a document that was never named. The title holding the name
    /// the row came with is what "never named" means now.
    pub fn cancel_title(&mut self) {
        let Some(id) = self.open.clone() else {
            return;
        };
        let row = Row::Document(id.clone());

        if self.title.text.trim() != self.title_name
            || self.fresh.take().filter(|fresh| *fresh == row).is_none()
        {
            return;
        }

        self.open = None;
        self.delete_document(id);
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

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or(0)
}

// The step a run reports, as the code it puts in awareness. A code this build does not know
// reads as thinking, so a newer run never stands silent here. A write step names its place
// when the run reports one.
fn progress_message(code: &str, place: Option<&Place>) -> Message {
    let _ = place;

    match code {
        "insert_markdown" => Message::AgentWritingBlock,
        "replace_region" => Message::AgentRewritingBlock,
        "delete_region" => Message::AgentRemovingBlock,
        "read_document" => Message::AgentReadingDocument,
        "read_trello_card" => Message::AgentReadingCard,
        "list_trello_cards" => Message::AgentListingCards,
        "list_used_context" => Message::AgentCheckingSources,
        "edit_block" => Message::AgentEditingBlock,
        "lock_blocks" => Message::AgentLockingBlock,
        "unlock_blocks" => Message::AgentUnlockingBlock,
        _ => Message::AgentThinking,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_holds_half_a_second_then_fades_before_it_clears() {
        let mut mark = None;

        assert!(tick_mark(&mut mark, Some((0, Some("r1".to_string()))), 1.0));
        assert!(!tick_mark(&mut mark, None, 1.1));
        assert!(!tick_mark(&mut mark, None, 1.55));
        assert!(tick_mark(&mut mark, None, 1.61));

        let held = mark.as_ref().expect("the mark fades");

        assert_eq!(held.opacity, 1.0);
        assert!(tick_mark(&mut mark, None, 1.785));

        let fading = mark.as_ref().expect("the mark is still fading");

        assert!(
            (fading.opacity - 0.5).abs() < 0.01,
            "the mark stands at {} halfway through its fade",
            fading.opacity
        );

        assert!(tick_mark(&mut mark, None, 1.97));
        assert!(mark.is_none());
    }

    #[test]
    fn the_agent_bar_rises_then_falls_over_its_slide_time() {
        let mut bar = None;
        let live = Some(("You".to_string(), Message::AgentThinking));

        assert!(tick_bar(&mut bar, live.clone(), 0.0));
        assert!(tick_bar(&mut bar, live.clone(), 0.14));

        let rising = bar.as_ref().expect("the bar is rising");

        assert!(
            rising.progress > 0.5 && rising.progress < 1.0,
            "the bar stands at {} halfway up",
            rising.progress
        );

        assert!(tick_bar(&mut bar, live, 0.3));
        assert_eq!(bar.as_ref().map(|view| view.progress), Some(1.0));

        assert!(tick_bar(&mut bar, None, 0.31));
        assert!(tick_bar(&mut bar, None, 0.45));

        let falling = bar.as_ref().expect("the bar is falling");

        assert!(
            falling.progress > 0.0 && falling.progress < 1.0,
            "the bar stands at {} halfway down",
            falling.progress
        );

        assert!(tick_bar(&mut bar, None, 0.7));
        assert!(bar.is_none());
    }
}
