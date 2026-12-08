use serde_json::Value;
use std::{cmp::Ordering, collections::BTreeMap};

pub type Document = (Value, Value);

pub struct Group {
    pub name: String,
    pub key: String,
    pub children: Vec<Group>,
    pub documents: Vec<Document>,
}

impl Group {
    fn new(name: String, key: String) -> Self {
        Self {
            name,
            key,
            children: Vec::new(),
            documents: Vec::new(),
        }
    }

    fn insert(&mut self, segments: &[&str], document: Document) {
        let Some((segment, rest)) = segments.split_first() else {
            self.documents.push(document);
            return;
        };
        let index = self
            .children
            .iter()
            .position(|group| group.name == *segment)
            .unwrap_or_else(|| {
                self.children.push(Group::new(
                    (*segment).into(),
                    format!("{}/{}", self.key, segment),
                ));
                self.children.len() - 1
            });
        self.children[index].insert(rest, document);
    }

    fn sort(&mut self, compare: &impl Fn(&str, &str) -> Ordering) {
        self.children.sort_by(|a, b| compare(&a.name, &b.name));
        for child in &mut self.children {
            child.sort(compare);
        }
        sort_documents(&mut self.documents, compare);
    }

    pub fn file_count(&self) -> usize {
        self.documents.len() + self.children.iter().map(Group::file_count).sum::<usize>()
    }
}

fn sort_documents(documents: &mut [Document], compare: &impl Fn(&str, &str) -> Ordering) {
    documents.sort_by(|(a, _), (b, _)| {
        compare(
            a["title"].as_str().unwrap_or_default(),
            b["title"].as_str().unwrap_or_default(),
        )
    });
}

fn segments(path: &str) -> Vec<&str> {
    path.split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect()
}

