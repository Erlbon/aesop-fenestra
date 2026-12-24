use std::rc::Rc;

use crate::binary_xml::{parse_binary_xml, parse_binary_xml_texts, XmlEvent, XmlStartElement};
use crate::error::{FenestraError, Result};
use crate::framework::android::content::res::impls::xml_value_resource_id;
use crate::framework::vm::FrameworkVm;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CertificateSource {
    System,
    Resource(Rc<[u8]>),
}

#[derive(Debug)]
struct ConfigEntry {
    parent: Option<usize>,
    domains: Vec<Domain>,
    trust_anchors: Option<Vec<CertificateSource>>,
}

#[derive(Debug)]
struct Domain {
    hostname: String,
    subdomains_included: bool,
}

#[derive(Debug, Default)]
pub(crate) struct NetworkSecurityConfig {
    base_anchors: Option<Vec<CertificateSource>>,
    entries: Vec<ConfigEntry>,
}

impl NetworkSecurityConfig {
    // cite: frameworks-base ManifestConfigSource.java#getConfigSource
    pub(crate) fn load(vm: &dyn FrameworkVm) -> Result<Self> {
        let Some(resource_id) = vm.network_security_config() else {
            return Ok(Self::default());
        };
        let xml = read_resource(vm, resource_id)?;
        Self::parse(&xml, |id| read_resource(vm, id))
    }

