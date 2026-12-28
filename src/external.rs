//! Создание внешних объектов и правки в новой копии. Исполнение недоступно через MCP.
use super::{
    project::{Project, create, hash, read},
    *,
};
use std::{fs, path::Path};
const SCHEMA: &str = "ОсновнаяСхемаКомпоновкиДанных";
fn envelope(kind: &str, body: &str) -> String {
    format!(
        r#"﻿<?xml version="1.0" encoding="UTF-8"?>
<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" version="2.17">
<{kind} uuid="{}">{body}</{kind}>
</MetaDataObject>"#,
        uuid::Uuid::new_v4()
    )
}
fn make(path: &Path, name: &str, kind: &str, skd: Option<&[u8]>) -> Result<()> {
    if !name.starts_with(|c: char| c.is_alphabetic() || c == '_')
        || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
        || name.chars().count() > 80
    {
        return Err("Проверьте имя объекта".into());
    }
    let (tag, class) = match kind {
        "epf" if skd.is_none() => (
            "ExternalDataProcessor",
            "c3831ec8-d8d5-4f93-8a22-f9bfae07327f",
        ),
        "erf" => ("ExternalReport", "e41aff26-25cf-4bb6-b6c1-3f478a75f374"),
        _ => return Err("Укажите epf или erf. СКД доступна отчёту".into()),
    };
    if let Some(data) = skd {
        let xml = std::str::from_utf8(data).map_err(|_| "Ожидается UTF-8")?;
        if !dump::parse(xml)?
            .root_element()
            .has_tag_name("DataCompositionSchema")
        {
            return Err("Нужна схема компоновки данных".into());
        }
    }
    let extra = if skd.is_some() {
        format!(
            "<MainDataCompositionSchema>ExternalReport.{name}.Template.{SCHEMA}</MainDataCompositionSchema><DefaultSettingsForm/><AuxiliarySettingsForm/><DefaultVariantForm/><VariantsStorage/><SettingsStorage/>"
        )
    } else {
        String::new()
    };
    let children = if skd.is_some() {
        format!("<Template>{SCHEMA}</Template>")
    } else {
        String::new()
    };
    let body = format!(
        r#"<InternalInfo>
<xr:ContainedObject><xr:ClassId>{class}</xr:ClassId><xr:ObjectId>{}</xr:ObjectId></xr:ContainedObject>
<xr:GeneratedType name="{tag}Object.{name}" category="Object"><xr:TypeId>{}</xr:TypeId><xr:ValueId>{}</xr:ValueId></xr:GeneratedType>
</InternalInfo><Properties><Name>{name}</Name><Synonym><v8:item><v8:lang>ru</v8:lang><v8:content>{name}</v8:content></v8:item></Synonym><Comment/><DefaultForm/><AuxiliaryForm/>{extra}</Properties>
<ChildObjects>{children}</ChildObjects>"#,
        uuid::Uuid::new_v4(),
        uuid::Uuid::new_v4(),
        uuid::Uuid::new_v4()
    );
    fs::create_dir(path).map_err(|_| "Нужен новый каталог проекта")?;
    let dir = path.join(name);
    fs::create_dir_all(dir.join("Ext")).map_err(|_| "Не создан каталог объекта")?;
    create(&dir.join("Ext/ObjectModule.bsl"), b"\xef\xbb\xbf")?;
    if let Some(schema) = skd {
        let folder = dir.join("Templates");
        let ext = folder.join(SCHEMA).join("Ext");
        fs::create_dir_all(&ext).map_err(|_| "Не создан каталог схемы")?;
        let template = envelope(
            "Template",
            &format!(
                "<Properties><Name>{SCHEMA}</Name><Synonym/><Comment/><TemplateType>DataCompositionSchema</TemplateType></Properties>"
            ),
        );
        create(&folder.join(format!("{SCHEMA}.xml")), template.as_bytes())?;
        create(&ext.join("Template.xml"), schema)?;
    }
    create(
        &path.join(format!("{name}.xml")),
        envelope(tag, &body).as_bytes(),
    )
}
// Копируем только обычные файлы автономного дерева. Ссылки не должны уводить за границы проекта.
fn copy_tree(from: &Path, to: &Path, target: &Path, data: &[u8]) -> Result<()> {
    fs::create_dir(to).map_err(|_| "Нужен новый каталог результата")?;
    for e in fs::read_dir(from).map_err(|_| "Не удалось прочитать проект")?
    {
        let entry = e.map_err(|_| "Ошибка чтения")?;
        let p = entry.path();
        let dest = to.join(entry.file_name());
        if !p.canonicalize().is_ok_and(|v| v == p) || p.is_symlink() {
            return Err("Ссылки в проекте запрещены".into());
        }
        if p.is_dir() {
            copy_tree(&p, &dest, target, data)?
        } else if p == target {
            create(&dest, data)?
        } else if p.is_file() {
            create(&dest, &read(&p)?)?
        }
    }
    Ok(())
}
pub fn call(project: &Project, name: &str, a: &Value) -> Result<Value> {
    let get = |k: &str| a[k].as_str().unwrap_or_default();
    if name == "external_init" {
        let skd = if a.get("schema_path").is_some() {
            Some(read(&project.path(get("schema_path"))?)?)
        } else {
            None
        };
        make(
            &project.path(get("output"))?,
            get("name"),
            get("kind"),
            skd.as_deref(),
        )?;
        return Ok(json!({"manifest":format!("{}/{}.xml",get("output"),get("name"))}));
    }
    let dir = project.path(get("directory"))?;
    let target = project.path(&format!("{}/{}", get("directory"), get("path")))?;
    if !matches!(
        target.extension().and_then(|e| e.to_str()),
        Some("xml" | "bsl")
    ) {
        return Err("Доступны XML и BSL".into());
    }
    let bytes = read(&target)?;
    let sha = hash(&bytes);
    if name == "external_read" {
        return Ok(
            json!({"sha256":sha,"content":std::str::from_utf8(&bytes).map_err(|_|"Ожидается UTF-8")?}),
        );
    }
    if sha != get("expected_sha256") {
        return Err("Файл изменился. Повторите чтение".into());
    }
    let out = project.path(get("output"))?;
    if out.starts_with(&dir) {
        return Err("Копия должна находиться вне исходного каталога".into());
    }
    if get("path").ends_with(".xml") {
        dump::parse(get("content"))?;
    }
    copy_tree(&dir, &out, &target, get("content").as_bytes())?;
    Ok(json!({"directory":get("output"),"sha256":hash(get("content").as_bytes())}))
}
