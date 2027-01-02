use super::*;

// How long one reported step stands in the panel before the next takes its place.
const STATUS_HOLD: f64 = 0.65;
// How long the bar's step text rolls from the old step to the new one.
const STATUS_ROLL: f64 = 0.42;
// How long the wash holds after its step ends, then how long it fades over.
const MARK_LINGER: f64 = 0.5;
const MARK_FADE: f64 = 0.35;
// How long the agent bar takes to slide up from the window foot, or back down.
const BAR_SLIDE: f64 = 0.28;
// How long each dot phase of a status holds.
const DOT_STEP: f64 = 0.35;

/// The floating agent bar, with its slide progress from 0 below the window foot to 1 in place.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentBarView {
    name: String,
    step: Message,
    pub(super) progress: f32,
    from: f32,
    target: f32,
    started: f64,
}

/// One step the agent bar shows: the code and line for the block mark, and the agent's own status
/// line when it set one.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentStep {
    pub(super) code: String,
    pub(super) line: Option<usize>,
    pub(super) status: Option<String>,
}

impl AgentStep {
    pub(super) fn of(peer: &Peer) -> Self {
        let code = peer.progress.clone().unwrap_or_default();

        Self {
            line: if code.is_empty() { None } else { peer.block },
            code,
            status: peer.status.clone().filter(|text| !text.trim().is_empty()),
        }
    }

    pub(super) fn message(&self) -> Message {
        match self.status.as_deref() {
            Some(text) => Message::AgentStatus {
                text: text.to_string(),
            },
            None => progress_message(&self.code),
        }
    }
}

pub(super) fn dots_at(seconds: f64, since: f64) -> usize {
    (((seconds - since).max(0.0) / DOT_STEP).floor() as usize) % 4
}

fn ease_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

// Slides the bar in while an agent is present, and out again once it leaves.
pub(super) fn tick_bar(
    bar: &mut Option<AgentBarView>,
    live: Option<(String, Message)>,
    seconds: f64,
) -> bool {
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
    pub(super) opacity: f32,
}

// Moves the mark with the active write step, or holds then fades it out.
pub(super) fn tick_mark(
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

/// One block as the pane edits it; `raw_kind` keeps a kind this build cannot draw.
#[derive(Clone)]
pub struct LiveBlock {
    pub id: String,
    pub kind: Block,
    pub raw_kind: Option<String>,
    pub depth: u8,
    pub code_language: Option<String>,
    pub title: Option<String>,
    pub edit: TextEdit,
    pub region: Option<String>,
    pub owner: Option<String>,
    pub alt: Option<String>,
    pub width: Option<f32>,
}

impl LiveBlock {
    pub(super) fn set_kind(&mut self, kind: Block) {
        self.kind = kind;
        self.raw_kind = None;

        if kind != Block::Code {
            self.code_language = None;
            self.title = None;
        }
    }

    pub(super) fn is_heading(kind: Block) -> bool {
        matches!(kind, Block::Heading(_))
    }

    pub(super) fn holds_heading_space(kind: Block, text: &str) -> bool {
        Self::is_heading(kind) && text.is_empty()
    }

    pub(super) fn apply_stored(&mut self, stored: &StoredBlock) {
        let parsed = Block::from_name(&stored.kind);

        self.kind = parsed.unwrap_or(Block::Text);
        self.raw_kind = match parsed {
            Some(_) => None,
            None => Some(stored.kind.clone()),
        };
        self.depth = stored.depth.min(crate::screen::MAX_LIST_DEPTH);
        self.code_language = stored
            .code_language
            .clone()
            .filter(|_| parsed == Some(Block::Code));
        self.title = stored.title.clone().filter(|_| parsed == Some(Block::Code));
        self.region = stored.region.clone();
        self.owner = stored.owner.clone();
        self.alt = stored.alt.clone();
        self.width = stored.width.filter(|_| parsed == Some(Block::Image));

        let next = match self.kind {
            Block::Divider => String::new(),
            _ if Self::holds_heading_space(self.kind, &stored.text) => " ".to_string(),
            _ => stored.text.clone(),
        };

        if self.edit.text != next {
            let held = self.edit.focus;

            self.edit.replace_text(next.clone());
            self.edit.set_caret(held.min(next.len()));
        }
    }

    pub(super) fn from_stored(stored: &StoredBlock) -> LiveBlock {
        let mut block = LiveBlock {
            id: stored.id.clone(),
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
        };

        block.apply_stored(stored);
        block
    }

    pub(super) fn stored(&self) -> StoredBlock {
        let text = match self.kind {
            Block::Divider => String::new(),
            _ if Self::is_heading(self.kind) && self.edit.text == " " => String::new(),
            _ => self.edit.text.clone(),
        };

        StoredBlock {
            id: self.id.clone(),
            kind: self
                .raw_kind
                .clone()
                .unwrap_or_else(|| self.kind.name().to_string()),
            text,
            depth: self.depth.min(crate::screen::MAX_LIST_DEPTH),
            code_language: match self.kind {
                Block::Code => self.code_language.clone(),
                _ => None,
            },
            title: match self.kind {
                Block::Code => self.title.clone(),
                _ => None,
            },
            region: self.region.clone(),
            owner: self.owner.clone(),
            alt: self.alt.clone(),
            width: match self.kind {
                Block::Image => self.width,
                _ => None,
            },
        }
    }
}

/// One block's stretch of text covered by a cross-block selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub block: String,
    pub from: usize,
    pub to: usize,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or(0)
}

