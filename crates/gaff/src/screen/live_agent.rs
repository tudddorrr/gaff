use super::sync_status::progress_message;
use super::*;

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

// Moves the mark with the active write step, or holds it half a second and fades it over
// the fade time before clearing it.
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
    pub(super) fn from_stored(stored: &StoredBlock) -> LiveBlock {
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

    pub(super) fn stored(&self) -> StoredBlock {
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

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or(0)
}

impl Screen {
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
    pub(super) fn active_mark(&self) -> Option<(usize, Option<String>)> {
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

    pub(super) fn shown_message(&self) -> Option<Message> {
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

    pub(super) fn display_step(&self, step: &Message) -> Message {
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
