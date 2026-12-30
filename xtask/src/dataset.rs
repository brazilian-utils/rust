//! The JSON files of `src/data`: how they are checked and written.

use crate::Result;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub struct Dataset {
    /// File name in `src/data`.
    pub file: &'static str,
    /// The official documents the table comes from.
    pub source: Vec<String>,
    pub note: &'static str,
    pub count: usize,
    /// Fewer entries than this mean the source changed its layout, not that entries were revoked.
    pub minimum: usize,
    /// The table itself: `data` and whatever goes along with it.
    pub body: Map<String, Value>,
}

impl Dataset {
    fn render(&self, fetched_at: &str) -> Result<String> {
        if self.count < self.minimum {
            return Err(format!(
                "{} would have {} entries, below the {} a complete table has",
                self.file, self.count, self.minimum
            )
            .into());
        }

        let mut content = json!({
            "source": self.source,
            "fetchedAt": fetched_at,
            "coverage": "full",
            "note": self.note,
            "count": self.count,
        });

        content
            .as_object_mut()
            .expect("an object")
            .extend(self.body.clone());

        Ok(format!("{content}\n"))
    }

    /// The content to write, or `None` when `current` already has everything but today's date.
    fn update(&self, current: Option<&str>, today: &str) -> Result<Option<String>> {
        let fetched_at = current
            .and_then(|current| serde_json::from_str::<Value>(current).ok())
            .and_then(|current| Some(current.get("fetchedAt")?.as_str()?.to_string()));

        if let Some(fetched_at) = fetched_at {
            if current == Some(self.render(&fetched_at)?.as_str()) {
                return Ok(None);
            }
        }

        self.render(today).map(Some)
    }
}

/// The `data` of a table of descriptions, in ascending order of the code.
pub fn descriptions(table: &BTreeMap<String, String>) -> Value {
    table
        .iter()
        .map(|(code, description)| json!({ "code": code, "description": description }))
        .collect()
}

/// Writes the datasets that changed. All of them are checked before the first one is written.
pub fn write_all(datasets: &[Dataset]) -> Result<()> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/data");
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let mut updates = Vec::new();

    for dataset in datasets {
        let current = std::fs::read_to_string(folder.join(dataset.file)).ok();
        updates.push((dataset, dataset.update(current.as_deref(), &today)?));
    }

    for (dataset, content) in updates {
        match content {
            Some(content) => {
                std::fs::write(folder.join(dataset.file), content)?;
                println!("{}: {} entries, updated", dataset.file, dataset.count);
            }
            None => println!("{}: {} entries, unchanged", dataset.file, dataset.count),
        }
    }

    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The table a committed file of `src/data` has under `key`.
    pub fn committed(file: &str, key: &str) -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../src/data")
            .join(file);
        let content = std::fs::read_to_string(path).unwrap();

        serde_json::from_str::<Value>(&content).unwrap()[key].clone()
    }

    /// The code and the description of every entry of a committed table.
    pub fn committed_descriptions(file: &str) -> Vec<(String, String)> {
        let text = |value: &Value| value.as_str().unwrap().to_string();

        committed(file, "data")
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| (text(&entry["code"]), text(&entry["description"])))
            .collect()
    }

    fn dataset(count: usize) -> Dataset {
        Dataset {
            file: "test.json",
            source: vec!["https://example.com".to_string()],
            note: "A test.",
            count,
            minimum: 2,
            body: Map::from_iter([("data".to_string(), json!(["ação", "b"]))]),
        }
    }

    #[test]
    fn test_render() {
        assert_eq!(
            dataset(2).render("2026-01-02").unwrap(),
            "{\"source\":[\"https://example.com\"],\"fetchedAt\":\"2026-01-02\",\
             \"coverage\":\"full\",\"note\":\"A test.\",\"count\":2,\"data\":[\"ação\",\"b\"]}\n"
        );
    }

    #[test]
    fn test_update_keeps_an_unchanged_file() {
        let current = dataset(2).render("2026-01-02").unwrap();

        assert_eq!(
            dataset(2).update(Some(&current), "2026-05-06").unwrap(),
            None
        );
        assert!(dataset(3)
            .update(Some(&current), "2026-05-06")
            .unwrap()
            .is_some_and(|content| content.contains("\"fetchedAt\":\"2026-05-06\"")));
        assert!(dataset(2).update(None, "2026-05-06").unwrap().is_some());
    }

    #[test]
    fn test_update_rejects_a_short_table() {
        assert!(dataset(1).update(None, "2026-05-06").is_err());
        assert!(dataset(0).update(None, "2026-05-06").is_err());
    }
}
