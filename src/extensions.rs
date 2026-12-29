//! Принадлежность определяет ближайший манифест. Вложенная конфигурация
//! не должна подменять одноимённый объект основной базы.
use super::{
    dump::{field, parse, read},
    *,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
pub struct Layout {
    roots: BTreeMap<PathBuf, Option<String>>,
    pub entries: Vec<Value>,
}
impl Layout {
    pub fn discover(root: &Path, files: &[PathBuf]) -> Result<Self> {
        let mut roots = BTreeMap::new();
        for p in files
            .iter()
            .filter(|p| p.ends_with("Configuration/Configuration.mdo"))
        {
            if let Some(dir) = p.parent().and_then(Path::parent) {
                roots.insert(dir.to_owned(), None);
            }
        }
        let mut entries = vec![];
        let mut found = vec![];
        for path in files.iter().filter(|p| {
            p.file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("Configuration.xml"))
        }) {
            let dir = path.parent().unwrap();
            // Даже ошибочный манифест отделяет поддерево от родительской выгрузки.
            roots.insert(dir.to_owned(), None);
            let Ok(s) = read(path) else { continue };
            let Ok(xml) = parse(&s) else { continue };
            let Some(p) = xml.descendants().find(|n| {
                n.has_tag_name("Properties")
                    && n.parent().is_some_and(|n| n.has_tag_name("Configuration"))
            }) else {
                continue;
            };
            let purpose = field(p, "ConfigurationExtensionPurpose").trim();
            let name = field(p, "Name").trim();
            if name.is_empty()
                || !(field(p, "ObjectBelonging").trim() == "Adopted" || !purpose.is_empty())
            {
                continue;
            }
            found.push((dir.to_owned(), name.to_owned(), purpose.to_owned()));
        }
        // Поддерживаем старые выгрузки без манифеста в Расширения/<имя>.
        for folder in ["Расширения", "Extensions"] {
            let base = root.join(folder);
            if !base.is_dir() || !base.canonicalize().is_ok_and(|p| p == base) {
                continue;
            }
            for e in std::fs::read_dir(base).map_err(|_| "Ошибка каталога расширений")?
            {
                let entry = e.map_err(|_| "Ошибка чтения расширения")?;
                let dir = entry.path();
                if !roots.contains_key(&dir)
                    && dir.is_dir()
                    && dir.canonicalize().is_ok_and(|p| p == dir)
                {
                    found.push((
                        dir,
                        entry.file_name().to_string_lossy().into_owned(),
                        String::new(),
                    ))
                }
            }
        }
        found.sort();
        let mut counts = BTreeMap::new();
        for (_, n, _) in &found {
            *counts.entry(n.clone()).or_insert(0) += 1;
        }
        for (dir, name, purpose) in found {
            let rel = dir
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let key = if counts[&name] > 1 {
                format!("{name}@/{rel}")
            } else {
                name.clone()
            };
            roots.insert(dir, Some(key.clone()));
            entries.push(json!({"extension":key,"name":name,"path":rel,"purpose":purpose}))
        }
        Ok(Self { roots, entries })
    }
    pub fn owner(&self, path: &Path) -> Option<(&Path, Option<&str>)> {
        path.ancestors().find_map(|p| {
            self.roots
                .get_key_value(p)
                .map(|(k, v)| (k.as_path(), v.as_deref()))
        })
    }
    pub fn select<'a>(&'a self, root: &'a Path, args: &Value) -> Result<&'a Path> {
        let Some(key) = args["extension"].as_str() else {
            return Ok(root);
        };
        self.roots
            .iter()
            .find(|(_, name)| name.as_deref() == Some(key))
            .map(|(p, _)| p.as_path())
            .ok_or("Уточните extension через list_extensions".into())
    }
    pub fn annotate(&self, root: &Path, mut hits: Value) -> Value {
        if let Some(rows) = hits.as_array_mut() {
            for row in rows {
                if let Some((_, Some(key))) =
                    self.owner(&root.join(row["path"].as_str().unwrap_or_default()))
                {
                    row["extension"] = json!(key)
                }
            }
        }
        hits
    }
}
