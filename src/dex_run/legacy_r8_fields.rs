use super::*;

pub(in crate::dex_run) fn bootstrap_instance_field(field: &DexFieldId) -> Option<DexValue> {
    if field.class_descriptor == "Landroidx/appcompat/widget/ContentFrameLayout;"
        && field.name == "g"
        && field.type_descriptor == "Landroid/graphics/Rect;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "LI1/c;" && field.name == "e" && field.type_descriptor == "LI1/c;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/appcompat/widget/ContentFrameLayout;"
        && matches!(field.name.as_str(), "a" | "b" | "c" | "d" | "e" | "f")
        && field.type_descriptor == "Landroid/util/TypedValue;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/recyclerview/widget/RecyclerView;"
        && field.name == "e0"
        && field.type_descriptor == "Lm0/f0;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/recyclerview/widget/RecyclerView;"
        && field.name == "c"
        && field.type_descriptor == "Lm0/W;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/recyclerview/widget/RecyclerView;"
        && field.name == "e"
        && field.type_descriptor == "Lm0/b;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/recyclerview/widget/RecyclerView;"
        && field.name == "f"
        && field.type_descriptor == "LP/m;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/recyclerview/widget/RecyclerView;"
        && field.name == "h0"
        && field.type_descriptor == "Lm0/c0;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/recyclerview/widget/RecyclerView;"
        && field.name == "g0"
        && field.type_descriptor == "Lm0/n;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lm0/f0;"
        && field.name == "g"
        && field.type_descriptor == "Landroidx/recyclerview/widget/RecyclerView;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            "Landroidx/recyclerview/widget/RecyclerView;.bootstrap",
        )));
    }

    if field.class_descriptor == "Lm0/f0;"
        && field.name == "c"
        && field.type_descriptor == "Landroid/widget/OverScroller;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lm0/b;"
        && matches!(field.name.as_str(), "c" | "d")
        && field.type_descriptor == "Ljava/lang/Object;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "LP/m;"
        && field.name == "c"
        && field.type_descriptor == "Ljava/lang/Object;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from("Lm0/c;.bootstrap")));
    }

    if field.class_descriptor == "Landroidx/lifecycle/u;"
        && field.name == "d"
        && field.type_descriptor == "Landroidx/lifecycle/l;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            "Landroidx/lifecycle/l;.b",
        )));
    }

    if field.class_descriptor == "Lp/f;"
        && matches!(field.name.as_str(), "a" | "b")
        && field.type_descriptor == "Lp/c;"
    {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Lp/c;"
        && matches!(field.name.as_str(), "c" | "d")
        && field.type_descriptor == "Lp/c;"
    {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Lb/a;" && field.name == "b" && field.type_descriptor == "La/m;" {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Ld0/g;"
        && field.name == "b"
        && field.type_descriptor == "Ljava/lang/Object;"
    {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Ld0/F;" && field.name == "t" && field.type_descriptor == "Ld0/s;"
    {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "La/m;"
        && field.name == "f"
        && field.type_descriptor == "Landroidx/lifecycle/K;"
    {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Lg/m;" && field.name == "w" && field.type_descriptor == "Lg/F;" {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Lg/F;" && field.name == "o" && field.type_descriptor == "Lg/P;" {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Lg/F;" && field.name == "M" && field.type_descriptor == "[Lg/E;" {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Lg/F;"
        && matches!(field.name.as_str(), "X" | "Y")
        && field.type_descriptor == "Lg/B;"
    {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Lg/F;"
        && field.name == "k"
        && field.type_descriptor == "Landroid/content/Context;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            "Landroid/content/Context;.bootstrap",
        )));
    }

    if field.class_descriptor == "Lg/F;"
        && field.name == "l"
        && field.type_descriptor == "Landroid/view/Window;"
    {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Lg/F;" && field.name == "m" && field.type_descriptor == "Lg/A;" {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lg/F;"
        && field.name == "S"
        && field.type_descriptor == "Landroid/content/res/Configuration;"
    {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Lt2/g;" && field.name == "d" && field.type_descriptor == "Ly2/f;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "La3/e;" && field.name == "a" && field.type_descriptor == "Le3/r;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Le3/r;" && field.name == "b" && field.type_descriptor == "Le3/u;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Le3/u;"
        && field.name == "a"
        && field.type_descriptor == "Landroid/content/SharedPreferences;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Le3/u;"
        && field.name == "c"
        && field.type_descriptor == "Ljava/lang/Object;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lcom/google/firebase/analytics/FirebaseAnalytics;"
        && field.name == "a"
        && field.type_descriptor == "Lcom/google/android/gms/internal/measurement/j7;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    None
}

pub(in crate::dex_run) fn bootstrap_instance_library_class(
    field: &DexFieldId,
) -> Option<&'static str> {
    match (
        field.class_descriptor.as_str(),
        field.name.as_str(),
        field.type_descriptor.as_str(),
    ) {
        ("Lm0/W;", "a" | "c", "Ljava/util/ArrayList;")
        | ("Ld0/F;", "d" | "I" | "J", "Ljava/util/ArrayList;") => Some("Ljava/util/ArrayList;"),
        ("Landroidx/lifecycle/c;", "a" | "b", "Ljava/util/HashMap;")
        | ("Ly2/f;", "b", "Ljava/util/HashMap;") => Some("Ljava/util/HashMap;"),
        ("Lg0/b;", "a", "Ljava/util/LinkedHashMap;") => Some("Ljava/util/LinkedHashMap;"),
        ("Lt2/g;", "f", "Ljava/util/concurrent/atomic/AtomicBoolean;") => {
            Some("Ljava/util/concurrent/atomic/AtomicBoolean;")
        }
        _ => None,
    }
}

pub(in crate::dex_run) fn bootstrap_instance_field_for_object(
    object: &DexValue,
    field: &DexFieldId,
) -> Option<DexValue> {
    let DexValue::Reference(reference) = object else {
        return None;
    };

    if field.class_descriptor == "LH1/h;" && field.name == "b" && field.type_descriptor == "I" {
        if reference.as_ref() == "LH1/h;.c:LH1/h;" {
            return Some(DexValue::Int(0));
        }

        if reference.as_ref() == "LH1/h;.d:LH1/h;" {
            return Some(DexValue::Int(1));
        }
    }

    if field.class_descriptor == "LL1/s;" && field.name == "b" && field.type_descriptor == "I" {
        if reference.as_ref() == "LL1/s;.c:LL1/s;" {
            return Some(DexValue::Int(0));
        }

        if reference.as_ref() == "LL1/s;.d:LL1/s;" {
            return Some(DexValue::Int(1));
        }

        if reference.as_ref() == "LL1/s;.e:LL1/s;" {
            return Some(DexValue::Int(2));
        }
    }

    None
}

pub(in crate::dex_run) fn bootstrap_static_library_class(
    field: &DexFieldId,
) -> Option<&'static str> {
    match (
        field.class_descriptor.as_str(),
        field.name.as_str(),
        field.type_descriptor.as_str(),
    ) {
        ("Lz1/d;", "b", "Ljava/util/Map;") => Some("Ljava/util/HashMap;"),
        ("Lg/t;", "g", "Ls/e;") => Some("Ls/e;"),
        _ => None,
    }
}

pub(in crate::dex_run) fn bootstrap_static_field(field: &DexFieldId) -> Option<DexValue> {
    if field.class_descriptor == "Landroidx/lifecycle/k;"
        && matches!(
            field.name.as_str(),
            "ON_ANY"
                | "ON_CREATE"
                | "ON_DESTROY"
                | "ON_PAUSE"
                | "ON_RESUME"
                | "ON_START"
                | "ON_STOP"
        )
        && field.type_descriptor == "Landroidx/lifecycle/k;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(format!(
            "Landroidx/lifecycle/k;.{}",
            field.name
        ))));
    }

    if field.class_descriptor == "Landroidx/lifecycle/k;"
        && field.name == "Companion"
        && field.type_descriptor == "Landroidx/lifecycle/i;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/lifecycle/E;"
        && field.name == "a"
        && field.type_descriptor == "LC/b;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/lifecycle/E$a;"
        && field.name == "Companion"
        && field.type_descriptor == "Landroidx/lifecycle/D;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Ld0/H;" && field.name == "h" && field.type_descriptor == "LW0/f;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from("LW0/f;:Ld0/H.h")));
    }

    if field.class_descriptor == "Lg0/a;" && field.name == "b" && field.type_descriptor == "Lg0/a;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lz1/k;" && field.name == "a" && field.type_descriptor == "Lz1/l;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "LH1/h;"
        && matches!(field.name.as_str(), "c" | "d")
        && field.type_descriptor == "LH1/h;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lp1/f;" && field.name == "c" && field.type_descriptor == "Lp1/f;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Ls1/a;" && field.name == "a" && field.type_descriptor == "Ls1/a;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lq1/n;" && field.name == "a" && field.type_descriptor == "Lq1/n;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lg/t;"
        && field.name == "h"
        && field.type_descriptor == "Ljava/lang/Object;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lx0/b;" && field.name == "a" && field.type_descriptor == "Le1/e;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lx0/b;" && field.name == "b" && field.type_descriptor == "Lx0/b;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lf/a;" && field.name == "j" && field.type_descriptor == "[I" {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "LB1/e;" && field.name == "a" && field.type_descriptor == "LB1/d;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from("LB1/d;:LB1/e.a")));
    }

    if field.class_descriptor == "LB1/e;" && field.name == "b" && field.type_descriptor == "LB1/a;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from("LB1/a;:LB1/e.b")));
    }

    if field.class_descriptor == "LH1/u;" && field.name == "a" && field.type_descriptor == "LN1/d;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "LL1/l;" && field.name == "a" && field.type_descriptor == "LI1/c;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lr1/j;" && field.name == "a" && field.type_descriptor == "Lr1/j;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lr1/b;" && field.name == "d" && field.type_descriptor == "Lr1/b;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Lr1/e;" && field.name == "a" && field.type_descriptor == "Lr1/e;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "LH1/l;" && field.name == "b" && field.type_descriptor == "LH1/l;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "LH1/X;" && field.name == "a" && field.type_descriptor == "LH1/X;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "LL1/s;"
        && matches!(field.name.as_str(), "c" | "d" | "e")
        && field.type_descriptor == "LL1/s;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/lifecycle/l;"
        && matches!(field.name.as_str(), "a" | "b" | "c" | "d" | "e")
        && field.type_descriptor == "Landroidx/lifecycle/l;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    None
}

