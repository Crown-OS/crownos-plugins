//! Where a live activity's images may come from: the plugin's own package,
//! and the user folders it may read.

use std::{path::PathBuf, rc::Rc};

use crownplugin_model::package::relative_path;

use crate::util::percent;

#[derive(Debug, Clone)]
pub struct ImageRoots {
    package: PathBuf,
    readable: Rc<[PathBuf]>,
}

impl ImageRoots {
    pub fn new(package: PathBuf, readable: Vec<PathBuf>) -> Self {
        Self {
            package,
            readable: readable.into(),
        }
    }

    /// The canonical path of `src`: a path inside the package, or an
    /// absolute path or `file://` URI inside a folder the plugin may read.
    pub fn resolve(&self, src: &str) -> Result<String, String> {
        let refused = || format!("image `{src}` is outside the package and every readable folder");
        let full = match src.strip_prefix("file://") {
            Some(uri) => PathBuf::from(percent::decode(uri)),
            None if src.starts_with('/') => PathBuf::from(src),
            None => self.package.join(relative_path(src).ok_or_else(refused)?),
        };
        let full = full
            .canonicalize()
            .map_err(|error| format!("image `{src}`: {error}"))?;
        std::iter::once(&self.package)
            .chain(self.readable.iter())
            .filter_map(|root| root.canonicalize().ok())
            .any(|root| full.starts_with(root))
            .then(|| full.to_string_lossy().into_owned())
            .ok_or_else(refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_stay_inside_their_roots() {
        let package = tempfile::tempdir().expect("tempdir");
        let music = tempfile::tempdir().expect("tempdir");
        let outside = tempfile::tempdir().expect("tempdir");
        for dir in [&package, &music, &outside] {
            std::fs::write(dir.path().join("cover art.png"), b"png").expect("image");
        }
        let roots = ImageRoots::new(package.path().into(), vec![music.path().into()]);
        assert!(roots.resolve("cover art.png").is_ok());
        let uri = format!(
            "file://{}",
            music.path().join("cover%20art.png").to_string_lossy()
        );
        assert!(roots.resolve(&uri).is_ok());
        let stray = outside.path().join("cover art.png");
        assert!(roots.resolve(&stray.to_string_lossy()).is_err());
        assert!(roots.resolve("../escape.png").is_err());
    }
}