impl Screen {
    /// The agent working in the room and the step it is on.
    pub fn agent_progress(&self) -> Option<(String, Message)> {
        let peer = self.agent_peer()?;

        Some((self.peer_name(peer), AgentStep::of(peer).message()))
    }

    /// The step the panel shows, from the queue `tick_status` keeps.
    pub fn agent_status(&self) -> Option<Message> {
        self.shown_message()
    }

    /// Whether the wash marks this block.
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
    pub(super) fn active_mark(&self) -> Option<(usize, Option<String>)> {
        let (code, line) = match &self.status_shown {
            Some(step) => (step.code.as_str(), step.line),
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

    pub(super) fn shown_message(&self) -> Option<Message> {
        self.status_shown.as_ref().map(AgentStep::message)
    }

    pub fn status_wake(&self, seconds: f64) -> Option<Duration> {
        self.status_pending().then(|| {
            let left = (self.status_since + STATUS_HOLD - seconds).max(0.0);

            Duration::from_secs_f64(left)
        })
    }

    pub fn status_roll_wake(&self) -> Option<Duration> {
        let rolling = self.status_prev.is_some() && self.status_roll < 1.0;

        rolling.then(|| Duration::from_millis(16))
    }

    /// Queues arrived steps and advances the shown step once its hold ends.
    pub fn tick_status(&mut self, seconds: f64) -> bool {
        // Every agent state since the last tick, in order.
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

        let mut items: Vec<AgentStep> = arrived.iter().map(AgentStep::of).collect();

        if items.is_empty()
            && self.status_shown.is_none()
            && let Some(peer) = self.agent_peer()
        {
            items.push(AgentStep::of(peer));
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

        if after.is_some() {
            let dots = dots_at(seconds, self.status_since);

            if self.status_dots != dots {
                self.status_dots = dots;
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

    /// The bottom bar's name, step and slide progress, kept through its slide down.
    pub fn agent_bar(&self) -> Option<(String, Message, f32)> {
        let view = self.agent_bar_view.as_ref()?;

        Some((view.name.clone(), view.step.clone(), view.progress))
    }

    pub fn agent_status_prev(&self) -> Option<Message> {
        self.status_prev.clone()
    }

    pub fn dots_wake(&self, seconds: f64) -> Option<Duration> {
        self.shown_message().is_some().then(|| {
            let elapsed = (seconds - self.status_since).max(0.0);
            let left = DOT_STEP - (elapsed % DOT_STEP);
            Duration::from_secs_f64(left.max(0.01))
        })
    }

    pub(super) fn live_bar(&self) -> Option<(String, Message)> {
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

    pub(super) fn agent_peer(&self) -> Option<&Peer> {
        self.peers.iter().find(|peer| peer.agent)
    }

    pub(super) fn peer_name(&self, peer: &Peer) -> String {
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
    pub(super) fn holds_key(&self, id: &Option<AgentId>) -> bool {
        id.as_ref()
            .is_some_and(|id| self.agents.iter().any(|one| &one.id == id && one.has_key))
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
}
