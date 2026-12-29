//! Only explicitly configured report files are visible to the agent.
use crate::*;
use std::path::PathBuf;
#[derive(Clone, Default)]
pub struct Reports {
    pub sarif: Option<PathBuf>,
    pub junit: Option<PathBuf>,
}
impl Reports {
    pub fn open(sarif: &str, junit: &str) -> Result<Self> {
        let path = |p: &str| -> Result<Option<PathBuf>> {
            if p.is_empty() {
                return Ok(None);
            }
            let file = std::fs::canonicalize(p).map_err(|_| "Нет файла отчёта")?;
            if !file.is_file() {
                return Err("Укажите файл отчёта".into());
            }
            Ok(Some(file))
        };
        Ok(Self {
            sarif: path(sarif)?,
            junit: path(junit)?,
        })
    }
    pub fn read(&self, name: &str, a: &Value) -> Result<Value> {
        let path = if name == "test_report" {
            &self.junit
        } else {
            &self.sarif
        };
        let data = dump::read(path.as_deref().ok_or("Нет отчёта")?)?;
        let mut rows = vec![];
        if name == "test_report" {
            let xml = dump::parse(&data)?;
            if !matches!(
                xml.root_element().tag_name().name(),
                "testsuite" | "testsuites"
            ) {
                return Err("Ожидался JUnit".into());
            }
            let mut failed = 0;
            let mut total = 0;
            let mut skipped = 0;
            for case in xml.descendants().filter(|n| n.has_tag_name("testcase")) {
                total += 1;
                let issue = case
                    .children()
                    .find(|c| matches!(c.tag_name().name(), "failure" | "error" | "skipped"));
                let status = issue.map_or("passed", |c| c.tag_name().name());
                if status == "skipped" {
                    skipped += 1
                }
                if matches!(status, "failure" | "error") {
                    failed += 1
                } else if a["mode"] == "failed" {
                    continue;
                }
                rows.push(json!({"test":case.attribute("name"),"suite":case.attribute("classname"),"time":case.attribute("time"),"status":status,"message":issue.and_then(|c|c.attribute("message").or(c.text()))}))
            }
            let mut v = insights::page(rows, a);
            v["summary"] = json!({"tests":total,"failed":failed,"skipped":skipped});
            return Ok(v);
        }
        let report: Value = serde_json::from_str(data.trim_start_matches('\u{feff}'))
            .map_err(|_| "Ошибка JSON отчёта")?;
        for run in report["runs"].as_array().ok_or("Ожидался SARIF")? {
            for item in run["results"].as_array().into_iter().flatten() {
                let loc = &item["locations"][0]["physicalLocation"];
                let path = &loc["artifactLocation"]["uri"];
                if a.get("path").is_some_and(|p| p != path)
                    || a.get("rule").is_some_and(|r| r != &item["ruleId"])
                {
                    continue;
                }
                rows.push(json!({"path":path,"rule":item["ruleId"],"level":item["level"],"line":loc["region"]["startLine"],"column":loc["region"]["startColumn"],"message":item["message"]["text"]}))
            }
        }
        Ok(insights::page(rows, a))
    }
}
