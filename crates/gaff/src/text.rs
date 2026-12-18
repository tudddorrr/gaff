use std::borrow::Cow;

/// The brand stays the same in every locale, so it is not a [`Message`].
pub const BRAND: &str = "Gaff";

/// A sentence the app may show. The variant carries the values the sentence needs,
/// so the catalogue owns the word order and every plural rule.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    NewFolder,
    NewDocument,
    Rename,
    Delete,
    Cancel,
    Retry,
    Dismiss,
    EmptyList,
    PickDocument,
    Chat,
    Documents,
    Document,
    CloseTab {
        name: String,
    },
    NotSetUp,
    NotAvailable,
    DeleteTitle {
        name: String,
    },
    DeleteFolder,
    DeleteFolderDocuments {
        count: usize,
    },
    Irreversible,
    Reconnecting,
    RoomRefused,
    Settings,
    Search,
    SearchDocuments,
    NoMatch,
    Path {
        folders: Vec<String>,
    },
    Notifications,
    Back,
    Agents,
    Connectors,
    Trello,
    AddConnector,
    NoConnectorsYet,
    ConnectorsEmpty,
    Field(String),
    Step {
        number: usize,
        title: String,
    },
    NewConnector {
        service: String,
    },
    EditConnector {
        service: String,
    },
    Check,
    Checking,
    NeedApiKey,
    Edit,
    Checked,
    Refused {
        who: String,
        status: String,
    },
    Silent {
        who: String,
    },
    Remove,
    RemoveConnectorTitle {
        name: String,
    },
    NoConnector,
    NoAgent,
    Send,
    AskPlaceholder,
    Someone,
    FirstMessage,
    AgentBusy,
    AgentNotSetUp,
    AgentThinking,
    AgentThinkingWith {
        dots: usize,
    },
    AgentReadingDocument,
    AgentWritingBlock,
    AgentRewritingBlock,
    AgentRemovingBlock,
    AgentReadingCard,
    AgentListingCards,
    AgentCheckingSources,
    AgentEditingBlock,
    AgentLockingBlock,
    AgentUnlockingBlock,
    AgentWritingIn {
        place: String,
    },
    AgentRewritingIn {
        place: String,
    },
    AgentRemovingIn {
        place: String,
    },
    NoAgentYet,
    NoAgentsYet,
    NoAgentText,
    SetUpAgent,
    AddAgent,
    RemoveAgentTitle {
        name: String,
    },
    AgentMeta {
        model: String,
        effort: Option<String>,
    },
    NewAgent {
        provider: String,
    },
    EditAgent {
        provider: String,
    },
    Name,
    Instructions,
    Model,
    ChooseModel,
    SearchModels,
    ModelsUnread,
    Effort,
    Level(String),
    ModelDefault,
    ApiKey,
    Console,
    Save,
    ShowKey,
    HideKey,
    Required,
    NameHint,
    InstructionsHint,
    FolderCycle,
    NoDocument,
    NoFolder,
    TextBlock,
    MultipleTypes,
    Heading(usize),
    BulletedList,
    NumberedList,
    QuoteBlock,
    Code,
    TableBlock,
    ImageBlock,
    VideoBlock,
    BulletMark,
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Link,
    ClearFormatting,
    LinkPrompt,
    CopyLink,
    Apply,
    NoBlock,
    Title,
    Untitled,
    Failed,
    WithChord {
        message: Box<Message>,
        chord: String,
    },
}

fn fixed(value: &'static str) -> Cow<'static, str> {
    Cow::Borrowed(value)
}

// A level the catalog writes in lower case, as the row shows it: "high" is "High".
fn capitalise(level: &str) -> String {
    let mut letters = level.chars();

    match letters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + letters.as_str(),
        None => String::new(),
    }
}

/// The name a control reads out: its own message, and the chord it answers when it has one.
pub fn labelled(message: &Message, chord: Option<String>) -> String {
    match chord {
        Some(chord) => text(Message::WithChord {
            message: Box::new(message.clone()),
            chord,
        })
        .into_owned(),
        None => text(message.clone()).into_owned(),
    }
}

