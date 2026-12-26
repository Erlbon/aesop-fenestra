use crate::framework::android::content::intent::{
    allocate_component_name, component_name_class_field, component_name_package_field,
    descriptor_to_dotted_name, intent_categories_field, intent_component_field,
    intent_extras_field, intent_flags_field, intent_package_field, intent_type_field,
};
use crate::framework::java_calls::{guest, GuestFlow};
use crate::framework::prelude::*;

const INTENT: &str = "Landroid/content/Intent;";

// cite: frameworks-base Uri.java#NULL_TYPE_ID, StringUri, TYPE_ID
const NULL_URI: i32 = 0;
const STRING_URI: i32 = 1;
const HIERARCHICAL_URI: i32 = 3;
// cite: frameworks-base UserHandle.java#USER_CURRENT
const USER_CURRENT: i32 = -2;

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base Intent.java#getComponent
    pub(super) fn intent_component(&self, intent: &DexValue) -> DexValue {
        if let Some(component) = self.read_stored_instance_field(intent, &intent_component_field())
        {
            return component;
        }
        self.read_stored_instance_field(intent, &intent_target_class_field())
            .as_ref()
            .and_then(class_reference_descriptor_from_value)
            .map_or(DexValue::Null, |descriptor| {
                let package = self.bootstrap_process_name();
                allocate_component_name(self, &package, &descriptor_to_dotted_name(descriptor))
            })
    }

    // cite: frameworks-base Intent.java#setComponent
    pub(super) fn set_intent_component(&self, intent: &DexValue, component: &DexValue) {
        self.write_stored_instance_field(intent, &intent_component_field(), component.clone());
        let target_class =
            match self.read_stored_instance_field(component, &component_name_class_field()) {
                Some(DexValue::String(class_name)) => DexValue::Reference(Rc::from(format!(
                    "Ljava/lang/Class;:L{};",
                    class_name.replace('.', "/")
                ))),
                _ => DexValue::Null,
            };
        self.write_stored_instance_field(intent, &intent_target_class_field(), target_class);
    }

    // cite: frameworks-base Intent.java#writeToParcel, mContentUserHint
    // cite: frameworks-base Uri.java#writeToParcel
    // cite: frameworks-base ComponentName.java#writeToParcel
    pub(super) fn write_intent(
        &self,
        parcel: &DexValue,
        intent: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<()>> {
        let text = |object: &DexValue, field| {
            self.read_stored_instance_field(object, &field)
                .and_then(|value| self.string_text(&value))
        };
        let uri = self
            .read_stored_instance_field(intent, &intent_data_uri_field())
            .and_then(|uri| self.uri_text(&uri));
        let flags = match self.read_stored_instance_field(intent, &intent_flags_field()) {
            Some(DexValue::Int(flags)) => flags,
            _ => 0,
        };
        let component = self.intent_component(intent);
        let categories: Vec<String> = self
            .read_stored_instance_field(intent, &intent_categories_field())
            .and_then(|categories| self.array_to_vec(&categories))
            .unwrap_or_default()
            .iter()
            .filter_map(|category| self.string_text(category))
            .collect();
        self.with_parcel(parcel, |data| {
            data.write_string8(text(intent, intent_action_field()).as_deref());
            match &uri {
                Some(uri) => {
                    data.write_i32(STRING_URI);
                    data.write_string8(Some(uri));
                }
                None => data.write_i32(NULL_URI),
            }
            data.write_string8(text(intent, intent_type_field()).as_deref());
            data.write_string8(None);
            data.write_i32(flags);
            data.write_string8(text(intent, intent_package_field()).as_deref());
            data.write_string(text(&component, component_name_package_field()).as_deref());
            if component != DexValue::Null {
                data.write_string(text(&component, component_name_class_field()).as_deref());
            }
            let source_bounds = 0;
            data.write_i32(source_bounds);
            data.write_i32(categories.len() as i32);
            for category in &categories {
                data.write_string8(Some(category));
            }
            let [selector, clip_data] = [0, 0];
            data.write_i32(selector);
            data.write_i32(clip_data);
            data.write_i32(USER_CURRENT);
        })?;
        let extras = self
            .read_stored_instance_field(intent, &intent_extras_field())
            .unwrap_or(DexValue::Null);
        guest!(self.write_bundle(parcel, &extras, depth));
        let original_intent = 0;
        self.with_parcel(parcel, |data| data.write_i32(original_intent))?;
        Ok(Ok(()))
    }

    // cite: frameworks-base Intent.java#readFromParcel
    // cite: frameworks-base Uri.java#createFromParcel
    // cite: frameworks-base ComponentName.java#readFromParcel
    pub(super) fn read_intent(
        &self,
        parcel: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<DexValue>> {
        let intent = self.allocate_object(INTENT.to_owned());
        let set = |field, value| self.write_stored_instance_field(&intent, &field, value);
        let string = |text: Option<String>| {
            text.map_or(DexValue::Null, |text| DexValue::String(Rc::from(text)))
        };
        let read_string8 = || self.with_parcel(parcel, ParcelData::read_string8);
        let read_i32 = || self.with_parcel(parcel, ParcelData::read_i32);
        let absent = |part: &str| {
            if read_i32()? == 0 {
                return Ok(());
            }
            Err(FenestraError::new(format!(
                "Intent.readFromParcel cannot read {part}\nnext missing primitive: {INTENT}.readFromParcel {part}"
            )))
        };

        set(intent_action_field(), string(read_string8()?));
        match read_i32()? {
            NULL_URI => {}
            STRING_URI..=HIERARCHICAL_URI => {
                let uri = self.allocate_object("Landroid/net/Uri;".to_owned());
                let text = string(read_string8()?);
                self.write_stored_instance_field(&uri, &uri_string_field(), text);
                set(intent_data_uri_field(), uri);
            }
            unknown => {
                return self.thrown(
                    "Ljava/lang/IllegalArgumentException;",
                    format!("Unknown URI type: {unknown}"),
                )
            }
        }
        set(intent_type_field(), string(read_string8()?));
        if read_string8()?.is_some() {
            return Err(FenestraError::new(format!(
                "Intent identifiers are not kept\nnext missing primitive: {INTENT}.setIdentifier"
            )));
        }
        set(intent_flags_field(), DexValue::Int(read_i32()?));
        set(intent_package_field(), string(read_string8()?));
        if let Some(package) = self.with_parcel(parcel, ParcelData::read_string)? {
            let class = self.with_parcel(parcel, ParcelData::read_string)?;
            let component = allocate_component_name(self, &package, &class.unwrap_or_default());
            self.set_intent_component(&intent, &component);
        }
        absent("source bounds")?;
        let mut categories = Vec::new();
        for _ in 0..read_i32()? {
            categories.push(string(read_string8()?));
        }
        if !categories.is_empty() {
            let categories =
                self.allocate_filled_array("[Ljava/lang/String;".to_owned(), categories);
            set(intent_categories_field(), categories);
        }
        absent("a selector")?;
        absent("clip data")?;
        read_i32()?;
        let extras = guest!(self.read_bundle(parcel, &DexValue::Null, depth));
        set(intent_extras_field(), extras);
        absent("an original intent")?;
        Ok(Ok(intent))
    }

    pub(crate) fn initialize_intent_for_class(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }
        match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        let descriptor = class_reference_descriptor_from_value(&invocation.arguments[2])?;
        let pkg = self.bootstrap_process_name();
        let component = allocate_component_name(self, &pkg, &descriptor_to_dotted_name(descriptor));
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &intent_component_field(),
            component,
        );
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &intent_target_class_field(),
            invocation.arguments[2].clone(),
        )
        .then_some(())
    }

    pub(crate) fn initialize_intent_for_action(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        instance_field_owner_key(&invocation.arguments[0])?;
        let DexValue::String(action) = &invocation.arguments[1] else {
            return None;
        };

        self.set_intent_action_value(&invocation.arguments[0], action)
    }

    pub(crate) fn initialize_intent_for_action_and_uri(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let DexValue::String(action) = &invocation.arguments[1] else {
            return None;
        };

        self.set_intent_action_value(&invocation.arguments[0], action)?;
        self.set_intent_data_value(&invocation.arguments[0], &invocation.arguments[2])
    }

    fn set_intent_action_value(&self, intent: &DexValue, action: &str) -> Option<()> {
        instance_field_owner_key(intent)?;

        self.write_stored_instance_field(
            intent,
            &intent_action_field(),
            DexValue::String(std::rc::Rc::from(action.to_owned())),
        )
        .then_some(())
    }

    pub(crate) fn set_intent_data(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        self.set_intent_data_value(&invocation.arguments[0], &invocation.arguments[1])?;
        Some(invocation.arguments[0].clone())
    }

    // cite: frameworks-base Intent.java#setDataAndType
    pub(crate) fn set_intent_data_and_type(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        self.set_intent_data_value(&invocation.arguments[0], &invocation.arguments[1])?;
        let mime_type = match &invocation.arguments[2] {
            DexValue::String(_) | DexValue::Null => invocation.arguments[2].clone(),
            DexValue::Int(0) => DexValue::Null,
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => return None,
        };
        self.write_stored_instance_field(&invocation.arguments[0], &intent_type_field(), mime_type);

        Some(invocation.arguments[0].clone())
    }

    fn set_intent_data_value(&self, intent: &DexValue, data: &DexValue) -> Option<()> {
        instance_field_owner_key(intent)?;

        match data {
            DexValue::Object(_) | DexValue::Reference(_) => self
                .write_stored_instance_field(intent, &intent_data_uri_field(), data.clone())
                .then_some(()),
            DexValue::Null => {
                self.remove_stored_instance_field(intent, &intent_data_uri_field());
                Some(())
            }
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => None,
        }
    }

    pub(crate) fn intent_data(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        instance_field_owner_key(&invocation.arguments[0])?;

        Some(
            self.read_stored_instance_field(&invocation.arguments[0], &intent_data_uri_field())
                .unwrap_or(DexValue::Null),
        )
    }

    // cite: frameworks-base Intent.java#setAction
    pub(crate) fn set_intent_action(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = match &invocation.arguments[1] {
            DexValue::String(_) => invocation.arguments[1].clone(),
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => return None,
        };

        self.write_stored_instance_field(&invocation.arguments[0], &intent_action_field(), value)
            .then_some(invocation.arguments[0].clone())
    }

    pub(crate) fn intent_action(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        instance_field_owner_key(&invocation.arguments[0])?;

        Some(
            self.read_stored_instance_field(&invocation.arguments[0], &intent_action_field())
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn parse_uri(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let DexValue::String(uri_string) = &invocation.arguments[0] else {
            return None;
        };

        let uri = self.allocate_object("Landroid/net/Uri;".to_owned());
        self.write_stored_instance_field(
            &uri,
            &uri_string_field(),
            DexValue::String(uri_string.clone()),
        )
        .then_some(uri)
    }

    fn uri_text(&self, value: &DexValue) -> Option<String> {
        match self.read_stored_instance_field(value, &uri_string_field())? {
            DexValue::String(text) => Some(text.to_string()),
            _ => None,
        }
    }

    // cite: frameworks-base Uri.java#getScheme, getQuery, getFragment, getHost, getPath
    pub(crate) fn uri_component(
        &self,
        invocation: &DexInvocation,
        component: &str,
    ) -> Option<DexValue> {
        let text = self.uri_text(invocation.arguments.first()?)?;
        let crate::framework::android::net::uri_parts::UriParts {
            scheme,
            authority,
            path,
            query,
            fragment,
            ..
        } = crate::framework::android::net::uri_parts::split_uri(&text);

        let value = match component {
            "scheme" => scheme.map(str::to_owned),
            "schemeSpecificPart" => {
                let (_, rest) = text.split_once(':')?;
                Some(rest.split('#').next().unwrap_or(rest).to_owned())
            }
            "query" => query.map(str::to_owned),
            "fragment" => fragment.map(str::to_owned),
            "authority" | "host" => authority.map(str::to_owned),
            "path" => Some(path.to_owned()),
            "lastPathSegment" => path
                .split('/')
                .filter(|segment| !segment.is_empty())
                .next_back()
                .map(str::to_owned),
            _ => return None,
        };

        Some(match value {
            Some(text) => DexValue::String(std::rc::Rc::from(text)),
            None => DexValue::Null,
        })
    }

    // cite: frameworks-base Uri.java#getPathSegments
    pub(crate) fn uri_path_segments(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<DexValue>> {
        let Some(path) = self.uri_component(invocation, "path") else {
            return Ok(None);
        };
        let segments: Vec<DexValue> = match path {
            DexValue::String(path) => path
                .split('/')
                .filter(|segment| !segment.is_empty())
                .map(|segment| DexValue::String(std::rc::Rc::from(segment.to_owned())))
                .collect(),
            _ => Vec::new(),
        };

        self.new_array_list(segments, depth).map(Some)
    }

    // cite: frameworks-base Uri.java#getQueryParameterNames, getQueryParameters
    pub(crate) fn uri_query_pairs(
        &self,
        invocation: &DexInvocation,
    ) -> Option<Vec<(String, String)>> {
        let query = match self.uri_component(invocation, "query")? {
            DexValue::String(query) => query,
            _ => return Some(Vec::new()),
        };

        Some(
            query
                .split('&')
                .filter(|pair| !pair.is_empty())
                .map(|pair| match pair.split_once('=') {
                    Some((name, value)) => (name.to_owned(), value.to_owned()),
                    None => (pair.to_owned(), String::new()),
                })
                .collect(),
        )
    }

    pub(crate) fn uri_to_string(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let value =
            self.read_stored_instance_field(&invocation.arguments[0], &uri_string_field())?;

        match value {
            DexValue::String(_) => Some(value),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => None,
        }
    }

    pub(crate) fn start_activity_target_class(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() < 2 {
            return None;
        }
        let intent = &invocation.arguments[1];
        if let Some(component) = self.read_stored_instance_field(
            intent,
            &DexFieldId {
                class_descriptor: "Landroid/content/Intent;".to_owned(),
                name: "mComponent".to_owned(),
                type_descriptor: "Landroid/content/ComponentName;".to_owned(),
            },
        ) {
            if matches!(component, DexValue::Null) {
                return None;
            }
            if let Some(DexValue::String(class_name)) = self.read_stored_instance_field(
                &component,
                &DexFieldId {
                    class_descriptor: "Landroid/content/ComponentName;".to_owned(),
                    name: "mClass".to_owned(),
                    type_descriptor: "Ljava/lang/String;".to_owned(),
                },
            ) {
                return Some(format!("L{};", class_name.replace('.', "/")));
            }
            return None;
        }

        let target_class = self.read_stored_instance_field(intent, &intent_target_class_field())?;
        class_reference_descriptor_from_value(&target_class).map(ToOwned::to_owned)
    }

    // cite: frameworks-base Instrumentation.java#execStartActivity
    fn start_activity_other_package(&self, invocation: &DexInvocation) -> Option<String> {
        let intent = invocation.arguments.get(1)?;
        let component = self.read_stored_instance_field(intent, &intent_component_field())?;
        let Some(DexValue::String(package)) =
            self.read_stored_instance_field(&component, &component_name_package_field())
        else {
            return None;
        };
        if self.package_name() == Some(&*package) {
            return None;
        }
        let session_installed = self.framework().app.borrow();
        let installed = self
            .installed_packages()
            .iter()
            .chain(session_installed.session_installed_packages.iter())
            .any(|artifact| artifact.package_name == *package);
        installed.then(|| package.to_string())
    }

    pub(crate) fn start_activity_from_intent(
        &self,
        invocation: &DexInvocation,
        result_target: Option<(DexValue, i32)>,
    ) -> Result<()> {
        if let Some(package_name) = self.start_activity_other_package(invocation) {
            self.framework()
                .app
                .borrow_mut()
                .host_actions
                .push(DexHostAction::LaunchPackage { package_name });
            return Ok(());
        }
        if let Some(class_descriptor) = self.start_activity_target_class(invocation) {
            self.post_main_thread_activity_task(ActivityTask::Launch(ActivityLaunch {
                class_descriptor,
                intent: invocation.arguments.get(1).cloned(),
                result_target,
                ..ActivityLaunch::default()
            }));
            return Ok(());
        }

        self.enqueue_host_action_for_implicit_intent(invocation)
    }

    fn enqueue_host_action_for_implicit_intent(&self, invocation: &DexInvocation) -> Result<()> {
        let Some(intent) = invocation.arguments.get(1) else {
            return Err(FenestraError::new(
                "Context.startActivity expected an Intent argument",
            ));
        };
        let Some(DexValue::String(action)) =
            self.read_stored_instance_field(intent, &intent_action_field())
        else {
            return Err(FenestraError::new(
                "Context.startActivity only supports explicit class Intents or ACTION_VIEW web Intents right now\nnext missing primitive: Android implicit Intent activity resolution",
            ));
        };

        if action != std::rc::Rc::from(ANDROID_INTENT_ACTION_VIEW) {
            return Err(FenestraError::new(format!(
                "Context.startActivity implicit Intent action is not implemented\naction: {action}\nnext missing primitive: Android implicit Intent activity resolution"
            )));
        }

        let Some(uri) = self.read_stored_instance_field(intent, &intent_data_uri_field()) else {
            return Err(FenestraError::new(
                "ACTION_VIEW Intent is missing a data Uri\nnext missing primitive: Android implicit Intent activity resolution",
            ));
        };
        let Some(DexValue::String(url)) =
            self.read_stored_instance_field(&uri, &uri_string_field())
        else {
            return Err(FenestraError::new(
                "ACTION_VIEW Intent data Uri has no parsed string\nnext missing primitive: Android Uri runtime storage",
            ));
        };

        if !is_host_browser_url(&url) {
            return Err(FenestraError::new(format!(
                "ACTION_VIEW Intent data is not a web URL\nurl: {url}\nnext missing primitive: Android non-browser ACTION_VIEW handling"
            )));
        }

        self.framework()
            .app
            .borrow_mut()
            .host_actions
            .push(DexHostAction::OpenBrowser {
                url: url.to_string(),
            });
        Ok(())
    }

    pub(crate) fn add_intent_filter_action(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let filter_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(action) = &invocation.arguments[1] else {
            return None;
        };

        self.framework()
            .app
            .borrow_mut()
            .intent_filter_actions
            .entry(filter_key)
            .or_default()
            .push(action.clone().to_string());

        Some(())
    }

    pub(crate) fn add_intent_filter_data_scheme(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let filter_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(scheme) = &invocation.arguments[1] else {
            return None;
        };

        self.framework()
            .app
            .borrow_mut()
            .intent_filter_data_schemes
            .entry(filter_key)
            .or_default()
            .push(scheme.to_string());

        Some(())
    }

    pub(crate) fn intent_filter_action_count(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let filter_key = map_identity_key(&invocation.arguments[0]);
        let count = self
            .framework()
            .app
            .borrow()
            .intent_filter_actions
            .get(&filter_key)
            .map(Vec::len)
            .unwrap_or(0);

        i32::try_from(count).ok()
    }

    pub(crate) fn recycler_view_set_adapter(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let field = DexFieldId {
            class_descriptor: "Landroidx/recyclerview/widget/RecyclerView;".to_owned(),
            type_descriptor: "Landroidx/recyclerview/widget/RecyclerView$Adapter;".to_owned(),
            name: "mAdapter".to_owned(),
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &field,
            invocation.arguments[1].clone(),
        )
        .then_some(())
    }

    pub(crate) fn tab_layout_new_tab(&self) -> DexValue {
        let id = self.alloc_object_id();

        DexValue::Reference(std::rc::Rc::from(format!(
            "Lcom/google/android/material/tabs/TabLayout$Tab;:{id}"
        )))
    }
}

pub(crate) fn is_host_browser_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}
