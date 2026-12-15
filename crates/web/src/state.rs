use cbt_shared::auth::SessionBootstrap;
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub struct AppContext {
    pub session: RwSignal<Option<SessionBootstrap>>,
    pub auth_loaded: RwSignal<bool>,
    pub cbt_mode: RwSignal<bool>,
}

impl AppContext {
    pub fn new() -> Self {
        Self {
            session: RwSignal::new(None),
            auth_loaded: RwSignal::new(false),
            cbt_mode: RwSignal::new(true),
        }
    }

    pub fn csrf_token(&self) -> Option<String> {
        self.session.get().map(|s| s.csrf_token)
    }
}
