use crate::dex::DexProto;
use crate::framework::android::view::impls::helpers::{
    intent_action_field, intent_data_uri_field, uri_string_field,
};
use crate::framework::prelude::*;
use crate::framework::state::RegisteredReceiver;
use crate::framework::FrameworkCall;

// cite: frameworks-base ContextImpl.java#registerReceiver, unregisterReceiver
pub(crate) fn register_receiver(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, receiver, filter, ..]) = call.args() else {
        return Ok(None);
    };
    if matches!(receiver, DexValue::Null) || matches!(filter, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let registration = RegisteredReceiver {
        receiver_key: call.value_identity_key(receiver),
        receiver: receiver.clone(),
        filter_key: call.value_identity_key(filter),
    };
    call.app_mut().registered_receivers.push(registration);
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

// cite: frameworks-base ContextImpl.java#unregisterReceiver
pub(crate) fn unregister_receiver(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(1).cloned() else {
        return Ok(None);
    };
    let receiver_key = call.value_identity_key(&receiver);
    let registrations = &mut call.app_mut().registered_receivers;
    let before = registrations.len();
    registrations.retain(|registration| registration.receiver_key != receiver_key);
    if registrations.len() == before {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    Ok(Some(DexExecutionResult::Void))
}

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base ContextImpl.java#registerReceiver
    // cite: frameworks-base IntentFilter.java#matchAction, matchData, hasDataScheme
    pub(crate) fn dispatch_broadcast(&self, intent: &DexValue, depth: usize) -> Result<()> {
        let Some(DexValue::String(action)) =
            self.read_stored_instance_field(intent, &intent_action_field())
        else {
            return Ok(());
        };
        let data_scheme = match self.read_stored_instance_field(intent, &intent_data_uri_field()) {
            Some(uri) => match self.read_stored_instance_field(&uri, &uri_string_field()) {
                Some(DexValue::String(text)) => {
                    text.split_once(':').map(|(scheme, _)| scheme.to_owned())
                }
                _ => None,
            },
            None => None,
        };
        let receivers: Vec<DexValue> = {
            let app = self.framework().app.borrow();
            app.registered_receivers
                .iter()
                .filter(|registration| {
                    app.intent_filter_actions
                        .get(&registration.filter_key)
                        .is_some_and(|actions| actions.iter().any(|a| a.as_str() == &*action))
                })
                .filter(|registration| {
                    match app.intent_filter_data_schemes.get(&registration.filter_key) {
                        None => true,
                        Some(schemes) => data_scheme
                            .as_deref()
                            .is_some_and(|scheme| schemes.iter().any(|s| s == scheme)),
                    }
                })
                .map(|registration| registration.receiver.clone())
                .collect()
        };
        let on_receive = DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "Landroid/content/Intent;".to_owned(),
            ],
        };
        for receiver in receivers {
            self.dispatch_object_method(
                &receiver,
                "onReceive",
                on_receive.clone(),
                vec![self.application_value(), intent.clone()],
                "Context.registerReceiver",
                depth,
            )?;
        }
        Ok(())
    }
}
