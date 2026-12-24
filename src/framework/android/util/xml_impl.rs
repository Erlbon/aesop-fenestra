use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
    pub(crate) fn dispatch_optional_object_void_method(
        &self,
        receiver: &DexValue,
        method_name: &str,
        proto: crate::dex::DexProto,
        arguments: Vec<DexValue>,
        depth: usize,
    ) -> Result<()> {
        let Some(class_descriptor) = value_class_descriptor(receiver) else {
            return Ok(());
        };
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto,
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        else {
            return Ok(());
        };
        let mut initial_arguments = Vec::with_capacity(arguments.len() + 1);
        initial_arguments.push(receiver.clone());
        initial_arguments.extend(arguments);
        match self.execute_method(None, &resolved, Some(&initial_arguments), depth + 1)? {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "optional callback `{method_name}` parked without a guest-thread scheduler"
                )))
            }
            result => Err(FenestraError::new(format!(
                "optional callback `{method_name}` did not complete normally\nresult: {result}"
            ))),
        }
    }

    fn new_sax_attributes(&self, attributes: &[crate::binary_xml::XmlAttribute]) -> DexValue {
        let id = self.alloc_object_id();
        let reference =
            DexValue::Reference(std::rc::Rc::from(format!("Lorg/xml/sax/Attributes;:{id}")));
        let entries = attributes
            .iter()
            .map(|attribute| (attribute.name.clone(), attribute.value.as_text()))
            .collect();
        self.framework()
            .io_net
            .borrow_mut()
            .sax_attributes
            .insert(map_identity_key(&reference), entries);
        reference
    }

    pub(crate) fn sax_parse(&self, invocation: &DexInvocation, depth: usize) -> Result<()> {
        let stream = invocation
            .arguments
            .first()
            .ok_or_else(|| FenestraError::new("Xml.parse requires an InputStream argument"))?;
        let handler = invocation
            .arguments
            .get(2)
            .ok_or_else(|| FenestraError::new("Xml.parse requires a ContentHandler argument"))?
            .clone();

        let stream_key = map_identity_key(stream);
        crate::framework::java::net::socket_io::fill_to_end(self, &stream_key);
        let bytes = self
            .framework()
            .io_net
            .borrow()
            .input_stream_values
            .get(&stream_key)
            .map(|stream| stream.bytes[stream.position.min(stream.bytes.len())..].to_vec())
            .ok_or_else(|| FenestraError::new("Xml.parse stream has no readable bytes"))?;
        let events = crate::binary_xml::parse_plain_xml(&bytes)?;

        let string_param = || "Ljava/lang/String;".to_owned();
        let void = |parameters: Vec<String>| crate::dex::DexProto {
            shorty: format!("V{}", "L".repeat(parameters.len())),
            return_type: "V".to_owned(),
            parameters,
        };

        self.dispatch_optional_object_void_method(
            &handler,
            "startDocument",
            void(Vec::new()),
            Vec::new(),
            depth,
        )?;

        for event in &events {
            match event {
                crate::binary_xml::XmlEvent::Start(element) => {
                    let attributes = self.new_sax_attributes(&element.attributes);
                    self.dispatch_optional_object_void_method(
                        &handler,
                        "startElement",
                        void(vec![
                            string_param(),
                            string_param(),
                            string_param(),
                            "Lorg/xml/sax/Attributes;".to_owned(),
                        ]),
                        vec![
                            DexValue::String(std::rc::Rc::from(String::new())),
                            DexValue::String(std::rc::Rc::from(
                                crate::binary_xml::local_name(&element.name).to_owned(),
                            )),
                            DexValue::String(std::rc::Rc::from(element.name.clone())),
                            attributes,
                        ],
                        depth,
                    )?;
                }
                crate::binary_xml::XmlEvent::End(element) => {
                    self.dispatch_optional_object_void_method(
                        &handler,
                        "endElement",
                        void(vec![string_param(), string_param(), string_param()]),
                        vec![
                            DexValue::String(std::rc::Rc::from(String::new())),
                            DexValue::String(std::rc::Rc::from(
                                crate::binary_xml::local_name(&element.name).to_owned(),
                            )),
                            DexValue::String(std::rc::Rc::from(element.name.clone())),
                        ],
                        depth,
                    )?;
                }
            }
        }

        self.dispatch_optional_object_void_method(
            &handler,
            "endDocument",
            void(Vec::new()),
            Vec::new(),
            depth,
        )
    }
}