pub fn locations(
    documents: Vec<Document>,
    roots: &[String],
    other_label: &str,
    compare: impl Fn(&str, &str) -> Ordering,
) -> (Vec<Group>, Vec<Document>) {
    let mut roots = roots.iter().collect::<Vec<_>>();
    // The original workspace database lists sync roots in ascending path order.
    roots.sort();
    let root_paths: Vec<_> = roots.iter().map(|root| segments(root)).collect();
    let mut groups: Vec<_> = roots
        .iter()
        .zip(&root_paths)
        .map(|(root, path)| {
            Group::new(
                path.last().copied().unwrap_or(root).into(),
                format!("root:{root}"),
            )
        })
        .collect();
    let mut loose = Vec::new();
    for document in documents {
        let source_path = document.0["source_path"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let path = segments(&source_path);
        let best_root = root_paths
            .iter()
            .enumerate()
            .filter(|(_, root)| {
                path.len() > root.len()
                    && root
                        .iter()
                        .zip(&path)
                        .all(|(a, b)| a.to_lowercase() == b.to_lowercase())
            })
            .max_by_key(|(index, root)| (root.len(), std::cmp::Reverse(*index)));
        if let Some((index, root)) = best_root {
            groups[index].insert(&path[root.len()..path.len() - 1], document);
        } else {
            loose.push(document);
        }
    }
    groups.retain(|group| !group.children.is_empty() || !group.documents.is_empty());
    if !groups.is_empty() && !loose.is_empty() {
        let mut other = Group::new(other_label.into(), "other".into());
        other.documents = std::mem::take(&mut loose);
        groups.push(other);
    }
    for group in &mut groups {
        group.sort(&compare);
    }
    sort_documents(&mut loose, &compare);
    (groups, loose)
}

pub fn virtual_folders(
    documents: Vec<Document>,
    organization: &Value,
    compare: impl Fn(&str, &str) -> Ordering,
) -> (Vec<Group>, Vec<Document>) {
    let folders: BTreeMap<i64, _> = organization["folders"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|folder| folder["id"].as_i64().map(|id| (id, folder)))
        .collect();
    let mut child_ids = BTreeMap::<Option<i64>, Vec<i64>>::new();
    for (&id, folder) in &folders {
        let parent = folder["parent"]
            .as_i64()
            .filter(|parent| folders.contains_key(parent));
        child_ids.entry(parent).or_default().push(id);
    }
    let mut filed = BTreeMap::<Option<i64>, Vec<Document>>::new();
    for document in documents {
        let folder = document.1["folder"]
            .as_i64()
            .filter(|folder| folders.contains_key(folder));
        filed.entry(folder).or_default().push(document);
    }
    fn branch(
        id: i64,
        folders: &BTreeMap<i64, &Value>,
        child_ids: &mut BTreeMap<Option<i64>, Vec<i64>>,
        filed: &mut BTreeMap<Option<i64>, Vec<Document>>,
    ) -> Group {
        let name = folders[&id]["name"].as_str().unwrap_or_default();
        let mut group = Group::new(name.into(), format!("folder:{id}"));
        group.documents = filed.remove(&Some(id)).unwrap_or_default();
        group.children = child_ids
            .remove(&Some(id))
            .unwrap_or_default()
            .into_iter()
            .map(|child| branch(child, folders, child_ids, filed))
            .collect();
        group
    }
    let mut groups = child_ids
        .remove(&None)
        .unwrap_or_default()
        .into_iter()
        .map(|id| branch(id, &folders, &mut child_ids, &mut filed))
        .collect::<Vec<_>>();
    groups.sort_by(|a, b| compare(&a.name, &b.name));
    for group in &mut groups {
        group.sort(&compare);
    }
    let mut loose = filed.remove(&None).unwrap_or_default();
    sort_documents(&mut loose, &compare);
    (groups, loose)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn doc(title: &str, path: &str) -> Document {
        (json!({"title":title,"source_path":path}), Value::Null)
    }

    #[test]
    fn synced_files_use_the_deepest_root_and_other_files_follow() {
        let roots = ["C:/code/nested", "C:/code", "C:/empty"].map(str::to_owned);
        let (groups, loose) = locations(
            vec![
                doc("Nested", r"c:\CODE\Nested\sub\file.md"),
                doc("Root", "C:/code/readme.md"),
                doc("Loose", "C:/code-backup/manual.md"),
            ],
            &roots,
            "Other files",
            str::cmp,
        );
        assert!(loose.is_empty());
        assert_eq!(
            groups
                .iter()
                .map(|group| group.name.as_str())
                .collect::<Vec<_>>(),
            ["code", "nested", "Other files"]
        );
        assert_eq!(groups[1].children[0].name, "sub");
        assert_eq!(groups[1].file_count(), 1);
        assert_eq!(groups[2].documents[0].0["title"], "Loose");
    }

    #[test]
    fn loose_files_are_flat_and_sorted_when_no_root_matches() {
        let (groups, loose) = locations(
            vec![doc("B", "D:/b"), doc("A", "D:/a")],
            &["C:/empty".into()],
            "Other files",
            str::cmp,
        );
        assert!(groups.is_empty());
        assert_eq!(loose[0].0["title"], "A");
    }

    #[test]
    fn virtual_groups_keep_empty_folders_and_unfiled_documents_at_root() {
        let organization = json!({"folders":[
            {"id":1,"parent":null,"name":"B Root"},
            {"id":2,"parent":1,"name":"Nested"},
            {"id":3,"parent":null,"name":"A Empty"}
        ]});
        let mut assigned = doc("Assigned", "D:/a");
        assigned.1 = json!({"folder":2});
        let (groups, loose) = virtual_folders(
            vec![assigned, doc("Unfiled", "D:/b")],
            &organization,
            str::cmp,
        );
        assert_eq!(groups[0].name, "A Empty");
        assert_eq!(groups[0].file_count(), 0);
        assert_eq!(groups[1].children[0].documents[0].0["title"], "Assigned");
        assert_eq!(loose[0].0["title"], "Unfiled");
    }
}
