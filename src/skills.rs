use super::*;

macro_rules! catalog {
    ($($name:literal),+) => {
        pub const ALL: &[(&str,&str)] = &[
            $(($name,include_str!(concat!("../skills/",$name,"/SKILL.md")))),+
        ];
    }
}

catalog!(
    "mcp-1c",
    "mcp-1c-analysis",
    "mcp-1c-query",
    "mcp-1c-review",
    "mcp-1c-metadata",
    "mcp-1c-bsl",
    "mcp-1c-forms",
    "mcp-1c-skd",
    "mcp-1c-extensions",
    "mcp-1c-rights",
    "mcp-1c-data",
    "mcp-1c-external",
    "mcp-1c-debug",
    "mcp-1c-performance",
    "mcp-1c-upgrade",
    "mcp-1c-testing"
);

pub fn body(text: &str) -> &str {
    text.split_once("\n---\n")
        .or_else(|| text.split_once("\r\n---\r\n"))
        .unwrap()
        .1
        .trim()
}

fn uri(name: &str) -> String {
    format!("mcp-1c://skills/{name}")
}

pub fn list() -> Vec<Value> {
    ALL.iter().map(|(name,text)| {
        let description=text.lines().find_map(|s|s.strip_prefix("description: ")).unwrap();
        json!({"uri":uri(name),"name":name,"mimeType":"text/markdown","description":description})
    }).collect()
}

pub fn read(key: &str) -> Option<Value> {
    let (_, text) = ALL.iter().find(|(name, _)| uri(name) == key)?;
    Some(json!({"contents":[{"uri":key,"mimeType":"text/markdown","text":text}]}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skills_match_server() {
        let tools = Server::catalog_mode(true, true, true, true);
        #[cfg(feature = "project")]
        let tools: Vec<_> = tools.into_iter().chain(project::tools()).collect();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("skills");
        assert_eq!(
            dir.read_dir()
                .unwrap()
                .filter(|e| e.as_ref().unwrap().path().join("SKILL.md").is_file())
                .count(),
            ALL.len()
        );
        let code = regex::Regex::new(r"`([a-z][a-z_]+)`").unwrap();
        for &(name, text) in ALL {
            assert!(
                text.starts_with("---")
                    && text.lines().nth(1) == Some(format!("name: {name}").as_str())
            );
            assert!(!body(text).is_empty());
            for cap in code.captures_iter(text) {
                let key = &cap[1];
                if (key == "compare_configurations" && insights::local(key))
                    || (!cfg!(feature = "project") && key.starts_with("external_"))
                {
                    continue;
                }
                assert!(tools.iter().any(|t| t["name"] == key), "{name}: {key}");
            }
        }
        assert_eq!(list().len(), ALL.len());
    }
}
