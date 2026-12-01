//! Expand immutable schema snapshots from the changed type definitions.
use crate::schema_wire::TypeDef;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::Path;

type BuildResult<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Changes<T> {
    set: BTreeMap<String, T>,
    remove: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Descriptor {
    changes: Changes<Value>,
    sha256: String,
    #[serde(default)]
    compact: bool,
    #[serde(default)]
    newline: bool,
    #[serde(default)]
    type_order: Option<Vec<String>>,
    #[serde(default)]
    epoch_first: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Signature {
    changes: Option<Changes<String>>,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Epoch {
    descriptor: Option<Descriptor>,
    signature: Signature,
}

impl<T> Changes<T> {
    fn apply(self, types: &mut BTreeMap<String, T>) -> io::Result<()> {
        for name in self.remove {
            if self.set.contains_key(&name) || types.remove(&name).is_none() {
                return Err(io::Error::other(format!("invalid removed type {name}")));
            }
        }
        types.extend(self.set);
        Ok(())
    }
}

impl Descriptor {
    fn write(
        self,
        output: &Path,
        epoch: u32,
        types: &mut BTreeMap<String, Value>,
    ) -> BuildResult<()> {
        self.changes.apply(types)?;
        let current: Map<String, Value> = if let Some(order) = &self.type_order {
            let ordered = order.iter().map(|name| {
                let definition = types
                    .get(name)
                    .ok_or_else(|| io::Error::other(format!("unknown descriptor type {name}")))?;
                Ok((name.clone(), definition.clone()))
            });
            let current: Map<String, Value> = ordered.collect::<io::Result<_>>()?;
            if order.len() != types.len() || current.len() != types.len() {
                return Err(io::Error::other("invalid frozen type order").into());
            }
            current
        } else {
            types.iter().map(|(a, b)| (a.clone(), b.clone())).collect()
        };
        let shape = json!({"types": current});
        let mut envelope = Map::new();
        if self.epoch_first {
            envelope.insert("schema_version".into(), epoch.into());
            envelope.insert("schema".into(), shape);
        } else {
            envelope.insert("schema".into(), shape);
            envelope.insert("schema_version".into(), epoch.into());
        }
        let mut bytes = if self.compact {
            serde_json::to_vec(&envelope)?
        } else {
            serde_json::to_vec_pretty(&envelope)?
        };
        if self.newline {
            bytes.push(b'\n');
        }
        write_snapshot(&output.join(format!("{epoch}.json")), &bytes, &self.sha256)?;
        Ok(())
    }
}

impl Signature {
    fn write(
        self,
        output: &Path,
        epoch: u32,
        types: &BTreeMap<String, Value>,
        legacy: &mut BTreeMap<String, String>,
    ) -> BuildResult<()> {
        let mut text = format!("schema_version={epoch}\n");
        match self.changes {
            Some(changes) => {
                changes.apply(legacy)?;
                for (name, body) in legacy {
                    writeln!(text, "{name}: {body}")?;
                }
            }
            None => {
                for (name, body) in types {
                    let definition: TypeDef = serde_json::from_value(body.clone())?;
                    writeln!(text, "{name}: {definition:?}")?;
                }
            }
        }
        write_snapshot(
            &output.join(format!("{epoch}.txt")),
            text.as_bytes(),
            &self.sha256,
        )?;
        Ok(())
    }
}

fn write_snapshot(path: &Path, bytes: &[u8], sha256: &str) -> io::Result<()> {
    let actual = format!("{:x}", Sha256::digest(bytes));
    if actual != sha256 {
        return Err(io::Error::other(format!(
            "frozen snapshot {} has checksum {actual}, expected {sha256}",
            path.display()
        )));
    }
    fs::write(path, bytes)
}

pub(crate) fn expand(output: &Path) -> BuildResult<()> {
    let output = output.join("frozen-schema");
    match fs::remove_dir_all(&output) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => (),
    }
    fs::create_dir_all(&output)?;
    let mut patches = Vec::new();
    for entry in fs::read_dir("schema/history")? {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let epoch: u32 = path
            .file_stem()
            .and_then(|name| name.to_str())
            .ok_or_else(|| io::Error::other("expected numeric schema epoch name"))?
            .parse()?;
        patches.push((epoch, path));
    }
    patches.sort_by_key(|(epoch, _)| *epoch);
    let mut types = BTreeMap::new();
    let mut signatures = BTreeMap::new();
    let mut current = None;
    for (epoch, path) in patches {
        let record: Epoch = serde_json::from_slice(&fs::read(path)?)?;
        if let Some(descriptor) = record.descriptor {
            current = Some((epoch, descriptor.sha256.clone()));
            descriptor.write(&output, epoch, &mut types)?;
        }
        record
            .signature
            .write(&output, epoch, &types, &mut signatures)?;
    }
    let (epoch, digest) = current.ok_or_else(|| io::Error::other("missing current descriptor"))?;
    let compact =
        serde_json::to_vec(&json!({"schema": {"types": types}, "schema_version": epoch}))?;
    fs::write(output.join("current.compact.json"), compact)?;
    fs::write(output.join("current.sha256"), digest)?;
    Ok(())
}
