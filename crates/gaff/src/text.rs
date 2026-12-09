use std::borrow::Cow;

/// The brand stays the same in every locale, so it is not a [`Message`].
pub const BRAND: &str = "gaff";

/// A sentence the app may show. The variant carries the values the sentence needs,
/// so the catalogue owns the word order and every plural rule.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    NewFolder,
    NewDocument,
    CollapseAll,
    Rename,
    Delete,
    Cancel,
    Retry,
    Dismiss,
    EmptyList,
    PickDocument,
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
    Chat,
    Settings,
    Back,
    Appearance,
    Agents,
    OpensOn,
    Editor,
    Preview,
    Send,
    AskPlaceholder,
    AskNeedsDocument,
    Someone,
    FirstMessage,
    AgentBusy,
    AgentNotSetUp,
    Name,
    Instructions,
    Model,
    BaseUrl,
    ApiKey,
    Save,
    KeyStored,
    KeyMissing,
    KeyOnDevice,
    FolderCycle,
    Missing,
    Failed,
    WithChord {
        message: Box<Message>,
        chord: &'static str,
    },
}

fn fixed(value: &'static str) -> Cow<'static, str> {
    Cow::Borrowed(value)
}

// English is the only locale, so every arm borrows a literal. A catalogue swaps the bodies.
pub fn text(message: Message) -> Cow<'static, str> {
    match message {
        Message::NewFolder => fixed("New folder"),
        Message::NewDocument => fixed("New document"),
        Message::CollapseAll => fixed("Collapse all"),
        Message::Rename => fixed("Rename"),
        Message::Delete => fixed("Delete"),
        Message::Cancel => fixed("Cancel"),
        Message::Retry => fixed("Retry"),
        Message::Dismiss => fixed("Dismiss"),
        Message::EmptyList => fixed("No documents yet"),
        Message::PickDocument => fixed("Pick a document from the sidebar"),
        Message::NotSetUp => fixed("gaff is not set up on this device."),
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
        Message::Chat => fixed("Chat"),
        Message::Settings => fixed("Settings"),
        Message::Back => fixed("Back"),
        Message::Appearance => fixed("Appearance"),
        Message::Agents => fixed("Agents"),
        Message::OpensOn => fixed("The window opens on"),
        Message::Editor => fixed("Editor"),
        Message::Preview => fixed("Preview"),
        Message::Send => fixed("Send"),
        Message::AskPlaceholder => fixed("Ask the agent"),
        Message::AskNeedsDocument => fixed("Open a document to ask the agent."),
        Message::Someone => fixed("Someone"),
        Message::FirstMessage => fixed("Send your first message"),
        Message::AgentBusy => fixed("An agent is already working on this document."),
        Message::AgentNotSetUp => fixed("Set up your agent first."),
        Message::Name => fixed("Name"),
        Message::Instructions => fixed("Instructions"),
        Message::Model => fixed("Model"),
        Message::BaseUrl => fixed("Base URL"),
        Message::ApiKey => fixed("API key"),
        Message::Save => fixed("Save"),
        Message::KeyStored => fixed("A key is stored on this device."),
        Message::KeyMissing => fixed("No key yet."),
        Message::KeyOnDevice => fixed("The key stays on this device."),
        Message::FolderCycle => fixed("A folder cannot go inside itself."),
        Message::Missing => fixed("That document or folder is gone."),
        Message::Failed => fixed("Something went wrong. Please try again."),
        Message::WithChord { message, chord } => {
            Cow::Owned(format!("{} ({chord})", text(*message)))
        }
    }
}
