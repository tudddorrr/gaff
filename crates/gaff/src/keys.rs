use freya::prelude::{Event, Key, KeyboardEventData, Modifiers, NamedKey};

/// One thing the row menu offers, with the chord that runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    NewFolder,
    NewDocument,
    Rename,
    Delete,
}

impl Action {
    // Every action, in the order the menu draws them, so a key press has one table to read.
    pub const ALL: [Action; 4] = [
        Action::NewFolder,
        Action::NewDocument,
        Action::Rename,
        Action::Delete,
    ];

    pub fn chord(self) -> Chord {
        match self {
            Action::NewFolder => Chord {
                modifiers: MODIFIER | Modifiers::SHIFT,
                key: Key::Character(NEW.into()),
                glyph: NEW_FOLDER_GLYPH,
            },
            Action::NewDocument => Chord {
                modifiers: MODIFIER,
                key: Key::Character(NEW.into()),
                glyph: NEW_DOCUMENT_GLYPH,
            },
            Action::Rename => Chord {
                modifiers: Modifiers::empty(),
                key: Key::Named(NamedKey::F2),
                glyph: RENAME_GLYPH,
            },
            Action::Delete => Chord {
                modifiers: MODIFIER,
                key: Key::Named(DELETE_KEY),
                glyph: DELETE_GLYPH,
            },
        }
    }
}

/// A field hands a chord to the window before it types the letter, so a chord runs wherever the caret sits.
pub fn hands_over(event: Event<KeyboardEventData>) -> bool {
    !Action::ALL
        .into_iter()
        .any(|action| action.chord().holds(&event.key, event.modifiers))
}

/// The modifier, the key and the printed glyph of one chord, kept together so a signpost cannot drift from its key.
pub struct Chord {
    pub modifiers: Modifiers,
    pub key: Key,
    pub glyph: &'static str,
}

impl Chord {
    /// Holds on exactly its own modifiers, so an extra key never runs it by accident.
    pub fn holds(&self, key: &Key, modifiers: Modifiers) -> bool {
        same_key(&self.key, key) && modifiers.intersection(MEANINGFUL) == self.modifiers
    }
}

// The modifiers that change what a key means. Caps lock and the like say nothing about a chord.
const MEANINGFUL: Modifiers = Modifiers::CONTROL
    .union(Modifiers::META)
    .union(Modifiers::ALT)
    .union(Modifiers::SHIFT);

// A held shift hands over "N" where the chord names "n", and the key stays the same.
fn same_key(wanted: &Key, key: &Key) -> bool {
    match (wanted, key) {
        (Key::Character(wanted), Key::Character(key)) => wanted.eq_ignore_ascii_case(key),
        (wanted, key) => wanted == key,
    }
}

// The command key on a Mac, the control key elsewhere.
const MODIFIER: Modifiers = if cfg!(target_os = "macos") {
    Modifiers::META
} else {
    Modifiers::CONTROL
};

// The key a Mac labels Delete, and the one Windows and Linux call Del.
const DELETE_KEY: NamedKey = if cfg!(target_os = "macos") {
    NamedKey::Backspace
} else {
    NamedKey::Delete
};

const NEW: &str = "n";

const NEW_FOLDER_GLYPH: &str = if cfg!(target_os = "macos") {
    "⌘⇧N"
} else {
    "Ctrl+Shift+N"
};

const NEW_DOCUMENT_GLYPH: &str = if cfg!(target_os = "macos") {
    "⌘N"
} else {
    "Ctrl+N"
};

const RENAME_GLYPH: &str = "F2";

const DELETE_GLYPH: &str = if cfg!(target_os = "macos") {
    "⌘⌫"
} else {
    "Ctrl+Del"
};

#[cfg(test)]
mod tests {
    use super::*;

    fn press(action: Action) -> (Key, Modifiers) {
        let chord = action.chord();

        (chord.key, chord.modifiers)
    }

    // Every action answers its own chord, and no other action's chord.
    #[test]
    fn a_chord_names_one_action() {
        for action in Action::ALL {
            let (key, modifiers) = press(action);
            let taken: Vec<Action> = Action::ALL
                .into_iter()
                .filter(|other| other.chord().holds(&key, modifiers))
                .collect();

            assert_eq!(
                taken,
                vec![action],
                "{action:?} takes {} actions",
                taken.len()
            );
        }
    }

    #[test]
    fn a_chord_needs_its_own_modifier() {
        let (key, _) = press(Action::NewDocument);

        assert!(!Action::NewDocument.chord().holds(&key, Modifiers::empty()));
        assert!(!Action::NewDocument.chord().holds(&key, Modifiers::SHIFT));
    }

    // A shift hands over a capital letter, and the maker still answers.
    #[test]
    fn a_maker_takes_the_shifted_letter() {
        let shift = MODIFIER | Modifiers::SHIFT;

        assert!(
            Action::NewFolder
                .chord()
                .holds(&Key::Character(NEW.into()), shift)
        );
        assert!(
            Action::NewFolder
                .chord()
                .holds(&Key::Character("N".into()), shift)
        );
        assert!(
            !Action::NewDocument
                .chord()
                .holds(&Key::Character("N".into()), shift)
        );
    }

    // An extra modifier changes the key's meaning, so the chord stands down.
    #[test]
    fn an_extra_modifier_stands_down() {
        let (key, modifiers) = press(Action::NewDocument);

        assert!(
            !Action::NewDocument
                .chord()
                .holds(&key, modifiers | Modifiers::ALT)
        );
    }

    #[test]
    fn a_bare_key_names_nothing() {
        let (key, _) = press(Action::Delete);

        assert!(!Action::Delete.chord().holds(&key, Modifiers::empty()));
        assert!(!Action::Delete.chord().holds(&key, Modifiers::SHIFT));
    }
}
