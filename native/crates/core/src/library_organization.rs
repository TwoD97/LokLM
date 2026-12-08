use crate::{Error, Result, session::Ticket, store::Store};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    List,
    CreateFolder {
        name: String,
        parent: Option<i64>,
    },
    RenameFolder {
        id: i64,
        name: String,
    },
    DeleteFolder {
        id: i64,
    },
    FileDocuments {
        documents: Vec<i64>,
        folder: Option<i64>,
    },
    Pin {
        document: i64,
        pinned: bool,
    },
    Tags {
        document: i64,
        tags: Vec<String>,
    },
}

#[derive(Serialize)]
pub struct Folder {
    id: i64,
    parent: Option<i64>,
    name: String,
}

#[derive(Serialize)]
pub struct DocumentOrganization {
    id: i64,
    folder: Option<i64>,
    pinned: bool,
    tags: Vec<String>,
}

#[derive(Serialize)]
pub struct Organization {
    folders: Vec<Folder>,
    documents: Vec<DocumentOrganization>,
}

fn name(value: &str) -> Result<&str> {
    let value = value.trim();
    if value.is_empty() || value.encode_utf16().count() > 200 {
        return Err(Error::Invalid(
            "Enter a folder name of 1–200 characters".into(),
        ));
    }
    Ok(value)
}