pub(in crate::dex_run) fn lifecycle_state_ordinal(reference: &str) -> Option<i32> {
    let name = reference
        .strip_prefix("Landroidx/lifecycle/l;.")
        .and_then(|value| value.split(':').next())?;
    match name {
        "a" => Some(0),
        "b" => Some(1),
        "c" => Some(2),
        "d" => Some(3),
        "e" => Some(4),
        _ => None,
    }
}

pub(in crate::dex_run) fn lifecycle_event_name(reference: &str) -> Option<&str> {
    reference
        .strip_prefix("Landroidx/lifecycle/k;.")
        .map(|name| name.split(':').next().unwrap_or(name))
}

pub(in crate::dex_run) fn lifecycle_event_target_state(arguments: &[DexValue]) -> Option<DexValue> {
    let event = arguments.first()?;
    let DexValue::Reference(reference) = event else {
        return None;
    };
    let name = lifecycle_event_name(reference)?;

    let state = match name {
        "ON_CREATE" | "ON_STOP" => "c",
        "ON_START" | "ON_PAUSE" => "d",
        "ON_RESUME" => "e",
        "ON_DESTROY" => "a",
        _ => return None,
    };

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Landroidx/lifecycle/l;.{state}:Landroidx/lifecycle/l;"
    ))))
}
