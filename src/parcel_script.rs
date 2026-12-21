use crate::dex_interpreter::DexValue;
use crate::error::{Result, WinedroidError};
use crate::framework::android::os::parcel::write_interface_token_header;
use crate::framework::state::{BinderState, ParcelData};
use crate::framework::vm::FrameworkVm;

const SAFE_PARCEL_OBJECT_MAGIC: i32 = 20293;
const SAFE_PARCEL_LONG_HEADER: i32 = 0xFFFF_0000_u32 as i32;

pub(crate) fn build_parcel(
    client: &dyn FrameworkVm,
    interface_descriptor: Option<&str>,
    script: &str,
) -> Result<ParcelData> {
    let mut data = ParcelData::default();
    for item in split_items(script) {
        match item.split_once(':').unwrap_or((item, "")) {
            ("token", explicit) => {
                let descriptor = if explicit.is_empty() {
                    interface_descriptor
                } else {
                    Some(explicit)
                }
                .ok_or_else(|| {
                    WinedroidError::new(
                        "parcel item `token` needs a binder with an interface descriptor or `token:<descriptor>`",
                    )
                })?;
                write_interface_token_header(&mut data, descriptor);
            }
            ("binder", descriptor) => write_local_binder(client, &mut data, descriptor)?,
            ("int", value) => data.write_i32(parse_int(value)?),
            ("string", value) => data.write_string(Some(value)),
            ("null-string", "") => data.write_string(None),
            _ if item.starts_with("safe[") && item.ends_with(']') => {
                write_safe_parcelable(&mut data, &item["safe[".len()..item.len() - 1])?;
            }
            _ => {
                return Err(WinedroidError::new(format!(
                    "unknown parcel item `{item}` (token, binder:<descriptor>, int:<n>, string:<text>, null-string, safe[<id>=int|bool|string|scopes:<value>;...])"
                )))
            }
        }
    }
    Ok(data)
}

fn split_items(script: &str) -> impl Iterator<Item = &str> {
    script
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
}

fn split_fields(fields: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0_usize;
    let mut start = 0;
    for (index, character) in fields.char_indices() {
        match character {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => {
                parts.push(&fields[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&fields[start..]);
    parts.retain(|part| !part.is_empty());
    parts
}

// cite: frameworks-base Account.java#writeToParcel
fn write_account(data: &mut ParcelData, value: &str) -> Result<()> {
    let (name, account_type) = value
        .split_once('|')
        .ok_or_else(|| WinedroidError::new(format!("account `{value}` is not <name>|<type>")))?;
    data.write_string(Some(name));
    data.write_string(Some(account_type));
    data.write_string(None);
    Ok(())
}

fn parse_int(value: &str) -> Result<i32> {
    value
        .parse()
        .map_err(|_| WinedroidError::new(format!("parcel value `{value}` is not an integer")))
}

fn write_local_binder(
    client: &dyn FrameworkVm,
    data: &mut ParcelData,
    descriptor: &str,
) -> Result<()> {
    let binder = client.allocate_object("Landroid/os/Binder;".to_owned());
    let DexValue::Object(object) = &binder else {
        return Err(WinedroidError::new("client VM did not allocate a Binder"));
    };
    let cookie = object.id;
    let mut state = client.framework().parcel.borrow_mut();
    state.binders.insert_value(
        &binder,
        BinderState {
            owner: DexValue::Null,
            descriptor: (!descriptor.is_empty()).then(|| descriptor.into()),
            host_callback: true,
        },
    );
    state.local_binders.insert(cookie, binder);
    data.write_strong_binder(cookie);
    Ok(())
}

fn write_safe_parcelable(data: &mut ParcelData, fields: &str) -> Result<()> {
    data.write_i32(SAFE_PARCEL_LONG_HEADER | SAFE_PARCEL_OBJECT_MAGIC);
    let size_at = data.position();
    data.write_i32(0);
    let body_start = data.position();
    for field in split_fields(fields) {
        let (id, typed) = field.split_once('=').ok_or_else(|| {
            WinedroidError::new(format!("safe field `{field}` is not id=type:value"))
        })?;
        let id = id
            .parse::<u16>()
            .map_err(|_| WinedroidError::new(format!("safe field id `{id}` is not a number")))?;
        let header_at = data.position();
        data.write_i32(0);
        let value_start = data.position();
        match typed.split_once(':') {
            _ if typed.starts_with("safe[") && typed.ends_with(']') => {
                write_safe_parcelable(data, &typed["safe[".len()..typed.len() - 1])?;
            }
            Some(("account", value)) => write_account(data, value)?,
            Some(("int" | "bool", value)) => data.write_i32(parse_int(value)?),
            Some(("string", value)) => data.write_string(Some(value)),
            Some(("scopes", uris)) => {
                let uris: Vec<&str> = uris.split('|').filter(|uri| !uri.is_empty()).collect();
                data.write_i32(i32::try_from(uris.len()).unwrap_or(i32::MAX));
                for uri in uris {
                    data.write_i32(1);
                    write_safe_parcelable(data, &format!("1=int:1;2=string:{uri}"))?;
                }
            }
            _ => {
                return Err(WinedroidError::new(format!(
                    "safe field value `{typed}` is not int:<n>, bool:<0|1>, string:<text>, scopes:<uri>|<uri>, account:<name>|<type> or safe[...]"
                )))
            }
        }
        let end = data.position();
        let size = i32::try_from(end - value_start)
            .map_err(|_| WinedroidError::new("safe field is too large"))?;
        data.set_position(header_at);
        data.write_i32(size << 16 | i32::from(id));
        data.set_position(end);
    }
    let end = data.position();
    let body_size = i32::try_from(end - body_start)
        .map_err(|_| WinedroidError::new("safe parcelable is too large"))?;
    data.set_position(size_at);
    data.write_i32(body_size);
    data.set_position(end);
    Ok(())
}
