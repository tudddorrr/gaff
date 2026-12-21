use super::*;

impl Screen {
    pub(super) fn load_connectors(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };

        self.connector_load.request(base, |base| {
            sync::runtime().block_on(async { http::connector::list(&base).await.ok() })
        });
    }

    pub(super) fn fill_connectors(&mut self, loaded: Option<(Vec<Connector>, Vec<Service>)>) {
        let Some((connectors, services)) = loaded else {
            return;
        };

        // The page holds no dialog for a service this build does not know, so its rows stay out.
        self.services = services
            .into_iter()
            .filter(|service| service.id != Source::Other)
            .collect();
        self.connectors = connectors
            .into_iter()
            .filter(|connector| connector.source != Source::Other)
            .collect();
    }

    /// The services a row may be added for: the ones the server sends.
    pub fn services(&self) -> &[Service] {
        &self.services
    }

    /// The rows of one service, in the order the server listed them.
    pub fn connectors_of(&self, service: &Source) -> Vec<&Connector> {
        self.connectors
            .iter()
            .filter(|connector| connector.source == *service)
            .collect()
    }

    /// Opens the menu that names the services a row can be added for.
    pub fn start_adding(&mut self) {
        self.adding = true;
    }

    pub fn stop_adding(&mut self) {
        self.adding = false;
    }

    pub fn toggle_adding(&mut self) {
        self.adding = !self.adding;
    }

    /// Adds a row of the service and opens its dialog at once.
    pub fn add_connector(&mut self, source: Source) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();

        self.adding = false;

        sync::runtime().spawn(async move {
            let created =
                sync::ask(async move { http::connector::create(&base, source).await }).await;

            screen.update_if(|s, _| {
                match created {
                    Ok(connector) => {
                        let id = connector.id.clone();

                        s.connectors.push(connector);
                        s.open_edit(&id);
                    }
                    Err(error) => s.fail_at(Where::Form, error),
                }

                true
            });
        });
    }

    pub fn open_edit(&mut self, id: &ConnectorId) {
        let Some(connector) = self.connectors.iter().find(|one| &one.id == id) else {
            return;
        };
        let Some(service) = self
            .services
            .iter()
            .find(|service| service.id == connector.source)
        else {
            return;
        };

        self.edit_gen += 1;
        self.edit = Some(Edit::new(connector, service));
    }

    /// A step's link, from the open dialog and the boxes as they stand.
    pub fn link(&self, href: &str) -> Option<String> {
        self.edit.as_ref().and_then(|edit| edit.link(href))
    }

    /// Says which box stands empty before a service's page can open.
    pub fn need_api_key(&mut self) {
        self.notice = Some(Notice {
            at: Where::Form,
            text: text::text(Message::NeedApiKey).into_owned(),
            retry: None,
        });
    }

    pub fn cancel_edit(&mut self) {
        // A row stored without a name was never saved, so cancel removes it.
        if let Some(edit) = self.edit.take()
            && self
                .connectors
                .iter()
                .any(|one| one.id == edit.id && one.name.is_empty())
        {
            self.delete_connector(edit.id);
        }
    }

    pub fn save_edit(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let Some(edit) = self.edit.clone() else {
            return;
        };
        let name = edit.name.text.trim().to_string();

        // The name is what a person calls the account, so the row cannot stand without one.
        if name.is_empty() {
            if let Some(open) = self.edit.as_mut() {
                open.unnamed = true;
            }

            return;
        }

        let values = edit.values();
        let id = edit.id.clone();
        let guard = id.clone();
        let generation = self.edit_gen;
        let screen = self.handle();

        sync::runtime().spawn(async move {
            let saved =
                sync::ask(async move { http::connector::save(&base, &id, &name, &values).await })
                    .await;

            screen.update_if(move |s, _| {
                if s.edit_gen != generation || s.edit.as_ref().map(|open| &open.id) != Some(&guard)
                {
                    return false;
                }

                match saved {
                    Ok(connector) => {
                        s.edit = None;
                        s.edit_gen += 1;

                        match s.connectors.iter_mut().find(|one| one.id == connector.id) {
                            Some(held) => *held = connector,
                            None => s.connectors.push(connector),
                        }
                    }
                    Err(error) => s.fail_at(Where::Form, error),
                }

                true
            });
        });
    }

    /// Asks the service whether the boxes answer, before anything is saved.
    pub fn check_edit(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let Some(edit) = self.edit.clone() else {
            return;
        };

        if let Some(open) = self.edit.as_mut() {
            open.checking = true;
            open.result = None;
        }

        let values = edit.values();
        let id = edit.id.clone();
        let guard = id.clone();
        let generation = self.edit_gen;
        let screen = self.handle();

        sync::runtime().spawn(async move {
            let answer =
                sync::ask(async move { http::connector::test(&base, &id, &values).await }).await;

            screen.update_if(move |s, _| {
                if s.edit_gen != generation || s.edit.as_ref().map(|open| &open.id) != Some(&guard)
                {
                    return false;
                }

                if let Some(open) = s.edit.as_mut() {
                    open.checking = false;
                    open.result = Some(answer);
                }

                true
            });
        });
    }

    /// Asks before a key goes, because a pasted token is not something a person keeps a copy of.
    pub fn ask_remove_connector(&mut self, id: ConnectorId) {
        let Some(connector) = self.connectors.iter().find(|one| one.id == id) else {
            return;
        };
        // A row added and not yet named still has to be removable, so it goes by its service.
        let name = match connector.name.trim() {
            "" => self
                .services
                .iter()
                .find(|service| service.id == connector.source)
                .map(|service| service.label.clone())
                .unwrap_or_else(|| text::text(Message::Trello).into_owned()),
            typed => typed.to_string(),
        };
        let title = text::text(Message::RemoveConnectorTitle { name }).into_owned();

        self.confirm = Some(Confirm {
            act: Act::Connector(id),
            title,
            detail: None,
            verb: Message::Remove,
        });
    }

    pub(super) fn delete_connector(&mut self, id: ConnectorId) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();
        let gone_id = id.clone();

        sync::runtime().spawn(async move {
            let gone =
                sync::ask(async move { http::connector::remove(&base, &gone_id).await }).await;

            screen.update_if(move |s, _| {
                match gone {
                    Ok(()) => s.connectors.retain(|one| one.id != id),
                    Err(error) => s.fail_at(Where::Form, error),
                }

                true
            });
        });
    }
}
