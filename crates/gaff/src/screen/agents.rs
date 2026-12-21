use super::*;

impl Screen {
    pub(super) fn load_agents(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };

        self.agent_load.request(base, |base| {
            sync::runtime().block_on(async { http::agent::list(&base).await.ok() })
        });
    }

    pub(super) fn fill_agents(&mut self, listed: Option<http::agent::Listed>) {
        let Some(listed) = listed else {
            return;
        };

        self.agents = listed.agents;
        self.providers = listed.providers;
    }

    /// Reads the catalog when a form opens, so the window never waits on it at boot.
    pub(super) fn load_models(&mut self, provider: &str) {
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
        self.form_gen += 1;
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
        self.form_gen += 1;
        self.form = Some(form);
        self.load_models(&provider);
        self.load_key(id.clone());
    }

    // A key the device holds comes back only for this page, and only while the box stands empty.
    pub(super) fn load_key(&mut self, id: AgentId) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();
        let generation = self.form_gen;
        let asked = id.clone();

        sync::runtime().spawn(async move {
            let key = sync::ask(async move { http::agent::device_key(&base, &asked).await }).await;

            screen.update_if(move |s, _| {
                let Ok(key) = key else {
                    return false;
                };
                if s.form_gen != generation {
                    return false;
                }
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
        self.form_gen += 1;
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

    // A chosen model opens on no level, so the run sends the model's own default.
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
        let generation = self.form_gen;
        let guard = id.clone();

        sync::runtime().spawn(async move {
            let key = (!key.is_empty()).then_some(key);
            let answer = sync::ask(async move {
                http::agent::test(&base, id.as_ref(), &provider, &model, key.as_deref()).await
            })
            .await;

            screen.update_if(move |s, _| {
                if s.form_gen != generation
                    || s.form.as_ref().and_then(|form| form.id.as_ref()) != guard.as_ref()
                {
                    return false;
                }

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

        // The form shows what stands missing and sends nothing until it stands.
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
        let generation = self.form_gen;
        let guard = id.clone();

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

            screen.update_if(move |s, _| {
                if s.form_gen != generation
                    || s.form.as_ref().and_then(|form| form.id.as_ref()) != guard.as_ref()
                {
                    return false;
                }

                match saved {
                    Ok(agent) => {
                        s.form = None;
                        s.form_gen += 1;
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

    pub(super) fn delete_agent(&mut self, id: AgentId) {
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
}
