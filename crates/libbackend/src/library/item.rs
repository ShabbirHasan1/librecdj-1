use libmetadata::{Metadata, Picture};

#[derive(Debug, Clone)]
pub enum LibraryItem {
    Dir(String),
    File(LibraryItemFile),
    Section { name: String },
}

#[derive(Debug, Clone)]
pub struct LibraryItemFile {
    pub name: String,
    pub path: String,
    pub metadata: Option<Metadata>,
    pub picture: Option<Picture>,
    pub played: bool,
}

impl LibraryItem {
    pub fn is_dir(&self) -> bool {
        if let LibraryItem::Dir(_) = self {
            return true;
        }
        false
    }

    #[allow(unused)]
    pub fn is_file(&self) -> bool {
        if let LibraryItem::File { .. } = self {
            return true;
        }
        false
    }
    #[allow(unused)]
    pub fn is_section(&self) -> bool {
        if let LibraryItem::Section { .. } = self {
            return true;
        }
        false
    }

    pub fn name(&self) -> &str {
        match &self {
            LibraryItem::Dir(name) => name,
            LibraryItem::File(LibraryItemFile { name, .. }) => name,
            LibraryItem::Section { name } => name,
        }
    }
}
