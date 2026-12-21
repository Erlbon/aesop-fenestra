use crate::framework::android::content::intent::{
    component_name_package_field, intent_component_field,
};
use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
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
        let class_name = descriptor
            .strip_prefix('L')
            .and_then(|s| s.strip_suffix(';'))
            .unwrap_or(descriptor)
            .replace('/', ".");
        let component = crate::framework::android::content::intent::allocate_component_name(
            self,
            &pkg,
            &class_name,
        );
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &DexFieldId {
                class_descriptor: "Landroid/content/Intent;".to_owned(),
                name: "mComponent".to_owned(),
                type_descriptor: "Landroid/content/ComponentName;".to_owned(),
            },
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
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &DexFieldId {
                class_descriptor: "Landroid/content/Intent;".to_owned(),
                type_descriptor: "Ljava/lang/String;".to_owned(),
                name: "mType".to_owned(),
            },
            mime_type,
        );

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
    pub(crate) fn uri_path_segments(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let DexValue::String(path) = self.uri_component(invocation, "path")? else {
            return Some(self.allocate_tracked_list(Vec::new()));
        };
        let segments: Vec<DexValue> = path
            .split('/')
            .filter(|segment| !segment.is_empty())
            .map(|segment| DexValue::String(std::rc::Rc::from(segment.to_owned())))
            .collect();

        Some(self.allocate_tracked_list(segments))
    }

    fn allocate_tracked_list(&self, values: Vec<DexValue>) -> DexValue {
        let list = self.allocate_object("Ljava/util/ArrayList;".to_owned());
        self.framework()
            .collections
            .borrow_mut()
            .list_entries
            .insert(map_identity_key(&list), values);

        list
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
        depth: usize,
    ) -> Result<()> {
        if let Some(package_name) = self.start_activity_other_package(invocation) {
            self.framework()
                .app
                .borrow_mut()
                .host_actions
                .push(DexHostAction::LaunchPackage { package_name });
            return Ok(());
        }
        if let Some(target) = self.start_activity_target_class(invocation) {
            let launch_intent = invocation.arguments.get(1).cloned();
            self.start_activity_on_create(&target, launch_intent, depth + 1)?;
            return Ok(());
        }

        self.enqueue_host_action_for_implicit_intent(invocation)
    }

    fn enqueue_host_action_for_implicit_intent(&self, invocation: &DexInvocation) -> Result<()> {
        let Some(intent) = invocation.arguments.get(1) else {
            return Err(WinedroidError::new(
                "Context.startActivity expected an Intent argument",
            ));
        };
        let Some(DexValue::String(action)) =
            self.read_stored_instance_field(intent, &intent_action_field())
        else {
            return Err(WinedroidError::new(
                "Context.startActivity only supports explicit class Intents or ACTION_VIEW web Intents right now\nnext missing primitive: Android implicit Intent activity resolution",
            ));
        };

        if action != std::rc::Rc::from(ANDROID_INTENT_ACTION_VIEW) {
            return Err(WinedroidError::new(format!(
                "Context.startActivity implicit Intent action is not implemented\naction: {action}\nnext missing primitive: Android implicit Intent activity resolution"
            )));
        }

        let Some(uri) = self.read_stored_instance_field(intent, &intent_data_uri_field()) else {
            return Err(WinedroidError::new(
                "ACTION_VIEW Intent is missing a data Uri\nnext missing primitive: Android implicit Intent activity resolution",
            ));
        };
        let Some(DexValue::String(url)) =
            self.read_stored_instance_field(&uri, &uri_string_field())
        else {
            return Err(WinedroidError::new(
                "ACTION_VIEW Intent data Uri has no parsed string\nnext missing primitive: Android Uri runtime storage",
            ));
        };

        if !is_host_browser_url(&url) {
            return Err(WinedroidError::new(format!(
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
