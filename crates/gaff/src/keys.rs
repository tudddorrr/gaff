use rune::{Chord, HelpKey, KeyEvent, KeyPlatform};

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
        parse(self.spec())
    }

    /// The key as the menu and a screen reader say it: "⇧⌘N" on a Mac, "Ctrl+Shift+N" elsewhere.
    pub fn printed(self) -> String {
        self.chord().label()
    }
}

// The key a Mac labels Delete, and the one Windows and Linux call Del.
const DELETE: &str = if cfg!(target_os = "macos") {
    "mod+backspace"
} else {
    "mod+delete"
};

fn parse(spec: &str) -> Chord {
    spec.parse().expect("a chord this app writes parses")
}

/// One tab action, with the chord that runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabAction {
    Close,
    Reopen,
}

impl TabAction {
    pub const ALL: [TabAction; 2] = [TabAction::Close, TabAction::Reopen];

    pub fn spec(self) -> &'static str {
        match self {
            TabAction::Close => "mod+w",
            TabAction::Reopen => "mod+shift+t",
        }
    }

    pub fn chord(self) -> Chord {
        parse(self.spec())
    }

    pub fn printed(self) -> String {
        self.chord().label()
    }
}

/// The keycaps for a chord, with the modifier glyphs Rune draws itself.
pub fn keycaps(chord: Chord) -> Vec<HelpKey> {
    chord
        .keycaps_on(KeyPlatform::current())
        .into_iter()
        .map(|cap| match HelpKey::modifier_icon(&cap) {
            Some(icon) => HelpKey::icon(icon, cap),
            None => HelpKey::text(cap),
        })
        .collect()
}

/// The chord the gear prints and the window answers: what a person reads is what runs.
pub fn settings_chord() -> Chord {
    parse("mod+,")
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

/// The tab action a key press takes, if any.
pub fn tab_action(event: &KeyEvent) -> Option<TabAction> {
    TabAction::ALL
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

    fn named(each: impl Iterator<Item = (&'static str, Chord)>) -> Vec<(&'static str, Chord)> {
        each.collect()
    }

    fn assert_one_chord(each: &[(&str, Chord)]) {
        for (name, chord) in each {
            let event = press_chord(*chord);
            let answered: Vec<&str> = each
                .iter()
                .filter(|(_, other)| other.matches(&event))
                .map(|(name, _)| *name)
                .collect();

            assert_eq!(
                answered,
                vec![*name],
                "{name} takes {} chords",
                answered.len()
            );
        }
    }

    fn assert_bare_is_ignored(each: &[(&str, Chord)], answers: impl Fn(&KeyEvent) -> bool) {
        for (name, chord) in each {
            let mut bare = press_chord(*chord);
            bare.mods = Mods::default();

            assert!(
                !answers(&bare),
                "a bare key names no action, but {name} answered it"
            );
        }
    }

    // Every action answers its own chord, and no other action's chord.
    #[test]
    fn a_chord_names_one_action() {
        assert_one_chord(&named(
            Action::ALL
                .into_iter()
                .map(|action| (action.spec(), action.chord())),
        ));
    }

    #[test]
    fn a_chord_needs_its_own_modifier() {
        let each = named(
            Action::ALL
                .into_iter()
                .filter(|action| *action != Action::Rename)
                .map(|action| (action.spec(), action.chord())),
        );

        assert_bare_is_ignored(&each, |event| taken(event).is_some());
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

    #[test]
    fn each_tab_chord_names_one_tab_action() {
        assert_one_chord(&named(
            TabAction::ALL
                .into_iter()
                .map(|action| (action.spec(), action.chord())),
        ));
    }

    #[test]
    fn a_tab_chord_needs_its_modifier() {
        let each = named(
            TabAction::ALL
                .into_iter()
                .map(|action| (action.spec(), action.chord())),
        );

        assert_bare_is_ignored(&each, |event| tab_action(event).is_some());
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
