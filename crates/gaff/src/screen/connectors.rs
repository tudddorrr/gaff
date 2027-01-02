use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use rune::Tx;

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

        self.edit_stop.store(true, Ordering::Relaxed);
        self.edit_stop = Arc::new(AtomicBool::new(false));
        self.edit_gen += 1;
        self.edit = Some(Edit::new(connector, service));
    }

    pub(super) fn close_edit(&mut self) {
        self.edit_stop.store(true, Ordering::Relaxed);
        self.edit = None;
    }

    pub fn cancel_edit(&mut self) {
        self.edit_stop.store(true, Ordering::Relaxed);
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

        // Save stands disabled until Connect finishes, so this only guards a press that raced it.
        if !edit.connected {
            return;
        }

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
                        s.edit_stop.store(true, Ordering::Relaxed);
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

    /// The Connect press: asks the server what it needs, starts a browser sign-in when it asks
    /// for one, and stands the token box when it asks for a token. Save waits on this answering.
    pub fn connect_edit(&mut self) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let Some(edit) = self.edit.clone() else {
            return;
        };

        if edit.connecting {
            return;
        }

        // A token box the server asked for cannot go out empty, so the line under it says so.
        if edit.wants_token && edit.token.text.trim().is_empty() {
            if let Some(open) = self.edit.as_mut() {
                open.result = Some(Check::Refused {
                    status: String::new(),
                    field: Some("token".to_string()),
                    reconnect: false,
                });
            }

            return;
        }

        if let Some(open) = self.edit.as_mut() {
            open.connecting = true;
            open.result = None;
        }

        let values = edit.values();
        let id = edit.id.clone();
        let guard = id.clone();
        let generation = self.edit_gen;
        let stop = self.edit_stop.clone();
        let screen = self.handle();

        sync::runtime().spawn(async move {
            let probe_base = base.clone();
            let probe_id = id.clone();
            let probe_values = values.clone();
            let first = sync::ask(async move {
                http::connector::test(&probe_base, &probe_id, &probe_values).await
            })
            .await;

            if stop.load(Ordering::Relaxed) {
                return;
            }

            // A server that wants a token stands its box, and the person fills it and presses
            // Connect again.
            if matches!(first, Check::Token { .. }) {
                finish(&screen, generation, &guard, first, false);

                return;
            }

            let sign_in = matches!(first, Check::SignIn)
                || matches!(
                    first,
                    Check::Refused {
                        reconnect: true,
                        ..
                    }
                );

            if !sign_in {
                let done = matches!(first, Check::Ok);

                finish(&screen, generation, &guard, first, done);

                return;
            }

            let start_base = base.clone();
            let start_id = id.clone();
            let start_values = values.clone();
            let start = sync::ask(async move {
                http::connector::authorize(&start_base, &start_id, &start_values).await
            })
            .await;

            if stop.load(Ordering::Relaxed) {
                return;
            }

            let url = match start {
                Ok(url) => url,
                Err(error) => {
                    let stopped = guard.clone();

                    screen.update_if(move |s: &mut Screen, _| {
                        if s.edit_gen != generation
                            || s.edit.as_ref().map(|open| &open.id) != Some(&stopped)
                        {
                            return false;
                        }

                        if let Some(open) = s.edit.as_mut() {
                            open.connecting = false;
                        }

                        s.fail_at(Where::Form, error);

                        true
                    });

                    return;
                }
            };

            screen.update(move |_: &mut Screen, tx: &mut Tx| {
                let _ = tx.open_url(&url);
                tx.instant();
            });

            // The sign-in finishes in the browser and lands on the row, so this asks the row
            // until it answers or the wait runs out.
            let deadline = Instant::now() + Duration::from_secs(60);

            while Instant::now() < deadline {
                if stop.load(Ordering::Relaxed) {
                    return;
                }

                tokio::time::sleep(Duration::from_millis(700)).await;

                if stop.load(Ordering::Relaxed) {
                    return;
                }

                let ask_base = base.clone();
                let ask_guard = guard.clone();
                let ask_values = values.clone();
                let asked = sync::ask(async move {
                    http::connector::test(&ask_base, &ask_guard, &ask_values).await
                })
                .await;

                if stop.load(Ordering::Relaxed) {
                    return;
                }

                if matches!(asked, Check::Ok)
                    || matches!(
                        asked,
                        Check::Refused {
                            reconnect: true,
                            ..
                        }
                    )
                {
                    let done = matches!(asked, Check::Ok);

                    finish(&screen, generation, &guard, asked, done);

                    return;
                }
            }

            if stop.load(Ordering::Relaxed) {
                return;
            }

            let stopped = guard.clone();

            screen.update_if(move |s: &mut Screen, _| {
                if s.edit_gen != generation
                    || s.edit.as_ref().map(|open| &open.id) != Some(&stopped)
                {
                    return false;
                }

                if let Some(open) = s.edit.as_mut() {
                    open.connecting = false;
                }

                s.notice = Some(Notice::failure(
                    Where::Form,
                    text::text(Message::SignInTimedOut).into_owned(),
                    None,
                ));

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

/// Lands one Connect answer on the dialog: the token box when the server wants a token, the
/// connected mark when the row answers, and the connector list once a sign-in wrote the row.
fn finish(
    screen: &AppHandle<Screen>,
    generation: u64,
    guard: &ConnectorId,
    answer: Check,
    connected: bool,
) {
    let done = guard.clone();

    screen.update_if(move |s: &mut Screen, _| {
        if s.edit_gen != generation || s.edit.as_ref().map(|open| &open.id) != Some(&done) {
            return false;
        }

        if let Some(open) = s.edit.as_mut() {
            open.connecting = false;

            // The box stands from the moment Connect says the server takes a token, and keeps
            // standing through a refusal under it.
            match &answer {
                Check::Token { .. } => open.wants_token = true,
                Check::Ok => open.connected = true,
                _ => {}
            }

            if connected {
                open.connected = true;
            }

            open.result = Some(answer);
        }

        if connected {
            s.load_connectors();
        }

        true
    });
}
