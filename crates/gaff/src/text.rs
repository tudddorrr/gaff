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
    ConnectorChecked,
    ConnectorRefused {
        service: String,
        status: String,
    },
    ConnectorUnreachable,
    Remove,
    RemoveConnectorTitle {
        name: String,
    },
    NoConnector,
    Send,
    AskPlaceholder,
    Someone,
    FirstMessage,
    AgentBusy,
    AgentNotSetUp,
    NoAgentYet,
    NoAgentText,
    SetUpAgent,
    Name,
    Instructions,
    Model,
    BaseUrl,
    ApiKey,
    Save,
    ShowKey,
    HideKey,
    Required,
    NameHint,
    InstructionsHint,
    ModelHint,
    BaseUrlHint,
    FolderCycle,
    NotUrl,
    NoDocument,
    NoFolder,
    Failed,
    WithChord {
        message: Box<Message>,
        chord: String,
    },
}

fn fixed(value: &'static str) -> Cow<'static, str> {
    Cow::Borrowed(value)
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
        Message::NotAvailable => fixed("The documents on this device are not available."),
        Message::DeleteTitle { name } => Cow::Owned(format!("Delete “{name}”?")),
        Message::DeleteFolder => fixed("This folder and the folders inside it will be deleted."),
        Message::DeleteFolderDocuments { count } => Cow::Owned(match count {
            1 => "1 document will be deleted.".to_string(),
            count => format!("{count} documents will be deleted."),
        }),
        Message::Irreversible => fixed("You cannot undo this."),
        Message::Reconnecting => fixed("Reconnecting..."),
        Message::RoomRefused => fixed("Cannot open this document."),
        Message::Settings => fixed("Settings"),
        Message::Search => fixed("Search"),
        Message::SearchDocuments => fixed("Search documents"),
        Message::NoMatch => fixed("No document matches."),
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
        Message::ConnectorChecked => fixed("Connection successful"),
        Message::ConnectorRefused { service, status } => {
            Cow::Owned(format!("{service} refused it ({status})."))
        }
        Message::ConnectorUnreachable => fixed("Nothing answered. Check your connection."),
        Message::Remove => fixed("Remove"),
        Message::RemoveConnectorTitle { name } => Cow::Owned(format!("Remove “{name}”?")),
        Message::NoConnector => fixed("That connector is no longer available."),
        Message::Send => fixed("Send"),
        Message::AskPlaceholder => fixed("Ask the agent"),
        Message::Someone => fixed("Someone"),
        Message::FirstMessage => fixed("Send your first message"),
        Message::AgentBusy => fixed("An agent is already working on this document."),
        Message::AgentNotSetUp => fixed("Set up your agent first."),
        Message::NoAgentYet => fixed("No agent yet"),
        Message::NoAgentText => fixed(
            "An agent reads this document and the tools you connect. Your key stays on this device.",
        ),
        Message::SetUpAgent => fixed("Set up an agent"),
        Message::Name => fixed("Name"),
        Message::Instructions => fixed("Instructions"),
        Message::Model => fixed("Model"),
        Message::BaseUrl => fixed("Base URL"),
        Message::ApiKey => fixed("API key"),
        Message::Save => fixed("Save"),
        Message::ShowKey => fixed("Show key"),
        Message::HideKey => fixed("Hide key"),
        Message::Required => fixed("This field is required."),
        Message::NameHint => fixed("gaffbot"),
        Message::InstructionsHint => {
            fixed("Teach your agent about gotchas or where specific context lives.")
        }
        Message::ModelHint => fixed("your-model-1.0"),
        Message::BaseUrlHint => fixed("https://api.yourprovider.com"),
        Message::FolderCycle => fixed("A folder cannot go inside itself."),
        Message::NotUrl => fixed("Please provide a valid URL."),
        Message::NoDocument => fixed("That document is no longer available."),
        Message::NoFolder => fixed("That folder is no longer available."),
        Message::Failed => fixed("Something went wrong."),
        Message::WithChord { message, chord } => {
            Cow::Owned(format!("{} ({chord})", text(*message)))
        }
    }
}
