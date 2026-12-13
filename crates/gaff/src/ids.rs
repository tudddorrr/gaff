use std::fmt;
use std::marker::PhantomData;
use std::str::FromStr;

pub trait Kind {
    const NAME: &'static str;
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Id<K> {
    raw: String,
    kind: PhantomData<K>,
}

#[derive(Debug)]
pub struct InvalidId;

impl fmt::Display for InvalidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a uuid")
    }
}

impl std::error::Error for InvalidId {}

impl<K: Kind> Id<K> {
    pub fn new(raw: impl Into<String>) -> Self {
        Self {
            raw: raw.into(),
            kind: PhantomData,
        }
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }
}

impl<K: Kind> fmt::Debug for Id<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}(\"{}\")", K::NAME, self.raw)
    }
}

impl<K: Kind> fmt::Display for Id<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

impl<'de, K: Kind> serde::Deserialize<'de> for Id<K> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = <String as serde::Deserialize>::deserialize(deserializer)?;

        raw.parse().map_err(serde::de::Error::custom)
    }
}

impl<K: Kind> serde::Serialize for Id<K> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.raw)
    }
}

impl<K: Kind> FromStr for Id<K> {
    type Err = InvalidId;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if !is_uuid(s) {
            return Err(InvalidId);
        }

        Ok(Self::new(s))
    }
}

fn is_uuid(s: &str) -> bool {
    if s.len() != 36 {
        return false;
    }

    s.bytes().enumerate().all(|(i, b)| match i {
        8 | 13 | 18 | 23 => b == b'-',
        _ => b.is_ascii_hexdigit(),
    })
}

macro_rules! kind {
    ($($name:ident),* $(,)?) => {
        $(
            #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
            pub enum $name {}

            impl Kind for $name {
                const NAME: &'static str = stringify!($name);
            }
        )*
    };
}

kind! {
    User,
    Workspace,
    Folder,
    Document,
    Comment,
    Connector,
    AgentProfile,
    ContextItem,
    EditContext,
}

pub type UserId = Id<User>;
pub type WorkspaceId = Id<Workspace>;
pub type FolderId = Id<Folder>;
pub type DocumentId = Id<Document>;
pub type CommentId = Id<Comment>;
pub type ConnectorId = Id<Connector>;
pub type AgentProfileId = Id<AgentProfile>;
pub type ContextItemId = Id<ContextItem>;
pub type EditContextId = Id<EditContext>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_rejects() {
        let raw = "0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11";
        let id: FolderId = raw.parse().unwrap();

        assert_eq!(id.as_str(), raw);
        assert_eq!(id.to_string(), raw);
        assert_eq!(format!("{id:?}"), format!("Folder(\"{raw}\")"));

        assert!("".parse::<FolderId>().is_err());
        assert!(
            "0b8f8f1e3a634b399a1e2b0b2b5f0d11"
                .parse::<FolderId>()
                .is_err()
        );
        assert!(
            "0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0dzz"
                .parse::<FolderId>()
                .is_err()
        );
        assert!(
            "0b8f8f1e_3a63-4b39-9a1e-2b0b2b5f0d11"
                .parse::<FolderId>()
                .is_err()
        );
    }
}
