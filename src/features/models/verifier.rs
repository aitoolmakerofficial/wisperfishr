//! `ModelVerifier`: Verify in the model card. Re-hashes every file on its own thread and
//! reports, file by file, whether it is the official one.

use crate::core::events::Event;
use crate::core::interfaces::{Listener, ListenerContext, ModelStore};

use super::FsModelStore;

pub struct ModelVerifier {
    store: FsModelStore,
}

impl ModelVerifier {
    pub fn new(store: FsModelStore) -> Self {
        Self { store }
    }
}

impl Listener for ModelVerifier {
    fn name(&self) -> &str {
        "model-verifier"
    }

    fn on_event(&mut self, event: &Event, ctx: &ListenerContext) {
        let Event::VerifyRequested { id, root } = event else {
            return;
        };
        let files = self.store.check(root, id);
        ctx.events.publish(Event::ModelVerified { id: id.clone(), files });
    }
}