// English is the only locale, so every arm borrows a literal. A catalogue swaps the bodies.
pub fn text(message: Message) -> Cow<'static, str> {
    match message {
        Message::NewFolder => fixed("New folder"),
        Message::NewDocument => fixed("New document"),
        Message::Rename => fixed("Rename"),
        Message::Delete => fixed("Delete"),
        Message::Cancel => fixed("Cancel"),
        Message::Retry => fixed("Retry"),
        Message::Dismiss => fixed("Dismiss"),
        Message::EmptyList => fixed("Create your first document to get started"),
        Message::PickDocument => fixed("Pick a document from the sidebar"),
        Message::Chat => fixed("Chat"),
        Message::Documents => fixed("Documents"),
        Message::Document => fixed("Document"),
        Message::CloseTab { name } => Cow::Owned(format!("Close {name}")),
        Message::NotSetUp => fixed("Gaff is not set up on this device."),
        Message::NotAvailable => fixed("Gaff cannot reach the documents on this device."),
        Message::DeleteTitle { name } => Cow::Owned(format!("Delete “{name}”?")),
        Message::DeleteFolder => fixed("This also deletes the folders inside it."),
        Message::DeleteFolderDocuments { count } => Cow::Owned(match count {
            1 => "This also deletes 1 document.".to_string(),
            count => format!("This also deletes {count} documents."),
        }),
        Message::Irreversible => fixed("You cannot undo this."),
        Message::Reconnecting => fixed("Reconnecting..."),
        Message::RoomRefused => fixed("Gaff cannot open this document."),
        Message::Settings => fixed("Settings"),
        Message::Search => fixed("Search"),
        Message::SearchDocuments => fixed("Search documents"),
        Message::NoMatch => fixed("No document matches."),
        Message::Path { folders } => Cow::Owned(folders.join(" / ")),
        Message::Notifications => fixed("Notifications"),
        Message::Back => fixed("Back"),
        Message::Agents => fixed("Agents"),
        Message::Connectors => fixed("Connectors"),
        Message::Trello => fixed("Trello"),
        Message::AddConnector => fixed("Add connector"),
        Message::NoConnectorsYet => fixed("No connectors yet."),
        Message::ConnectorsEmpty => {
            fixed("An agent reads content from your connector sources. Keys stay on this device.")
        }
        Message::Field(label) => Cow::Owned(label),
        Message::Step { number, title } => Cow::Owned(format!("{number}. {title}")),
        Message::NewConnector { service } => Cow::Owned(format!("New {service} connector")),
        Message::EditConnector { service } => Cow::Owned(format!("Edit {service} connector")),
        Message::Check => fixed("Check"),
        Message::NeedApiKey => fixed("Add the API key first."),
        Message::Checking => fixed("Checking..."),
        Message::Edit => fixed("Edit"),
        Message::Checked => fixed("Connection successful"),
        Message::Refused { who, status } => {
            Cow::Owned(format!("{who} refused the check ({status})."))
        }
        // A check that got no answer at all shows only that, because the app cannot tell why.
        Message::Silent { who } => Cow::Owned(format!("{who} did not answer.")),
        Message::Remove => fixed("Remove"),
        Message::RemoveConnectorTitle { name } => Cow::Owned(format!("Remove “{name}”?")),
        Message::NoConnector => fixed("That connector is no longer available."),
        Message::NoAgent => fixed("That agent is no longer available."),
        Message::Send => fixed("Send"),
        Message::AskPlaceholder => fixed("Ask the agent"),
        Message::Someone => fixed("Someone"),
        Message::FirstMessage => fixed("Send your first message"),
        Message::AgentBusy => fixed("An agent is already working on this document."),
        Message::AgentNotSetUp => fixed("Set up your agent first."),
        Message::AgentThinking => fixed("Thinking..."),
        Message::AgentThinkingWith { dots } => Cow::Owned(format!("Thinking{}", ".".repeat(dots))),
        Message::AgentReadingDocument => fixed("Reading the document"),
        Message::AgentWritingBlock => fixed("Writing a block"),
        Message::AgentRewritingBlock => fixed("Rewriting a block"),
        Message::AgentRemovingBlock => fixed("Removing a block"),
        Message::AgentReadingCard => fixed("Reading a Trello card"),
        Message::AgentListingCards => fixed("Listing Trello cards"),
        Message::AgentCheckingSources => fixed("Checking the sources"),
        Message::AgentEditingBlock => fixed("Editing a block"),
        Message::AgentLockingBlock => fixed("Locking a block"),
        Message::AgentUnlockingBlock => fixed("Unlocking a block"),
        Message::AgentWritingIn { place } => {
            Cow::Owned(format!("Writing a block in \u{201c}{place}\u{201d}"))
        }
        Message::AgentRewritingIn { place } => {
            Cow::Owned(format!("Rewriting \u{201c}{place}\u{201d}"))
        }
        Message::AgentRemovingIn { place } => {
            Cow::Owned(format!("Removing \u{201c}{place}\u{201d}"))
        }
        Message::NoAgentYet => fixed("No agent yet"),
        Message::NoAgentsYet => fixed("No agents yet."),
        Message::AddAgent => fixed("Add agent"),
        Message::RemoveAgentTitle { name } => Cow::Owned(format!("Remove “{name}”?")),
        Message::AgentMeta { model, effort } => Cow::Owned(match effort {
            Some(effort) => format!("{model} · {}", text(Message::Level(effort))),
            None => model,
        }),
        Message::NewAgent { provider } => Cow::Owned(format!("New {provider} agent")),
        Message::EditAgent { provider } => Cow::Owned(format!("Edit {provider} agent")),
        Message::ChooseModel => fixed("Choose a model"),
        Message::SearchModels => fixed("Search models"),
        Message::ModelsUnread => fixed(
            "The model list could not be read. Check your connection, then open the form again.",
        ),
        Message::Effort => fixed("Effort"),
        Message::Level(level) => Cow::Owned(capitalise(&level)),
        Message::ModelDefault => fixed("Model default"),
        Message::Console => fixed("OpenCode Console"),
        Message::NoAgentText => fixed(
            "An agent reads this document and the tools you connect. Your key stays on this device.",
        ),
        Message::SetUpAgent => fixed("Set up an agent"),
        Message::Name => fixed("Name"),
        Message::Instructions => fixed("Instructions"),
        Message::Model => fixed("Model"),
        Message::ApiKey => fixed("API key"),
        Message::Save => fixed("Save"),
        Message::ShowKey => fixed("Show key"),
        Message::HideKey => fixed("Hide key"),
        Message::Required => fixed("This field is required."),
        Message::NameHint => fixed("gaffbot"),
        Message::InstructionsHint => {
            fixed("Teach your agent about gotchas or where specific context lives.")
        }
        Message::FolderCycle => fixed("A folder cannot go inside itself."),
        Message::NoDocument => fixed("That document is no longer available."),
        Message::NoFolder => fixed("That folder is no longer available."),
        Message::TextBlock => fixed("Text"),
        Message::MultipleTypes => fixed("Multiple types"),
        Message::Heading(level) => Cow::Owned(format!("Heading {level}")),
        Message::BulletedList => fixed("Bulleted list"),
        Message::NumberedList => fixed("Numbered list"),
        Message::QuoteBlock => fixed("Quote"),
        Message::Code => fixed("Code"),
        Message::TableBlock => fixed("Table"),
        Message::ImageBlock => fixed("Image"),
        Message::VideoBlock => fixed("Video"),
        Message::BulletMark => fixed("•"),
        Message::Bold => fixed("Bold"),
        Message::Italic => fixed("Italic"),
        Message::Underline => fixed("Underline"),
        Message::Strikethrough => fixed("Strikethrough"),
        Message::Link => fixed("Link"),
        Message::ClearFormatting => fixed("Clear formatting"),
        Message::LinkPrompt => fixed("Paste a link"),
        Message::CopyLink => fixed("Copy link"),
        Message::Apply => fixed("Apply"),
        Message::NoBlock => fixed("No block matches."),
        Message::Title => fixed("Title"),
        Message::Untitled => fixed("Untitled"),
        Message::Failed => fixed("Something went wrong."),
        Message::WithChord { message, chord } => {
            Cow::Owned(format!("{} ({chord})", text(*message)))
        }
    }
}
