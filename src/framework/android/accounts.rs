use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};

const ACCOUNT: &str = "Landroid/accounts/Account;";
const ACCOUNT_CREATOR: &str = "Landroid/accounts/Account$1;";
const ACCOUNT_MANAGER: &str = "Landroid/accounts/AccountManager;";
const CREATOR: &str = "Landroid/os/Parcelable$Creator;";

// cite: frameworks-base AccountManager.java#get
// cite: frameworks-base Account.java#Account, CREATOR
// cite: frameworks-base Parcelable.java#Creator
// The prefix has no account store, and no real account is ever created.
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: ACCOUNT_MANAGER,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "get",
                proto: "(Landroid/content/Context;)Landroid/accounts/AccountManager;",
                handler: get,
            },
            MethodSpec {
                name: "getAccountsByType",
                proto: "(Ljava/lang/String;)[Landroid/accounts/Account;",
                handler: get_accounts_by_type,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: CREATOR,
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: frameworks-base Parcelable.java#ClassLoaderCreator
    FrameworkClassSpec {
        descriptor: "Landroid/os/Parcelable$ClassLoaderCreator;",
        superclass: None,
        interfaces: &[CREATOR],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: ACCOUNT,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "CREATOR",
            type_descriptor: CREATOR,
            value: StaticFieldValue::Dynamic(account_creator),
        }],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: ACCOUNT_CREATOR,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[CREATOR],
        modifiers: ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "createFromParcel",
                proto: "(Landroid/os/Parcel;)Landroid/accounts/Account;",
                handler: create_account_from_parcel,
            },
            MethodSpec {
                name: "createFromParcel",
                proto: "(Landroid/os/Parcel;)Ljava/lang/Object;",
                handler: create_account_from_parcel,
            },
        ],
    },
];

fn get(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("{ACCOUNT_MANAGER}:account")),
    ))))
}

// cite: frameworks-base AccountManager.java#getAccountsByType, getAccountsByTypeAsUser
fn get_accounts_by_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(call.alloc_filled_array(
        "[Landroid/accounts/Account;",
        Vec::new(),
    ))))
}

fn account_creator(_context: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(format!(
        "{ACCOUNT_CREATOR}:CREATOR"
    ))))
}

fn account_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: ACCOUNT.to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: name.to_owned(),
    }
}

// cite: frameworks-base Account.java#Account, CREATOR
fn create_account_from_parcel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(parcel) = call.arg(1).cloned() else {
        return Ok(None);
    };
    let strings = {
        let mut state = call.parcel_mut();
        let Some(data) = state.parcels.get_value_mut(&parcel) else {
            return Ok(None);
        };
        (data.read_string(), data.read_string(), data.read_string())
    };
    let (Some(name), Some(account_type), access_id) = strings else {
        return Ok(None);
    };
    let account = call.alloc_object(ACCOUNT);
    for (field, value) in [
        ("name", Some(name)),
        ("type", Some(account_type)),
        ("accessId", access_id),
    ] {
        let value = value.map_or(DexValue::Null, |text| DexValue::String(Rc::from(text)));
        call.write_field(&account, &account_field(field), value);
    }
    Ok(Some(DexExecutionResult::Value(account)))
}
