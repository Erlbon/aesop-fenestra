use super::*;

pub(in crate::dex_run) fn android_os_ibinder_method(method: &DexMethodId) -> bool {
    method.class_descriptor == "Landroid/os/IBinder;"
        && matches!(
            (method.name.as_str(), method.proto.descriptor().as_str()),
            ("transact", "(ILandroid/os/Parcel;Landroid/os/Parcel;I)Z")
                | ("getInterfaceDescriptor", "()Ljava/lang/String;")
                | (
                    "queryLocalInterface",
                    "(Ljava/lang/String;)Landroid/os/IInterface;"
                )
        )
}

pub(in crate::dex_run) fn java_collection_interface_method(method: &DexMethodId) -> bool {
    matches!(
        method.class_descriptor.as_str(),
        "Ljava/lang/Iterable;"
            | "Ljava/util/Collection;"
            | "Ljava/util/Iterator;"
            | "Ljava/util/List;"
            | "Ljava/util/ListIterator;"
            | "Ljava/util/Map;"
            | "Ljava/util/Set;"
    )
}

pub(in crate::dex_run) fn java_lang_object_virtual_method(method: &DexMethodId) -> bool {
    method.class_descriptor == "Ljava/lang/Object;"
        && matches!(
            (method.name.as_str(), method.proto.descriptor().as_str()),
            ("equals", "(Ljava/lang/Object;)Z")
                | ("hashCode", "()I")
                | ("toString", "()Ljava/lang/String;")
        )
}

pub(in crate::dex_run) fn view_group_should_delay_child_pressed_state_method(
    method: &DexMethodId,
) -> bool {
    matches!(
        method.class_descriptor.as_str(),
        "Landroid/view/ViewGroup;"
            | "Landroid/widget/FrameLayout;"
            | "Landroid/widget/LinearLayout;"
            | "Landroid/widget/RelativeLayout;"
            | "Landroid/widget/ScrollView;"
            | "Landroid/widget/HorizontalScrollView;"
    ) && method.name == "shouldDelayChildPressedState"
        && method.proto.descriptor_is("()Z")
}
