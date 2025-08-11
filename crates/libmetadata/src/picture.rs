pub use lofty::picture::{MimeType, PictureType};
use lofty::{error::LoftyError, file::TaggedFileExt, probe::Probe};
use std::{path::Path, sync::Arc};

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub data: Arc<[u8]>,
    pub mime_type: Option<MimeType>,
    pub pic_type: PictureType,
}

pub fn read_picture(path: impl AsRef<Path>) -> Result<Option<Picture>, LoftyError> {
    let tagged_file = Probe::open(path)?.read()?;

    let tag = match tagged_file.primary_tag() {
        Some(primary_tag) => primary_tag,
        // If the "primary" tag doesn't exist, we just grab the
        // first tag we can find. Realistically, a tag reader would likely
        // iterate through the tags to find a suitable one.
        None => match tagged_file.first_tag() {
            Some(tag) => tag,
            None => return Ok(None),
        },
    };

    let pictures = {
        if let [picture, ..] = tag.pictures() {
            Some(Picture {
                data: Arc::from(picture.data().to_owned()),
                mime_type: picture.mime_type().cloned(),
                pic_type: picture.pic_type(),
            })
        } else {
            None
        }
    };

    Ok(pictures)
}