    // cite: frameworks-base XmlConfigSource.java#parseNetworkSecurityConfig, parseConfigEntry, parseTrustAnchors, parseDomain
    pub(crate) fn parse(xml: &[u8], read: impl Fn(u32) -> Result<Vec<u8>>) -> Result<Self> {
        let events = parse_binary_xml(xml)?;
        let texts = parse_binary_xml_texts(xml)?;
        let mut config = Self::default();
        let mut open_entries: Vec<usize> = Vec::new();
        let mut path: Vec<&str> = Vec::new();

        for (index, event) in events.iter().enumerate() {
            let element = match event {
                XmlEvent::Start(element) => element,
                XmlEvent::End(element) => {
                    path.pop();
                    if element.name == "domain-config" {
                        open_entries.pop();
                    }
                    continue;
                }
            };
            let in_debug_overrides = path.contains(&"debug-overrides");
            let in_base = path.contains(&"base-config");
            path.push(&element.name);
            if in_debug_overrides {
                continue;
            }
            match element.name.as_str() {
                "domain-config" => {
                    config.entries.push(ConfigEntry {
                        parent: open_entries.last().copied(),
                        domains: Vec::new(),
                        trust_anchors: None,
                    });
                    open_entries.push(config.entries.len() - 1);
                }
                "domain" => {
                    let text = texts
                        .iter()
                        .find(|(start, _)| *start == index)
                        .map(|(_, text)| text.trim().to_ascii_lowercase())
                        .ok_or_else(|| FenestraError::new("Domain name missing"))?;
                    let entry = *open_entries.last().ok_or_else(|| {
                        FenestraError::new("domain element not allowed outside domain-config")
                    })?;
                    config.entries[entry].domains.push(Domain {
                        hostname: text,
                        subdomains_included: element
                            .attribute("includeSubdomains")
                            .and_then(|attribute| attribute.value.as_bool())
                            .unwrap_or(false),
                    });
                }
                "trust-anchors" => {
                    if let Some(anchors) = config.open_anchors(in_base, &open_entries) {
                        *anchors = Some(Vec::new());
                    }
                }
                "certificates" => {
                    let source = certificate_source(element, &read)?;
                    if let Some(Some(anchors)) = config.open_anchors(in_base, &open_entries) {
                        if !anchors.contains(&source) {
                            anchors.push(source);
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(config)
    }

    fn open_anchors(
        &mut self,
        in_base: bool,
        open_entries: &[usize],
    ) -> Option<&mut Option<Vec<CertificateSource>>> {
        if in_base {
            return Some(&mut self.base_anchors);
        }
        let entry = *open_entries.last()?;
        Some(&mut self.entries[entry].trust_anchors)
    }

    // cite: frameworks-base ApplicationConfig.java#getConfigForHostname
    // cite: frameworks-base NetworkSecurityConfig.java#getEffectiveCertificatesEntryRefs, getDefaultBuilder
    pub(crate) fn certificate_sources(&self, hostname: &str) -> Vec<CertificateSource> {
        let hostname = hostname.to_ascii_lowercase();
        let hostname = hostname.strip_suffix('.').unwrap_or(&hostname);
        let mut entry = self
            .entries
            .iter()
            .enumerate()
            .flat_map(|(index, entry)| entry.domains.iter().map(move |domain| (index, domain)))
            .filter(|(_, domain)| domain.matches(hostname))
            .max_by_key(|(_, domain)| domain.hostname.len())
            .map(|(index, _)| index);
        while let Some(index) = entry {
            if let Some(anchors) = &self.entries[index].trust_anchors {
                return anchors.clone();
            }
            entry = self.entries[index].parent;
        }
        self.base_anchors
            .clone()
            .unwrap_or_else(|| vec![CertificateSource::System])
    }
}

impl Domain {
    fn matches(&self, hostname: &str) -> bool {
        if hostname == self.hostname {
            return true;
        }
        self.subdomains_included
            && hostname
                .strip_suffix(&self.hostname)
                .is_some_and(|prefix| prefix.ends_with('.'))
    }
}

// cite: frameworks-base XmlConfigSource.java#parseCertificatesEntry
fn certificate_source(
    element: &XmlStartElement,
    read: &impl Fn(u32) -> Result<Vec<u8>>,
) -> Result<CertificateSource> {
    let value = &element
        .attribute("src")
        .ok_or_else(|| FenestraError::new("certificates element missing src attribute"))?
        .value;
    if let Some(resource_id) = xml_value_resource_id(value) {
        return Ok(CertificateSource::Resource(Rc::from(read(
            resource_id as u32,
        )?)));
    }
    match value.as_text().as_str() {
        "system" | "user" => Ok(CertificateSource::System),
        other => Err(FenestraError::new(format!(
            "Unknown certificates src `{other}`. Should be one of system|user|@resourceVal"
        ))),
    }
}

fn read_resource(vm: &dyn FrameworkVm, resource_id: u32) -> Result<Vec<u8>> {
    vm.read_raw_resource_with_path(resource_id as i32)?
        .map(|(_, bytes)| bytes)
        .ok_or_else(|| {
            FenestraError::new(format!(
                "network security resource 0x{resource_id:08x} was not found in the APK"
            ))
        })
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{CertificateSource, NetworkSecurityConfig};

    const NO_INDEX: u32 = u32::MAX;
    const STRING: u8 = 3;
    const REFERENCE: u8 = 1;
    const BOOLEAN: u8 = 0x12;

    #[derive(Default)]
    struct Document {
        strings: Vec<String>,
        chunks: Vec<u8>,
    }

    impl Document {
        fn string(&mut self, text: &str) -> u32 {
            if let Some(index) = self.strings.iter().position(|known| known == text) {
                return index as u32;
            }
            self.strings.push(text.to_owned());
            (self.strings.len() - 1) as u32
        }

        fn chunk(&mut self, kind: u16, payload: &[u32]) {
            self.chunks.extend(kind.to_le_bytes());
            self.chunks.extend(16u16.to_le_bytes());
            let size = 16 + 4 * payload.len() as u32;
            for word in [size, 1, NO_INDEX].iter().chain(payload) {
                self.chunks.extend(word.to_le_bytes());
            }
        }

        fn start(&mut self, name: &str, attribute: Option<(&str, u8, u32)>) {
            let name = self.string(name);
            let count = u32::from(attribute.is_some());
            let mut payload = vec![NO_INDEX, name, 20 | 20 << 16, count, 0];
            if let Some((attribute, kind, data)) = attribute {
                let attribute = self.string(attribute);
                let raw = if kind == STRING { data } else { NO_INDEX };
                payload.extend([NO_INDEX, attribute, raw, 8 | u32::from(kind) << 24, data]);
            }
            self.chunk(0x0102, &payload);
        }

        fn text(&mut self, text: &str) {
            let index = self.string(text);
            self.chunk(0x0104, &[index, 8, 0]);
        }

        fn end(&mut self, name: &str) {
            let name = self.string(name);
            self.chunk(0x0103, &[NO_INDEX, name]);
        }

        fn certificates(&mut self, resource: Option<u32>) {
            let system = self.string("system");
            let value = resource.map_or((STRING, system), |id| (REFERENCE, id));
            self.start("certificates", Some(("src", value.0, value.1)));
            self.end("certificates");
        }

        fn finish(self) -> Vec<u8> {
            let mut data = Vec::new();
            let mut offsets = Vec::new();
            for text in &self.strings {
                offsets.push(data.len() as u32);
                data.extend([text.len() as u8, text.len() as u8]);
                data.extend(text.as_bytes());
                data.push(0);
            }
            data.resize(data.len().next_multiple_of(4), 0);
            let strings_start = 28 + 4 * offsets.len() as u32;
            let pool_size = strings_start + data.len() as u32;
            let total = 8 + pool_size + self.chunks.len() as u32;
            let mut out = Vec::new();
            for word in [
                3 | 8 << 16,
                total,
                1 | 28 << 16,
                pool_size,
                offsets.len() as u32,
                0,
                0x100,
                strings_start,
                0,
            ]
            .iter()
            .chain(&offsets)
            {
                out.extend(u32::to_le_bytes(*word));
            }
            out.extend(data);
            out.extend(self.chunks);
            out
        }
    }

    // cite: frameworks-base ApplicationConfig.java#getConfigForHostname
    // cite: frameworks-base NetworkSecurityConfig.java#getEffectiveCertificatesEntryRefs
    #[test]
    fn network_security_trusts_an_app_certificate_only_for_the_domain_that_names_it() {
        let mut xml = Document::default();
        xml.start("network-security-config", None);
        xml.start("domain-config", None);
        xml.start("domain", Some(("includeSubdomains", BOOLEAN, 1)));
        xml.text("Video.example.com");
        xml.end("domain");
        xml.start("trust-anchors", None);
        xml.certificates(None);
        xml.certificates(Some(0x7f11_0000));
        xml.end("trust-anchors");
        xml.start("domain-config", None);
        xml.start("domain", None);
        xml.text("inner.video.example.com");
        xml.end("domain");
        xml.end("domain-config");
        xml.end("domain-config");
        xml.start("debug-overrides", None);
        xml.start("trust-anchors", None);
        xml.certificates(Some(0x7f11_0001));
        xml.end("trust-anchors");
        xml.end("debug-overrides");
        xml.end("network-security-config");
        let config = NetworkSecurityConfig::parse(&xml.finish(), |id| Ok(vec![id as u8]))
            .expect("network security config");

        let with_app_certificate = vec![
            CertificateSource::System,
            CertificateSource::Resource(Rc::from([0u8])),
        ];
        for host in [
            "video.example.com",
            "a.video.example.com",
            "inner.video.example.com",
        ] {
            assert_eq!(
                config.certificate_sources(host),
                with_app_certificate,
                "{host}"
            );
        }
        for host in ["example.com", "notvideo.example.com"] {
            assert_eq!(
                config.certificate_sources(host),
                vec![CertificateSource::System],
                "{host}"
            );
        }
    }
}
