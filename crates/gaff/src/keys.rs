use rune::{Chord, KeyEvent, Keybind};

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

    /// The chord's own spelling, which Rune resolves per platform: `mod` is the command key on a
    /// Mac and control elsewhere, and `cmd` names Super instead.
    pub fn spec(self) -> &'static str {
        match self {
            Action::NewFolder => "mod+shift+n",
            Action::NewDocument => "mod+n",
            Action::Rename => "f2",
            Action::Delete => DELETE,
        }
    }

    pub fn chord(self) -> Chord {
        self.spec().parse().expect("a chord this app writes parses")
    }

    /// The key as the menu and a screen reader say it: "⇧⌘N" on a Mac, "Ctrl+Shift+N" elsewhere.
    pub fn printed(self) -> String {
        Keybind::new(self.spec()).label()
    }
}

// The key a Mac labels Delete, and the one Windows and Linux call Del.
const DELETE: &str = if cfg!(target_os = "macos") {
    "mod+backspace"
} else {
    "mod+delete"
};

/// The chord the gear prints and the window answers: what a person reads is what runs.
pub fn settings_chord() -> Chord {
    "mod+,".parse().expect("a chord this app writes parses")
}

/// Whether the key asks the window to undo the document's last block change.
pub fn undo(event: &KeyEvent) -> bool {
    event.edit_command() == Some('z') && !event.mods.shift
}

/// Whether the key asks the window to redo the document's last undone change.
pub fn redo(event: &KeyEvent) -> bool {
    (event.edit_command() == Some('z') && event.mods.shift)
        || (event.edit_command() == Some('y') && !cfg!(target_os = "macos"))
}

/// The action a key press takes, if any.
pub fn taken(event: &KeyEvent) -> Option<Action> {
    Action::ALL
        .into_iter()
        .find(|action| action.chord().matches(event))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Key, Mods};

    // The key a person presses for one action: its key, and the modifiers the chord names.
    fn press(action: Action) -> KeyEvent {
        press_chord(action.chord())
    }

    fn press_chord(chord: Chord) -> KeyEvent {
        use rune::{ChordKey, ChordMod, KeyPlatform};

        let mut mods = Mods::default();

        for modifier in chord.mods_on(KeyPlatform::current()) {
            match modifier {
                ChordMod::Primary => mods.cmd = true,
                ChordMod::Ctrl => mods.ctrl = true,
                ChordMod::Shift => mods.shift = true,
                ChordMod::Alt => mods.alt = true,
                _ => {}
            }
        }

        let key = match chord.key() {
            ChordKey::Char(ch) => Key::Command(ch),
            ChordKey::Function(n) => Key::Function(n),
            ChordKey::Backspace => Key::Backspace,
            ChordKey::Delete => Key::Delete,
            other => panic!("the chord names a key this test does not know: {other:?}"),
        };

        KeyEvent { key, mods }
    }

    // Every action answers its own chord, and no other action's chord.
    #[test]
    fn a_chord_names_one_action() {
        for action in Action::ALL {
            let event = press(action);
            let answered: Vec<Action> = Action::ALL
                .into_iter()
                .filter(|other| other.chord().matches(&event))
                .collect();

            assert_eq!(
                answered,
                vec![action],
                "{action:?} takes {} actions",
                answered.len()
            );
        }
    }

    #[test]
    fn a_chord_needs_its_own_modifier() {
        for action in Action::ALL {
            if action == Action::Rename {
                continue;
            }

            let mut bare = press(action);
            bare.mods = Mods::default();

            assert!(
                taken(&bare).is_none(),
                "a bare key names no action, but {action:?} answered it"
            );
        }
    }

    // An extra modifier changes the key's meaning, so the chord stands down.
    #[test]
    fn an_extra_modifier_stands_down() {
        for action in Action::ALL {
            let mut event = press(action);
            event.mods.alt = true;

            assert!(
                taken(&event).is_none(),
                "an extra modifier names no action, but {action:?} answered it"
            );
        }
    }

    // The gear's chord takes the comma with the modifier held, and a bare comma names nothing.
    #[test]
    fn the_settings_chord_needs_its_modifier() {
        let bare = KeyEvent {
            key: Key::Command(','),
            mods: Mods::default(),
        };

        assert!(settings_chord().matches(&press_chord(settings_chord())));
        assert!(
            !settings_chord().matches(&bare),
            "a bare comma opens no page"
        );
    }

    #[test]
    fn a_chord_prints_its_key() {
        let printed = Action::NewDocument.printed();

        assert!(!printed.is_empty());
        assert!(
            printed.to_lowercase().contains('n'),
            "the printed chord names its key: {printed}"
        );
    }
}