impl Store {
    pub fn library_organization(
        &mut self,
        command: Command,
        ticket: &Ticket,
    ) -> Result<Organization> {
        ticket.check()?;
        if !matches!(command, Command::List) {
            let tx = self.db.transaction()?;
            match command {
                Command::List => unreachable!(),
                Command::CreateFolder {
                    name: title,
                    parent,
                } => {
                    tx.execute(
                        "INSERT INTO folders(name,parent_id) VALUES(?1,?2)",
                        params![name(&title)?, parent],
                    )?;
                }
                Command::RenameFolder { id, name: title } => {
                    if tx.execute(
                        "UPDATE folders SET name=?1 WHERE id=?2",
                        params![name(&title)?, id],
                    )? != 1
                    {
                        return Err(Error::Invalid("Folder no longer exists".into()));
                    }
                }
                Command::DeleteFolder { id } => {
                    if tx.execute("DELETE FROM folders WHERE id=?1", [id])? != 1 {
                        return Err(Error::Invalid("Folder no longer exists".into()));
                    }
                }
                Command::FileDocuments { documents, folder } => {
                    if documents.is_empty() || documents.len() > 4096 {
                        return Err(Error::Invalid("Choose 1–4096 documents to file".into()));
                    }
                    for document in documents.into_iter().collect::<BTreeSet<_>>() {
                        ticket.check()?;
                        let exists: bool = tx.query_row(
                            "SELECT EXISTS(SELECT 1 FROM documents WHERE id=?1)",
                            [document],
                            |row| row.get(0),
                        )?;
                        if !exists {
                            return Err(Error::Invalid(
                                "A selected document no longer exists".into(),
                            ));
                        }
                        if let Some(folder) = folder {
                            tx.execute("INSERT INTO document_folders(document_id,folder_id) VALUES(?1,?2) ON CONFLICT(document_id) DO UPDATE SET folder_id=excluded.folder_id", params![document,folder])?;
                        } else {
                            tx.execute(
                                "DELETE FROM document_folders WHERE document_id=?1",
                                [document],
                            )?;
                        }
                    }
                }
                Command::Pin { document, pinned } => {
                    if tx.execute(
                        "UPDATE documents SET pinned=?1 WHERE id=?2",
                        params![pinned, document],
                    )? != 1
                    {
                        return Err(Error::Invalid("Document no longer exists".into()));
                    }
                }
                Command::Tags { document, tags } => {
                    if tags.len() > 64
                        || tags
                            .iter()
                            .any(|tag| tag.trim().encode_utf16().count() > 80)
                    {
                        return Err(Error::Invalid(
                            "Use up to 64 tags of up to 80 characters".into(),
                        ));
                    }
                    let exists: bool = tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM documents WHERE id=?1)",
                        [document],
                        |row| row.get(0),
                    )?;
                    if !exists {
                        return Err(Error::Invalid("Document no longer exists".into()));
                    }
                    tx.execute("DELETE FROM document_tags WHERE document_id=?1", [document])?;
                    for tag in tags
                        .iter()
                        .map(|tag| tag.trim())
                        .filter(|tag| !tag.is_empty())
                        .collect::<BTreeSet<_>>()
                    {
                        tx.execute(
                            "INSERT INTO document_tags(document_id,tag) VALUES(?1,?2)",
                            params![document, tag],
                        )?;
                    }
                }
            }
            ticket.check()?;
            tx.commit()?;
        }
        let mut statement = self
            .db
            .prepare("SELECT id,parent_id,name FROM folders ORDER BY name COLLATE NOCASE,id")?;
        let folders = statement
            .query_map([], |row| {
                Ok(Folder {
                    id: row.get(0)?,
                    parent: row.get(1)?,
                    name: row.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut statement = self.db.prepare(
            "SELECT d.id,f.folder_id,d.pinned,(SELECT json_group_array(tag) FROM (SELECT tag FROM document_tags WHERE document_id=d.id ORDER BY tag COLLATE NOCASE))
             FROM documents d LEFT JOIN document_folders f ON f.document_id=d.id ORDER BY d.id"
        )?;
        let mut rows = statement.query([])?;
        let mut documents = Vec::new();
        while let Some(row) = rows.next()? {
            ticket.check()?;
            documents.push(DocumentOrganization {
                id: row.get(0)?,
                folder: row.get(1)?,
                pinned: row.get(2)?,
                tags: serde_json::from_str(&row.get::<_, String>(3)?)?,
            });
        }
        ticket.check()?;
        Ok(Organization { folders, documents })
    }
}

impl Store {
    pub fn sync_roots(&self, ticket: &Ticket) -> Result<Vec<String>> {
        ticket.check()?;
        let mut query = self
            .db
            .prepare("SELECT path FROM sync_folders ORDER BY path COLLATE NOCASE")?;
        let roots = query
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        ticket.check()?;
        Ok(roots)
    }

    pub fn sync_root_directories(&self, root: &str, ticket: &Ticket) -> Result<std::collections::BTreeSet<String>> {
        ticket.check()?;
        let exists: bool = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='sync_folder_index_dirs')",
            [],
            |row| row.get(0),
        )?;
        if !exists {
            return Ok(Default::default());
        }
        let mut query = self.db.prepare("SELECT dir FROM sync_folder_index_dirs WHERE folder_path=?1")?;
        let directories = query.query_map([root], |row| Ok(row.get::<_, String>(0)?.to_ascii_lowercase()))?
            .collect::<rusqlite::Result<_>>()?;
        ticket.check()?;
        Ok(directories)
    }

    pub fn set_sync_root_directories(
        &mut self,
        root: &str,
        directories: &[String],
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let tx = self.db.transaction()?;
        let connected: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sync_folders WHERE path=?1)",
            [root],
            |row| row.get(0),
        )?;
        if !connected {
            return Err(Error::Invalid("This folder is no longer connected".into()));
        }
        tx.execute_batch("CREATE TABLE IF NOT EXISTS sync_folder_index_dirs (
            folder_path TEXT NOT NULL, dir TEXT NOT NULL, PRIMARY KEY (folder_path, dir)
        );")?;
        tx.execute("DELETE FROM sync_folder_index_dirs WHERE folder_path=?1", [root])?;
        for directory in directories {
            ticket.check()?;
            tx.execute(
                "INSERT INTO sync_folder_index_dirs(folder_path,dir) VALUES(?1,?2)",
                params![root, directory],
            )?;
        }
        ticket.check()?;
        tx.commit()?;
        ticket.check()
    }

    pub fn connect_sync_root(&mut self, root: &str, ticket: &Ticket) -> Result<()> {
        ticket.check()?;
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO sync_folders(path) VALUES(?1)",
            [root],
        )?;
        ticket.check()?;
        tx.commit()?;
        ticket.check()
    }

    pub fn disconnect_sync_root(
        &mut self,
        root: &str,
        documents: &[i64],
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let tx = self.db.transaction()?;
        if tx.execute("DELETE FROM sync_folders WHERE path=?1", [root])? != 1 {
            return Err(Error::Invalid("This folder is no longer connected".into()));
        }
        tx.execute(
            "DELETE FROM sync_folder_index_dirs WHERE folder_path=?1",
            [root],
        )?;
        for document in documents {
            ticket.check()?;
            tx.execute("DELETE FROM documents WHERE id=?1", [document])?;
        }
        ticket.check()?;
        tx.commit()?;
        ticket.check()
    }
}
