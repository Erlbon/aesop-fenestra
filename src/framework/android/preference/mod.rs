pub(crate) mod impls;

use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_FINAL, ACC_PUBLIC,
};

use super::app::activity::activity_on_create;
use super::app::fragment::fragment_get_activity;
use crate::framework::androidx::preference::get_default_shared_preferences;

// cite: frameworks-base Preference.java#Preference
// cite: frameworks-base PreferenceGroup.java#PreferenceGroup
// cite: frameworks-base PreferenceScreen.java#PreferenceScreen
// cite: frameworks-base TwoStatePreference.java#TwoStatePreference
// cite: frameworks-base CheckBoxPreference.java#CheckBoxPreference
// cite: frameworks-base SwitchPreference.java#SwitchPreference
// cite: frameworks-base DialogPreference.java#DialogPreference
// cite: frameworks-base ListPreference.java#ListPreference
// cite: frameworks-base PreferenceFragment.java#PreferenceFragment
// cite: frameworks-base PreferenceManager.java#PreferenceManager
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/preference/PreferenceManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base PreferenceManager.java#getDefaultSharedPreferences
            MethodSpec {
                name: "getDefaultSharedPreferences",
                proto: "(Landroid/content/Context;)Landroid/content/SharedPreferences;",
                handler: get_default_shared_preferences,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/preference/Preference;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Preference.java#Preference
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;)V",
                handler: preference_init,
            },
            // cite: frameworks-base Preference.java#getContext
            MethodSpec {
                name: "getContext",
                proto: "()Landroid/content/Context;",
                handler: preference_get_context,
            },
            // cite: frameworks-base Preference.java#setOnPreferenceClickListener
            MethodSpec {
                name: "setOnPreferenceClickListener",
                proto: "(Landroid/preference/Preference$OnPreferenceClickListener;)V",
                handler: set_on_preference_click_listener,
            },
            // cite: frameworks-base Preference.java#getSharedPreferences
            MethodSpec {
                name: "getSharedPreferences",
                proto: "()Landroid/content/SharedPreferences;",
                handler: get_shared_preferences,
            },
            // cite: frameworks-base Preference.java#setSummary
            MethodSpec {
                name: "setSummary",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: set_summary,
            },
            MethodSpec {
                name: "setSummary",
                proto: "(I)V",
                handler: set_summary,
            },
            // cite: frameworks-base Preference.java#setTitle
            MethodSpec {
                name: "setTitle",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: set_title,
            },
            MethodSpec {
                name: "setTitle",
                proto: "(I)V",
                handler: set_title,
            },
            // cite: frameworks-base Preference.java#getSummary
            MethodSpec {
                name: "getSummary",
                proto: "()Ljava/lang/CharSequence;",
                handler: get_summary,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/preference/PreferenceGroup;",
        superclass: Some("Landroid/preference/Preference;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/preference/PreferenceScreen;",
        superclass: Some("Landroid/preference/PreferenceGroup;"),
        interfaces: &["Landroid/widget/AdapterView$OnItemClickListener;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Preference.java#getSharedPreferences
            MethodSpec {
                name: "getSharedPreferences",
                proto: "()Landroid/content/SharedPreferences;",
                handler: get_shared_preferences,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/preference/TwoStatePreference;",
        superclass: Some("Landroid/preference/Preference;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base TwoStatePreference.java#isChecked, setChecked
            MethodSpec {
                name: "isChecked",
                proto: "()Z",
                handler: is_checked,
            },
            MethodSpec {
                name: "setChecked",
                proto: "(Z)V",
                handler: set_checked,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/preference/CheckBoxPreference;",
        superclass: Some("Landroid/preference/TwoStatePreference;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/preference/SwitchPreference;",
        superclass: Some("Landroid/preference/TwoStatePreference;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/preference/DialogPreference;",
        superclass: Some("Landroid/preference/Preference;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/preference/ListPreference;",
        superclass: Some("Landroid/preference/DialogPreference;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ListPreference.java#setSummary
            MethodSpec {
                name: "setSummary",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: set_summary,
            },
            MethodSpec {
                name: "setSummary",
                proto: "(I)V",
                handler: set_summary,
            },
            // cite: frameworks-base Preference.java#setTitle
            MethodSpec {
                name: "setTitle",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: set_title,
            },
            MethodSpec {
                name: "setTitle",
                proto: "(I)V",
                handler: set_title,
            },
            // cite: frameworks-base ListPreference.java#getSummary, getEntry, getValue
            MethodSpec {
                name: "getSummary",
                proto: "()Ljava/lang/CharSequence;",
                handler: get_summary,
            },
            MethodSpec {
                name: "getEntry",
                proto: "()Ljava/lang/CharSequence;",
                handler: get_entry,
            },
            MethodSpec {
                name: "getValue",
                proto: "()Ljava/lang/String;",
                handler: get_value,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/preference/PreferenceFragment;",
        superclass: Some("Landroid/app/Fragment;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base PreferenceFragment.java#PreferenceFragment
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base PreferenceFragment.java#onCreate
            MethodSpec {
                name: "onCreate",
                proto: "(Landroid/os/Bundle;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onResume",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onPause",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base Fragment.java#getActivity, getContext
            MethodSpec {
                name: "getActivity",
                proto: "()Landroid/app/Activity;",
                handler: fragment_get_activity,
            },
            MethodSpec {
                name: "getContext",
                proto: "()Landroid/content/Context;",
                handler: fragment_get_activity,
            },
            // cite: frameworks-base PreferenceFragment.java#addPreferencesFromResource
            MethodSpec {
                name: "addPreferencesFromResource",
                proto: "(I)V",
                handler: add_preferences_from_resource,
            },
            // cite: frameworks-base PreferenceFragment.java#findPreference
            MethodSpec {
                name: "findPreference",
                proto: "(Ljava/lang/CharSequence;)Landroid/preference/Preference;",
                handler: find_preference,
            },
            // cite: frameworks-base PreferenceFragment.java#getPreferenceScreen
            MethodSpec {
                name: "getPreferenceScreen",
                proto: "()Landroid/preference/PreferenceScreen;",
                handler: get_preference_screen,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/preference/PreferenceActivity;",
        superclass: Some("Landroid/app/ListActivity;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base PreferenceActivity.java#PreferenceActivity
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base PreferenceActivity.java#onCreate
            MethodSpec {
                name: "onCreate",
                proto: "(Landroid/os/Bundle;)V",
                handler: activity_on_create,
            },
            // cite: frameworks-base PreferenceActivity.java#addPreferencesFromResource
            MethodSpec {
                name: "addPreferencesFromResource",
                proto: "(I)V",
                handler: add_preferences_from_resource,
            },
            // cite: frameworks-base PreferenceActivity.java#findPreference
            MethodSpec {
                name: "findPreference",
                proto: "(Ljava/lang/CharSequence;)Landroid/preference/Preference;",
                handler: find_preference,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/PreferenceFragment;",
        superclass: Some("Landroid/app/Fragment;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base PreferenceFragment.java#PreferenceFragment
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn context_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/preference/Preference;".to_owned(),
        type_descriptor: "Landroid/content/Context;".to_owned(),
        name: "mContext".to_owned(),
    }
}

fn preference_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, context, _attributes]) = call.args() else {
        return Ok(None);
    };
    call.write_field(receiver, &context_field(), context.clone());
    Ok(Some(DexExecutionResult::Void))
}

fn preference_get_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let context = call
        .read_field(receiver, &context_field())
        .unwrap_or_else(|| call.vm().active_context_value());
    Ok(Some(DexExecutionResult::Value(context)))
}

fn set_on_preference_click_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, listener]) = call.args() else {
        return Ok(None);
    };
    call.write_field(
        receiver,
        &impls::preference_click_listener_field(),
        listener.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn is_checked(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(preference) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .preference_checked(preference)
        .map(|(_, checked)| DexExecutionResult::Int(i32::from(checked))))
}

fn set_checked(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([preference, DexValue::Int(checked)]) = call.args() else {
        return Ok(None);
    };
    let Some((index, was_checked)) = call.vm().preference_checked(preference) else {
        return Ok(None);
    };
    let checked = *checked != 0;
    if checked != was_checked {
        call.vm().set_preference_checked(index, checked)?;
    }
    Ok(Some(DexExecutionResult::Void))
}

fn get_shared_preferences(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = call
        .vm()
        .default_shared_preferences_reference()
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn add_preferences_from_resource(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let depth = call.depth();
    match call
        .vm()
        .inflate_preferences_from_resource(invocation, depth)
    {
        Ok(Some(())) => Ok(Some(DexExecutionResult::Void)),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "preference XML"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn find_preference(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .preference_find(invocation)
        .map(DexExecutionResult::Value))
}

fn get_preference_screen(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/preference/PreferenceScreen;.instance"),
    ))))
}

fn set_summary(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().preference_set_summary(invocation) {
        Ok(Some(())) => Ok(Some(DexExecutionResult::Void)),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "preference summary"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn set_title(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().preference_set_title(invocation) {
        Ok(Some(())) => Ok(Some(DexExecutionResult::Void)),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "preference title"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_summary(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .preference_get_summary(invocation)
        .map(DexExecutionResult::Value))
}

fn get_entry(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .list_preference_get_entry(invocation)
        .map(DexExecutionResult::Value))
}

fn get_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .list_preference_get_value(invocation)
        .map(DexExecutionResult::Value))
}
